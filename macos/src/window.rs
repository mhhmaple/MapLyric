//! The app window. It runs as its own process (`maplyric --window`), so closing it
//! leaves only the small background part running.
use crate::crop::{self, Crop, Outcome};
use crate::{api, data_dir, file_name, icon_pixels, icons, update, valid_id};
use eframe::egui::{
    self, pos2, vec2, Align, Align2, Color32, CornerRadius, FontData, FontDefinitions, FontFamily,
    FontId, Layout, Margin, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui, ViewportCommand,
};
use serde_json::{json, Value};
use std::io::Read;
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

const PORTAL: &str = "https://discord.com/developers/applications";

/// Colors that egui's own style has no slot for.
pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub line: Color32,
    pub pink: Color32,
    pub error: Color32,
}

const LIGHT: Palette = Palette {
    bg: Color32::from_rgb(251, 245, 247),
    card: Color32::from_rgb(255, 255, 255),
    text: Color32::from_rgb(42, 31, 37),
    muted: Color32::from_rgb(122, 100, 111),
    line: Color32::from_rgb(230, 214, 221),
    pink: Color32::from_rgb(200, 55, 108),
    error: Color32::from_rgb(178, 42, 32),
};
const DARK: Palette = Palette {
    bg: Color32::from_rgb(27, 20, 24),
    card: Color32::from_rgb(38, 28, 34),
    text: Color32::from_rgb(243, 233, 238),
    muted: Color32::from_rgb(176, 153, 165),
    line: Color32::from_rgb(67, 50, 59),
    pink: Color32::from_rgb(240, 120, 162),
    error: Color32::from_rgb(255, 150, 138),
};

pub fn run() {
    let icon = egui::IconData { rgba: icon_pixels(64), width: 64, height: 64 };
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("MapLyric")
            .with_app_id("maplyric")
            .with_icon(icon)
            .with_inner_size([530.0, 760.0])
            .with_min_inner_size([420.0, 520.0]),
        // the app has no Dock icon in the background, but its window should
        #[cfg(target_os = "macos")]
        event_loop_builder: Some(Box::new(|builder| {
            use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
            builder.with_activation_policy(ActivationPolicy::Regular);
        })),
        ..Default::default()
    };
    if let Err(e) = eframe::run_native("MapLyric", options, Box::new(|cc| Ok(Box::new(App::new(&cc.egui_ctx))))) {
        report(&format!("Không mở được cửa sổ. / The window could not be opened.\n\n{e}"));
    }
}

fn report(text: &str) {
    #[cfg(windows)]
    unsafe {
        use windows::core::HSTRING;
        use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR};
        MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("MapLyric"), MB_ICONERROR);
    }
    #[cfg(not(windows))]
    eprintln!("{text}");
}

#[derive(PartialEq, PartialOrd, Clone, Copy)]
enum Page {
    Playing,
    Settings,
    Guide,
}

/// Autosync: the user clicks the line being sung.
#[derive(PartialEq, Clone, Copy)]
enum Sync {
    Off,
    Picking,
    /// Holds the shift from before, to undo.
    Done(f64),
}

/// News about updates, shown above the page.
#[derive(PartialEq, Clone, Copy)]
enum News {
    Available,
    Downloading,
    Restarting,
    Failed,
    /// This version was just installed.
    Done,
}

/// The settings form.
#[derive(Default, Clone, PartialEq)]
struct Form {
    name: String,
    activity: String,
    image: String,
    client_id: String,
}

enum Picture {
    None,
    Loading,
    Ready(TextureHandle),
    /// Nothing to show, but the value may still be fine.
    Unknown,
    /// The application has no image with this name.
    Missing,
    /// The value cannot work.
    Bad(&'static str, &'static str),
}

/// Loads one image at a time in the background.
struct Loader {
    key: String,
    since: Instant,
    started: bool,
    picture: Picture,
    done: Receiver<(String, Picture)>,
    send: Sender<(String, Picture)>,
}

impl Loader {
    fn new() -> Self {
        let (send, done) = channel();
        Loader { key: String::new(), since: Instant::now(), started: true, picture: Picture::None, done, send }
    }

    /// `delay` waits for the user to stop typing.
    fn update(&mut self, ctx: &egui::Context, image: &str, app_id: &str, delay: Duration) {
        let key = format!("{app_id}\n{image}");
        if key != self.key {
            self.key = key;
            self.since = Instant::now();
            self.started = false;
            self.picture = Picture::Loading;
        }
        if !self.started {
            if self.since.elapsed() < delay {
                ctx.request_repaint_after(delay);
            } else {
                self.started = true;
                let (ctx, send, key) = (ctx.clone(), self.send.clone(), self.key.clone());
                let (image, app_id) = (image.to_string(), app_id.to_string());
                thread::spawn(move || {
                    let picture = load_picture(&ctx, &image, &app_id);
                    let _ = send.send((key, picture));
                    ctx.request_repaint();
                });
            }
        }
        while let Ok((key, picture)) = self.done.try_recv() {
            if key == self.key {
                self.picture = picture;
            }
        }
    }
}

const BAD_LINK: Picture = Picture::Bad(
    "Link phải bắt đầu bằng https://.",
    "The link must start with https://.",
);
const BAD_IMAGE: Picture = Picture::Bad(
    "Không tải được ảnh từ link này. Hãy dùng link khác, trỏ thẳng tới file PNG, JPG hoặc GIF.",
    "No image could be loaded from this link. Use another one that points straight to a PNG, JPG or GIF file.",
);

fn load_picture(ctx: &egui::Context, image: &str, app_id: &str) -> Picture {
    let agent = ureq::AgentBuilder::new().timeout(Duration::from_secs(15)).build();
    let link = image.contains('/') || image.contains(':');
    let url = if link {
        if !image.starts_with("https://") {
            return BAD_LINK;
        }
        image.to_string()
    } else {
        if !valid_id(app_id) {
            return Picture::Unknown;
        }
        let Some(list) = icons::fetch(app_id) else { return Picture::Unknown };
        let name = if image.is_empty() { "logo".into() } else { image.to_lowercase() };
        match list.into_iter().find(|(n, _)| *n == name) {
            Some((_, id)) => format!("https://cdn.discordapp.com/app-assets/{app_id}/{id}.png?size=256"),
            None if image.is_empty() => return Picture::Unknown,
            None => return Picture::Missing,
        }
    };
    let Ok(response) = agent.get(&url).call() else { return BAD_IMAGE };
    let mut data = Vec::new();
    if response.into_reader().take(12_000_000).read_to_end(&mut data).is_err() {
        return BAD_IMAGE;
    }
    match decode(&data) {
        Some(pixels) => Picture::Ready(ctx.load_texture("cover", pixels, egui::TextureOptions::LINEAR)),
        None => BAD_IMAGE,
    }
}

/// Square, cropped in the middle like Discord does.
fn decode(data: &[u8]) -> Option<egui::ColorImage> {
    let image = image::load_from_memory(data).ok()?;
    let image = image.resize_to_fill(256, 256, image::imageops::FilterType::Triangle).into_rgba8();
    Some(egui::ColorImage::from_rgba_unmultiplied([256, 256], &image))
}

struct App {
    /// Latest answer of the background part. Null = it is not running.
    data: Arc<Mutex<Value>>,
    page: Page,
    en: bool,
    saved: Option<Form>,
    form: Form,
    cover: Loader,
    player: Loader,
    preview: Loader,
    crop: Option<Crop>,
    bad_file: bool,
    saved_at: Option<Instant>,
    focus: u64,
    scrolled_to: Option<(String, usize)>,
    sync: Sync,
    sync_song: String,
    adjusting: bool,
    /// Seconds since the window opened, counted in frames so that a slow start skips nothing.
    age: f32,
    /// Seconds since the page changed, and the side the new one comes from.
    turned: f32,
    side: f32,
    motion: bool,
    /// The version that the user does not want right now.
    later: String,
}

impl App {
    fn new(ctx: &egui::Context) -> Self {
        style(ctx);
        let data = Arc::new(Mutex::new(api::get().unwrap_or_default()));
        let (shared, ctx) = (data.clone(), ctx.clone());
        thread::spawn(move || {
            let mut misses = 0;
            loop {
                thread::sleep(Duration::from_millis(250));
                match api::get() {
                    // another version took over
                    Some(v) if v["version"] != env!("CARGO_PKG_VERSION") => ctx.send_viewport_cmd(ViewportCommand::Close),
                    Some(v) => {
                        misses = 0;
                        *shared.lock().unwrap() = v;
                    }
                    None => {
                        misses += 1;
                        if misses >= 4 {
                            *shared.lock().unwrap() = Value::Null;
                        }
                    }
                }
                ctx.request_repaint();
            }
        });
        App {
            data,
            page: Page::Playing,
            en: false,
            saved: None,
            form: Form::default(),
            cover: Loader::new(),
            player: Loader::new(),
            crop: None,
            bad_file: false,
            preview: Loader::new(),
            saved_at: None,
            focus: 0,
            scrolled_to: None,
            sync: Sync::Off,
            sync_song: String::new(),
            adjusting: false,
            age: 0.0,
            turned: TURN,
            side: 1.0,
            motion: motion_wanted(),
            later: String::new(),
        }
    }

    fn open_page(&mut self, page: Page) {
        if page != self.page {
            self.side = if page > self.page { 1.0 } else { -1.0 };
            self.page = page;
            self.turned = 0.0;
        }
    }

    fn tr(&self, vi: &'static str, en: &'static str) -> &'static str {
        if self.en { en } else { vi }
    }

    /// Sends a change and refreshes what the window shows.
    fn change(&self, body: Value) {
        api::post(body);
        if let Some(v) = api::get() {
            *self.data.lock().unwrap() = v;
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let data = self.data.lock().unwrap().clone();
        let p = if ui.visuals().dark_mode { &DARK } else { &LIGHT };
        let ctx = ui.ctx().clone();
        if !data.is_null() {
            self.en = data["lang"] == "en";
            let focus = data["focus"].as_u64().unwrap_or(0);
            if focus > self.focus && self.saved.is_some() {
                ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(ViewportCommand::Focus);
            }
            self.focus = focus;
            if self.saved.is_none() {
                let text = |key: &str| data[key].as_str().unwrap_or("").to_string();
                let form = Form {
                    name: text("name"),
                    activity: text("activity"),
                    image: text("image"),
                    client_id: text("client_id"),
                };
                self.saved = Some(form.clone());
                self.form = form;
            }
        }

        // both animations: how far they are, from 0 to 1
        let step = ui.input(|i| i.stable_dt).min(1.0 / 30.0);
        self.age = if self.motion { self.age + step } else { f32::MAX };
        self.turned = if self.motion { self.turned + step } else { TURN };
        let opened = ease((self.age - INTRO) / 0.35);
        let turned = ease(self.turned / TURN);
        if opened < 1.0 || turned < 1.0 {
            ctx.request_repaint();
        }
        let shift = vec2(self.side * 40.0 * (1.0 - turned), 18.0 * (1.0 - opened));

        egui::Panel::top("top")
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin { left: 20, right: 20, top: 16, bottom: 10 }))
            .show_separator_line(false)
            .show(ui, |ui| self.header(ui, p, &data));
        egui::Panel::bottom("footer")
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin { left: 20, right: 20, top: 6, bottom: 10 }))
            .show_separator_line(false)
            .show(ui, |ui| self.footer(ui, p, &data));
        if let Some(news) = self.news(&data) {
            egui::Panel::top("news")
                .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin { left: 20, right: 20, top: 4, bottom: 10 }))
                .show_separator_line(false)
                .show(ui, |ui| self.show_news(ui, p, &data["update"], news));
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(Margin { left: 20, right: 20, top: 4, bottom: 6 }))
            .show(ui, |ui| {
                let place = ui.max_rect().translate(shift);
                ui.scope_builder(egui::UiBuilder::new().max_rect(place), |ui| {
                    ui.set_opacity(turned);
                    if self.page == Page::Guide {
                        self.guide(ui, p);
                    } else if data.is_null() {
                        self.stopped(ui, p);
                    } else if self.page == Page::Playing {
                        self.playing(ui, p, &data);
                    } else {
                        self.settings(ui, p, &data);
                    }
                });
            });
        if opened < 1.0 {
            splash(&ctx, p, self.age, 1.0 - opened);
        }
    }
}

impl App {
    fn header(&mut self, ui: &mut Ui, p: &Palette, data: &Value) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 18.0;
            let mut current = Rect::NOTHING;
            for (page, vi, en) in [(Page::Playing, "Đang phát", "Playing"), (Page::Settings, "Cài đặt", "Settings"), (Page::Guide, "Hướng dẫn", "Guide")] {
                let (rect, clicked) = tab(ui, p, self.tr(vi, en), self.page == page);
                if self.page == page {
                    current = rect;
                }
                if clicked {
                    self.open_page(page);
                }
            }
            // the line under the selected tab slides to the next one
            let time = if self.motion { TURN } else { 0.0 };
            let left = ui.ctx().animate_value_with_time(ui.scope_id().with("left"), current.left(), time);
            let right = ui.ctx().animate_value_with_time(ui.scope_id().with("right"), current.right(), time);
            let bar = Rect::from_min_max(pos2(left, current.bottom() + 1.0), pos2(right, current.bottom() + 4.0));
            ui.painter().rect_filled(bar, 2, p.pink);
            if !data.is_null() {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let mut on = data["enabled"] == true;
                    let label = self.tr("Hiện lên Discord", "Show on Discord");
                    if toggle(ui, p, &mut on, label) {
                        self.change(json!({"enabled": on}));
                    }
                    if ui.available_width() > 112.0 {
                        ui.label(RichText::new(label).color(p.muted));
                    }
                });
            }
        });
    }

    fn footer(&mut self, ui: &mut Ui, p: &Palette, data: &Value) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(concat!("MapLyric ", env!("CARGO_PKG_VERSION"))).size(12.5).color(p.muted));
            // brings back what "Later" put away
            if self.news(data).is_none() && data["update"]["state"] == "available" {
                let text = format!("{} {}", self.tr("Có bản", "Get"), data["update"]["version"].as_str().unwrap_or(""));
                if ui.link(RichText::new(text).size(12.5).color(p.pink)).clicked() {
                    self.later.clear();
                }
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let hint = self.tr("Mở trang MapLyric trên GitHub", "Open MapLyric on GitHub");
                if ui.button("GitHub").on_hover_text(hint).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(update::REPO));
                }
            });
        });
    }

    /// Which news about updates to show at the top, if any.
    fn news(&self, data: &Value) -> Option<News> {
        let update = &data["update"];
        match update["state"].as_str().unwrap_or("") {
            "downloading" => Some(News::Downloading),
            "restarting" => Some(News::Restarting),
            "failed" if self.later.as_str() != update["version"] => Some(News::Failed),
            "available" if self.later.as_str() != update["version"] => Some(News::Available),
            _ if update["done"].is_object() => Some(News::Done),
            _ => None,
        }
    }

    fn show_news(&mut self, ui: &mut Ui, p: &Palette, update: &Value, news: News) {
        let version = update["version"].as_str().unwrap_or("");
        card(p).stroke(Stroke::new(1.5, p.pink)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let title = match news {
                News::Available => format!("{} {version}", self.tr("Có bản mới", "New version")),
                News::Downloading => format!("{} {version}", self.tr("Đang tải bản", "Downloading version")),
                News::Restarting => self.tr("Đang mở lại MapLyric", "Starting MapLyric again").into(),
                News::Failed => self.tr("Chưa cập nhật được", "The update did not work").into(),
                News::Done => format!("{} {}", self.tr("Đã cập nhật lên bản", "Updated to version"), env!("CARGO_PKG_VERSION")),
            };
            ui.label(RichText::new(title).font(semi(15.0)).color(p.text));
            let notes = match news {
                News::Available => &update["notes"],
                News::Done => &update["done"]["notes"],
                _ => &Value::Null,
            };
            for note in notes[self.tr("vi", "en")].as_array().into_iter().flatten().filter_map(Value::as_str).take(5) {
                ui.label(RichText::new(format!("•  {note}")).color(p.muted));
            }
            if news == News::Failed {
                ui.label(RichText::new(update["error"].as_str().unwrap_or("")).color(p.muted));
            }
            if news == News::Downloading {
                ui.add_space(4.0);
                let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 6.0), Sense::hover());
                let part = update["progress"].as_f64().unwrap_or(0.0).clamp(0.0, 1.0) as f32;
                let part = ui.ctx().animate_value_with_time(ui.scope_id().with("part"), part, 0.25);
                ui.painter().rect_filled(rect, 3, p.line);
                ui.painter().rect_filled(Rect::from_min_size(rect.min, vec2(rect.width() * part, 6.0)), 3, p.pink);
            }
            if matches!(news, News::Downloading | News::Restarting) {
                return;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if news == News::Done {
                    if ui.button(self.tr("Đóng", "Close")).clicked() {
                        self.change(json!({"update": "seen"}));
                    }
                    return;
                }
                let label = if news == News::Failed { self.tr("Thử lại", "Try again") } else { self.tr("Cập nhật ngay", "Update now") };
                if primary(ui, p, label, true) {
                    self.change(json!({"update": "install"}));
                }
                if news == News::Failed && ui.button(self.tr("Tự tải ở GitHub", "Download from GitHub")).clicked() {
                    ui.ctx().open_url(egui::OpenUrl::new_tab(update::RELEASES));
                }
                if ui.button(self.tr("Để sau", "Later")).clicked() {
                    self.later = version.to_string();
                }
            });
        });
    }

    /// Version, and whether new ones install themselves.
    fn update_settings(&mut self, ui: &mut Ui, p: &Palette, update: &Value) {
        ui.horizontal(|ui| {
            let label = self.tr("Tự cài bản mới", "Install new versions by itself");
            ui.label(RichText::new(label).font(semi(14.0)).color(p.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let mut on = update["automatic"] == true;
                if toggle(ui, p, &mut on, label) {
                    self.change(json!({"auto_update": if on { "on" } else { "off" }}));
                }
            });
        });
        let note = self.tr(
            "Cài lúc không phát nhạc và cửa sổ đang đóng, xong sẽ có thông báo. Tắt thì app chỉ báo khi có bản mới.",
            "Installs while no music plays and the window is closed, then tells you. Turned off, MapLyric only tells you about new versions.",
        );
        ui.label(RichText::new(note).size(12.5).color(p.muted));
        ui.horizontal(|ui| {
            let checking = update["state"] == "checking";
            if ui.add_enabled(!checking, egui::Button::new(self.tr("Kiểm tra bản mới", "Check for a new version"))).clicked() {
                self.later.clear();
                self.change(json!({"update": "check"}));
            }
            let text = match update["state"].as_str().unwrap_or("") {
                "checking" => self.tr("Đang kiểm tra...", "Checking..."),
                "current" => self.tr("Đang là bản mới nhất", "This is the newest version"),
                "offline" => self.tr("Không kiểm tra được, xem lại mạng", "Could not check, look at the network"),
                _ => "",
            };
            ui.label(RichText::new(text).color(p.muted));
        });
        ui.add_space(6.0);
    }

    fn stopped(&mut self, ui: &mut Ui, p: &Palette) {
        let title = self.tr("MapLyric đã dừng", "MapLyric has stopped");
        let text = self.tr("Lyric không còn được gửi lên Discord.", "Lyrics are no longer sent to Discord.");
        message(ui, p, title, text);
        ui.add_space(12.0);
        ui.vertical_centered(|ui| {
            if primary(ui, p, self.tr("Chạy lại", "Start again"), true) {
                if let Ok(exe) = std::env::current_exe() {
                    let _ = Command::new(exe).spawn(); // opens its own window
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            }
        });
    }

    fn playing(&mut self, ui: &mut Ui, p: &Palette, data: &Value) {
        let now = &data["now"];
        if now.is_null() {
            let (title, text) = match data["status"].as_str().unwrap_or("") {
                "paused" => (
                    self.tr("Đang tắt", "Turned off"),
                    self.tr("Gạt công tắc ở góc trên để hiện lyric lên Discord.", "Use the switch at the top to show lyrics on Discord."),
                ),
                "no_id" => (
                    self.tr("Chưa có Application ID", "No Application ID yet"),
                    self.tr("Vào Cài đặt và dán ID ứng dụng Discord của bạn.", "Open Settings and paste the ID of your Discord application."),
                ),
                "idle" => (
                    self.tr("Chưa có nhạc", "Nothing is playing"),
                    self.tr("Đã kết nối Discord. Phát một bài là lyric tự lên.", "Connected to Discord. Play a song and its lyrics show up."),
                ),
                "denied" => (
                    self.tr("macOS chưa cho đọc nhạc", "macOS blocks reading the music"),
                    self.tr("Bấm nút bên dưới, tìm MapLyric trong danh sách rồi bật Spotify hoặc Music.", "Click the button below, find MapLyric in the list and turn on Spotify or Music."),
                ),
                "rejected" => (
                    self.tr("Discord không nhận Application ID", "Discord does not know this Application ID"),
                    self.tr("Kiểm tra lại ID ở Cài đặt, hoặc xoá đi để dùng ID có sẵn.", "Check the ID in Settings, or clear it to use the built-in one."),
                ),
                _ => (
                    self.tr("Đang chờ Discord", "Waiting for Discord"),
                    self.tr("Mở app Discord trên máy này. MapLyric tự thử lại mỗi 5 giây.", "Open the Discord app on this computer. MapLyric tries again every 5 seconds."),
                ),
            };
            message(ui, p, title, text);
            if data["status"] == "denied" {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    if primary(ui, p, self.tr("Mở cài đặt quyền", "Open the permission settings"), true) {
                        let page = "x-apple.systempreferences:com.apple.preference.security?Privacy_Automation";
                        let _ = Command::new("open").arg(page).spawn();
                    }
                });
            }
            if data["status"] == "no_id" || data["status"] == "rejected" {
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    if primary(ui, p, self.tr("Mở Cài đặt", "Open Settings"), true) {
                        self.open_page(Page::Settings);
                    }
                });
            }
            return;
        }

        let app_id = data["app_id"].as_str().unwrap_or("");
        let small = now["small"].as_str();
        self.cover.update(ui.ctx(), now["large"].as_str().unwrap_or(""), app_id, Duration::ZERO);
        if let Some(small) = small {
            self.player.update(ui.ctx(), small, app_id, Duration::ZERO);
        }

        let text = |key: &str| now[key].as_str().unwrap_or("").to_string();
        let (title, artist) = (text("title"), text("artist"));
        let lyrics: Vec<(f64, &str)> = now["lyrics"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|l| Some((l[0].as_f64()?, l[1].as_str()?)))
            .collect();
        let index = |key: &str| now[key].as_u64().map(|i| i as usize);
        let current = now["shown"].as_str().unwrap_or("");
        let song = format!("{title} - {artist}");
        if self.sync_song != song {
            self.sync_song.clone_from(&song);
            self.sync = Sync::Off;
        }

        // the card, laid out like the one on Discord
        card(p).show(ui, |ui| {
            let heading = format!("Listening to {}", now["activity"].as_str().unwrap_or(""));
            ui.add(egui::Label::new(RichText::new(heading).font(semi(12.5)).color(p.text)).truncate());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 14.0;
                let (rect, _) = ui.allocate_exact_size(vec2(72.0, 72.0), Sense::hover());
                draw_cover(ui, p, rect, &self.cover.picture);
                if let (Some(_), Picture::Ready(logo)) = (small, &self.player.picture) {
                    let at = Rect::from_center_size(rect.max - vec2(7.0, 7.0), vec2(24.0, 24.0));
                    ui.painter().circle_filled(at.center(), 15.0, p.card);
                    egui::Image::from_texture(logo).corner_radius(12).paint_at(ui, at);
                }
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 3.0;
                    ui.set_width(ui.available_width());
                    let (first, second) = if current.is_empty() {
                        (song.as_str(), if lyrics.is_empty() { "" } else { crate::INSTRUMENTAL })
                    } else {
                        (current, song.as_str())
                    };
                    ui.add(egui::Label::new(RichText::new(first).font(semi(15.0)).color(p.text)).truncate());
                    ui.add(egui::Label::new(RichText::new(second).color(p.muted)).truncate());
                    ui.add_space(4.0);
                    let (position, duration) = (now["position"].as_f64().unwrap_or(0.0), now["duration"].as_f64().unwrap_or(0.0));
                    progress(ui, p, position, duration);
                });
            });
        });
        ui.add_space(6.0);
        let source = match now["source"].as_str() {
            Some("browser") => self.tr("trình duyệt", "browser"),
            Some("computer") => self.tr("máy tính", "computer"),
            Some(other) => other,
            None => "",
        };
        ui.label(
            RichText::new(format!("{} {source}", self.tr("Đang hiện trên Discord, phát từ", "Showing on Discord, playing from")))
                .size(12.5)
                .color(p.muted),
        );
        if let Some(reason) = now["refused"].as_str().filter(|r| !r.is_empty()) {
            let text = self.tr("Discord không nhận nội dung này:", "Discord refused this:");
            ui.label(RichText::new(format!("{text} {reason}")).size(12.5).color(p.pink));
        }
        ui.add_space(12.0);

        // the bottom row first, so the lyrics get the rest of the height
        egui::Panel::bottom("tools")
            .frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 10, bottom: 0 }))
            .show_separator_line(false)
            .show(ui, |ui| self.tools(ui, p, data, !lyrics.is_empty()));
        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            if now["search"] == "searching" {
                message(ui, p, self.tr("Đang tìm lyric", "Looking for lyrics"), "");
            } else if now["search"] == "retrying" {
                message(
                    ui,
                    p,
                    self.tr("Chưa tải được lyric", "Could not download the lyrics"),
                    self.tr(
                        "Trang lyric đang chậm hoặc mạng bị chập chờn. MapLyric đang tự thử lại.",
                        "The lyrics site is slow or the network is unstable. MapLyric keeps trying.",
                    ),
                );
            } else if lyrics.is_empty() {
                let file = format!("{}.lrc", file_name(&title, &artist));
                message(
                    ui,
                    p,
                    self.tr("Chưa có lyric cho bài này", "No lyrics for this song"),
                    &if self.en {
                        format!("Discord shows the song name. You can add your own lyrics: put \"{file}\" in the lyrics folder.")
                    } else {
                        format!("Discord vẫn hiện tên bài. Bạn có thể tự thêm lyric: bỏ file \"{file}\" vào thư mục lyrics.")
                    },
                );
                ui.add_space(12.0);
                ui.vertical_centered(|ui| {
                    if ui.button(self.tr("Mở thư mục lyrics", "Open the lyrics folder")).clicked() {
                        open_folder("lyrics");
                    }
                });
            } else {
                self.lyrics(ui, p, &song, &lyrics, index("heard"));
            }
        });
    }

    fn lyrics(&mut self, ui: &mut Ui, p: &Palette, song: &str, lyrics: &[(f64, &str)], line: Option<usize>) {
        let target = (song.to_string(), line.unwrap_or(0));
        let picking = self.sync == Sync::Picking;
        // the list must not move away under the pointer
        let moved = !picking && self.scrolled_to.as_ref() != Some(&target);
        egui::ScrollArea::vertical().id_salt(song).auto_shrink(false).show(ui, |ui| {
            let half = ui.clip_rect().height() / 2.0 - 20.0;
            ui.spacing_mut().item_spacing.y = 12.0;
            ui.add_space(half.min(60.0));
            for (i, (_, text)) in lyrics.iter().enumerate() {
                let active = line == Some(i);
                let text = if text.is_empty() { "• • •" } else { text };
                let label = if picking {
                    self.pick_line(ui, p, i, text)
                } else if active {
                    ui.add(egui::Label::new(RichText::new(text).font(semi(20.0)).color(p.pink)).wrap())
                } else {
                    ui.add(egui::Label::new(RichText::new(text).size(16.0).color(p.muted)).wrap())
                };
                if moved && i == target.1 {
                    label.scroll_to_me(Some(Align::Center));
                }
            }
            ui.add_space(half.max(0.0));
        });
        if moved {
            self.scrolled_to = Some(target);
        }
    }

    /// One line of the song as a button.
    fn pick_line(&mut self, ui: &mut Ui, p: &Palette, index: usize, text: &str) -> egui::Response {
        let button = egui::Button::new(RichText::new(text).size(16.0).color(p.text))
            .wrap()
            .min_size(vec2(ui.available_width() - 14.0, 0.0));
        let response = ui.add(button).on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.clicked() {
            let before = self.data.lock().unwrap()["now"]["shift"].as_f64().unwrap_or(0.0);
            self.change(json!({"sync_line": index}));
            self.sync = Sync::Done(before);
            self.scrolled_to = None;
        }
        response
    }

    /// "sớm hơn 2,0 giây"
    fn shift_text(&self, shift: f64) -> String {
        let seconds = self.seconds(shift.abs());
        match (shift, self.en) {
            (0.0, false) => "giữ nguyên bản gốc".into(),
            (0.0, true) => "original timing".into(),
            (s, false) if s > 0.0 => format!("sớm hơn {seconds} giây"),
            (_, false) => format!("trễ hơn {seconds} giây"),
            (s, true) if s > 0.0 => format!("{seconds} s earlier"),
            (_, true) => format!("{seconds} s later"),
        }
    }

    fn seconds(&self, value: f64) -> String {
        let text = format!("{value:.1}");
        if self.en { text } else { text.replace('.', ",") }
    }

    fn tools(&mut self, ui: &mut Ui, p: &Palette, data: &Value, has_lyrics: bool) {
        let shift = data["now"]["shift"].as_f64().unwrap_or(0.0);
        if !has_lyrics {
            self.sync = Sync::Off;
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.search_again(ui));
            return;
        }
        match self.sync {
            Sync::Picking => {
                card(p).stroke(Stroke::new(1.5, p.pink)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(self.tr("Bấm vào câu đang được hát", "Click the line being sung")).font(semi(15.0)).color(p.text));
                    ui.label(RichText::new(self.tr(
                        "Nghe nhạc, ca sĩ vừa cất giọng ở câu nào thì bấm ngay câu đó ở danh sách trên.",
                        "Listen, and click a line in the list above right when the singer starts it.",
                    )).color(p.muted));
                    ui.add_space(4.0);
                    if ui.button(self.tr("Huỷ", "Cancel")).clicked() {
                        self.sync = Sync::Off;
                    }
                });
                return;
            }
            Sync::Done(before) => {
                card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(RichText::new(self.tr("Đã căn xong", "Synced")).font(semi(15.0)).color(p.pink));
                    let text = if self.en {
                        format!("Lyrics now run {}. MapLyric remembers this for the song.", self.shift_text(shift))
                    } else {
                        format!("Lyric {}. App nhớ cho bài này, lần sau tự khớp.", self.shift_text(shift))
                    };
                    ui.label(RichText::new(text).color(p.muted));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        if primary(ui, p, self.tr("Xong", "Done"), true) {
                            self.sync = Sync::Off;
                        }
                        if ui.button(self.tr("Căn lại", "Try again")).clicked() {
                            self.sync = Sync::Picking;
                        }
                        if ui.button(self.tr("Hoàn tác", "Undo")).clicked() {
                            self.change(json!({"shift": before}));
                            self.sync = Sync::Off;
                        }
                    });
                });
                return;
            }
            Sync::Off => {}
        }

        if self.adjusting {
            card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                self.adjust(ui, p, data, shift);
            });
            ui.add_space(10.0);
        } else if shift != 0.0 {
            let text = format!("{} {}", self.tr("Bài này đang chỉnh lyric", "Lyrics of this song run"), self.shift_text(shift));
            ui.label(RichText::new(text).size(12.5).color(p.muted));
            ui.add_space(6.0);
        }
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            if primary(ui, p, "Autosync", true) {
                self.sync = Sync::Picking;
                self.adjusting = false;
            }
            let label = if self.adjusting { self.tr("Đóng chỉnh tay", "Close") } else { self.tr("Chỉnh tay", "Adjust") };
            if ui.button(label).clicked() {
                self.adjusting = !self.adjusting;
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| self.search_again(ui));
        });
    }

    fn search_again(&mut self, ui: &mut Ui) {
        if ui.button(self.tr("Tìm lại lyric", "Search again")).clicked() {
            self.change(json!({"refetch": true}));
        }
    }

    fn adjust(&mut self, ui: &mut Ui, p: &Palette, data: &Value, shift: f64) {
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.tr("Bài này", "This song")).font(semi(14.0)).color(p.text));
            ui.label(RichText::new(self.shift_text(shift)).color(p.pink));
            if shift != 0.0 {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(self.tr("Về gốc", "Reset")).clicked() {
                        self.change(json!({"shift": 0.0}));
                    }
                });
            }
        });
        ui.add_space(2.0);
        let sides = [
            (self.tr("Lyric chạy trước nhạc", "Lyrics ahead of the music"), [-0.5, -0.1]),
            (self.tr("Lyric chạy sau nhạc", "Lyrics behind the music"), [0.1, 0.5]),
        ];
        ui.columns(2, |columns| {
            for (ui, (title, steps)) in columns.iter_mut().zip(sides) {
                ui.label(RichText::new(title).size(12.5).color(p.muted));
                ui.horizontal(|ui| {
                    for step in steps {
                        let text = format!("{}{}", if step < 0.0 { "−" } else { "+" }, self.seconds(f64::abs(step)));
                        if ui.add(egui::Button::new(text).min_size(vec2(64.0, 30.0))).clicked() {
                            self.change(json!({"shift": shift + step}));
                        }
                    }
                });
            }
        });

        ui.add_space(8.0);
        ui.separator();
        let delay = data["delay"].as_f64().unwrap_or(0.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(self.tr("Độ trễ của Discord", "Discord's delay")).font(semi(14.0)).color(p.text));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let mut change = 0.0;
                if ui.add(egui::Button::new("+").min_size(vec2(32.0, 30.0))).clicked() {
                    change = 0.5;
                }
                let text = format!("{} {}", self.seconds(delay), self.tr("giây", "s"));
                ui.add_sized([64.0, 30.0], egui::Label::new(RichText::new(text).color(p.text)));
                if ui.add(egui::Button::new("−").min_size(vec2(32.0, 30.0))).clicked() {
                    change = -0.5;
                }
                if change != 0.0 {
                    self.change(json!({"delay": (delay + change).clamp(0.0, 15.0)}));
                }
            });
        });
        ui.label(RichText::new(self.tr(
            "Dùng cho mọi bài. Lyric trong app đúng mà trên Discord tới muộn thì tăng, tới sớm thì giảm.",
            "For every song. If the lyrics are right here but late on Discord, raise it. If they are early there, lower it.",
        )).size(12.5).color(p.muted));
    }

    fn guide(&mut self, ui: &mut Ui, p: &Palette) {
        let vi: &[(&str, &[&str])] = &[
            ("Bắt đầu", &[
                "Mở app Discord trên máy này và đăng nhập.",
                "Trong Cài đặt của Discord, tìm mục Activity Privacy và bật Share my activity.",
                "Phát nhạc. Lyric tự hiện lên hồ sơ Discord của bạn.",
            ]),
            ("Lyric bị lệch: dùng Autosync", &[
                "Ở trang Đang phát, bấm Autosync.",
                "Nghe nhạc, ca sĩ vừa cất giọng ở câu nào thì bấm ngay câu đó.",
                "Xem câu tô hồng có chạy đúng theo nhạc không. Đúng thì bấm Xong, chưa đúng thì bấm Căn lại.",
                "App nhớ cho từng bài, lần sau nghe lại không cần căn nữa.",
            ]),
            ("Vẫn lệch một chút: Chỉnh tay", &[
                "Lyric chạy trước nhạc thì bấm −0,5 hoặc −0,1.",
                "Lyric chạy sau nhạc thì bấm +0,5 hoặc +0,1.",
                "Bấm Về gốc để bỏ hết chỉnh sửa của bài đó.",
            ]),
            ("Trong app đúng, trên Discord vẫn chậm", &[
                "Discord luôn hiện chậm hơn một chút, nên app gửi lyric sớm để bù.",
                "Bấm Chỉnh tay, rồi tăng Độ trễ của Discord nếu lyric trên Discord tới muộn, giảm nếu tới sớm. Mức này dùng cho mọi bài.",
                "Discord giới hạn số lần cập nhật, nên bài hát nhanh có thể bị bỏ bớt vài câu.",
            ]),
            ("Sai lyric hoặc không có lyric", &[
                "Bấm Tìm lại lyric để tải lại.",
                "Vẫn sai thì tự thêm file .lrc vào thư mục lyrics. Tên file phải là Tên bài - Nghệ sĩ.lrc.",
            ]),
            ("Đổi ảnh và tên trạng thái", &[
                "Vào Cài đặt, bấm Chọn ảnh từ máy, kéo và lăn chuột cho vừa khung rồi bấm Tải lên và dùng.",
                "Tên trạng thái là phần sau chữ Listening to. Ghi {song}, {artist} hoặc {app} để tự điền theo bài.",
            ]),
            ("Không hiện gì trên Discord", &[
                "Kiểm tra công tắc ở góc trên đang bật và trạng thái Discord không để Ẩn.",
                "Nếu đã nhập Application ID riêng, thử xoá đi để dùng ID có sẵn.",
            ]),
            ("Cập nhật", &[
                "Có bản mới thì MapLyric báo, rồi tự cài khi bạn dừng nhạc và đóng cửa sổ. Muốn cài ngay, bấm Cập nhật ngay.",
                "Không muốn tự cài thì tắt Tự cài bản mới trong Cài đặt.",
            ]),
            ("Đóng và thoát", &[
                "Đóng cửa sổ thì app vẫn chạy ngầm. Bấm icon hồng cạnh đồng hồ để mở lại.",
                "Muốn tắt hẳn, bấm Thoát MapLyric trong Cài đặt.",
            ]),
        ];
        let en: &[(&str, &[&str])] = &[
            ("Getting started", &[
                "Open the Discord app on this computer and log in.",
                "In Discord's settings, find Activity Privacy and turn on Share my activity.",
                "Play some music. The lyrics show up on your Discord profile.",
            ]),
            ("Lyrics out of time: use Autosync", &[
                "On the Playing page, click Autosync.",
                "Listen, and click a line right when the singer starts it.",
                "Check that the pink line follows the music. If it does, click Done. If not, click Try again.",
                "MapLyric remembers each song, so you only do this once.",
            ]),
            ("Still slightly off: Adjust", &[
                "If the lyrics are ahead of the music, click −0.5 or −0.1.",
                "If the lyrics are behind the music, click +0.5 or +0.1.",
                "Click Reset to drop all changes for that song.",
            ]),
            ("Right in the app, late on Discord", &[
                "Discord always shows things a little late, so MapLyric sends lyrics early.",
                "Click Adjust, then raise Discord's delay if the lyrics are late on Discord, or lower it if they are early. It applies to every song.",
                "Discord limits how often a status can change, so fast songs may skip a few lines.",
            ]),
            ("Wrong or missing lyrics", &[
                "Click Search again to download them again.",
                "If they are still wrong, put your own .lrc file in the lyrics folder. It must be named Song title - Artist.lrc.",
            ]),
            ("Image and activity name", &[
                "In Settings, click Choose from computer, drag and scroll to fit the frame, then click Upload and use.",
                "The activity name is what follows Listening to. Use {song}, {artist} or {app} to fill in the current song.",
            ]),
            ("Nothing shows on Discord", &[
                "Check that the switch at the top is on and your Discord status is not Invisible.",
                "If you entered your own Application ID, try clearing it to use the built-in one.",
            ]),
            ("Updates", &[
                "MapLyric tells you about a new version, then installs it once the music stops and the window is closed. To install it now, click Update now.",
                "To stop that, turn off Install new versions by itself in Settings.",
            ]),
            ("Closing and quitting", &[
                "MapLyric keeps running when you close the window. Click the pink icon next to the clock to open it again.",
                "To stop it, click Quit MapLyric in Settings.",
            ]),
        ];
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            ui.set_width(ui.available_width() - 12.0);
            for (n, (title, steps)) in (if self.en { en } else { vi }).iter().enumerate() {
                let in_order = n < 2;
                ui.add_space(10.0);
                ui.label(RichText::new(*title).font(semi(15.0)).color(p.text));
                ui.add_space(2.0);
                for (i, step) in steps.iter().enumerate() {
                    ui.horizontal_top(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        ui.add_sized([16.0, 18.0], egui::Label::new(RichText::new(if in_order { format!("{}.", i + 1) } else { "•".into() }).color(p.pink)));
                        ui.add(egui::Label::new(RichText::new(*step).color(p.muted)).wrap());
                    });
                }
            }
            ui.add_space(12.0);
        });
    }

    fn settings(&mut self, ui: &mut Ui, p: &Palette, data: &Value) {
        if let Some(crop) = &mut self.crop {
            match crop.show(ui, p, self.en) {
                Outcome::Editing => {}
                Outcome::Cancelled => self.crop = None,
                Outcome::Done(link) => {
                    self.crop = None;
                    self.change(json!({"image": link}));
                    self.form.image.clone_from(&link);
                    if let Some(saved) = &mut self.saved {
                        saved.image = link;
                    }
                    self.saved_at = Some(Instant::now());
                }
            }
            return;
        }
        let id = self.form.client_id.trim().to_string();
        let built_in = data["built_in_id"].as_str().filter(|i| valid_id(i));
        let app_id = if id.is_empty() { built_in.unwrap_or("").to_string() } else { id.clone() };
        let image = self.form.image.trim().to_string();
        self.preview.update(ui.ctx(), &image, &app_id, Duration::from_millis(500));
        let id_ok = id.is_empty() || valid_id(&id);

        egui::Panel::bottom("save")
            .frame(egui::Frame::new().inner_margin(Margin { left: 0, right: 0, top: 12, bottom: 0 }))
            .show_separator_line(false)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    let changed = self.saved.as_ref() != Some(&self.form);
                    // a saved link that does not load right now must not block the other fields
                    let image_ok = self.saved.as_ref().is_some_and(|s| s.image == self.form.image)
                        || !matches!(self.preview.picture, Picture::Loading | Picture::Bad(..));
                    if primary(ui, p, self.tr("Lưu", "Save"), changed && image_ok && id_ok) {
                        self.change(json!({
                            "name": self.form.name, "activity": self.form.activity, "image": self.form.image,
                            "client_id": self.form.client_id,
                        }));
                        self.saved = Some(self.form.clone());
                        self.saved_at = Some(Instant::now());
                    }
                    if self.saved_at.is_some_and(|t| t.elapsed() < Duration::from_secs(3)) {
                        ui.label(RichText::new(self.tr("Đã lưu", "Saved")).color(p.muted));
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if ui.button(self.tr("Thoát MapLyric", "Quit MapLyric")).clicked() {
                            api::post(json!({"quit": true}));
                            ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                        }
                    });
                });
            });

        egui::CentralPanel::default().frame(egui::Frame::new()).show(ui, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                // keep the scroll bar off the fields
                ui.set_width(ui.available_width() - 10.0);
                ui.spacing_mut().item_spacing.y = 6.0;

                field(ui, p, self.tr("Tên của bạn", "Your name"), self.tr("Hiện khi rê chuột vào icon nhạc trên Discord.", "Shown when someone points at the music icon on Discord."));
                let hint = self.tr("Mình", "Me");
                ui.add(input(&mut self.form.name, hint).char_limit(32));

                field(ui, p, self.tr("Tên trạng thái", "Activity name"), self.tr("Phần sau chữ \"Listening to\". Ghi {song}, {artist} hoặc {app} để tự điền theo bài.", "What follows \"Listening to\". Use {song}, {artist} or {app} to fill in the current song."));
                ui.add(input(&mut self.form.activity, "MapLyric").char_limit(100));

                field(ui, p, self.tr("Ảnh lớn", "Large image"), self.tr("Chọn ảnh từ máy, dán link https, hoặc ghi tên ảnh trong ứng dụng Discord của bạn.", "Choose an image from your computer, paste an https link, or type the name of an image in your Discord application."));
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 12.0;
                    let (rect, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
                    draw_cover(ui, p, rect, &self.preview.picture);
                    ui.vertical(|ui| {
                        ui.add(input(&mut self.form.image, "https://...").char_limit(256));
                        if ui.button(self.tr("Chọn ảnh từ máy", "Choose from computer")).clicked() {
                            if let Some(path) = crop::choose_file() {
                                self.crop = Crop::load(ui.ctx(), &path);
                                self.bad_file = self.crop.is_none();
                            }
                        }
                        if self.bad_file {
                            let text = self.tr("Không mở được file này. Hãy chọn ảnh PNG, JPG, GIF hoặc WebP.", "This file could not be opened. Choose a PNG, JPG, GIF or WebP image.");
                            ui.label(RichText::new(text).size(12.5).color(p.error));
                        }
                        let (text, color) = match &self.preview.picture {
                            Picture::Loading => (self.tr("Đang tải ảnh...", "Loading the image..."), p.muted),
                            Picture::Bad(vi, en) => (self.tr(vi, en), p.error),
                            Picture::Missing => (self.tr("Ứng dụng Discord này không có ảnh tên đó. Discord sẽ hiện ảnh logo.", "This Discord application has no image with that name. Discord will show the logo image."), p.error),
                            Picture::Unknown if !image.is_empty() => (self.tr("Không xem trước được ảnh này.", "This image has no preview."), p.muted),
                            _ => ("", p.muted),
                        };
                        if !text.is_empty() {
                            ui.label(RichText::new(text).size(12.5).color(color));
                        }
                    });
                });

                if id_ok {
                    field(ui, p, "Discord Application ID", if built_in.is_some() {
                        self.tr("Không bắt buộc. Để trống sẽ dùng ID có sẵn của MapLyric.", "Optional. Leave it empty to use MapLyric's built-in ID.")
                    } else {
                        self.tr("Bản này chưa có ID sẵn, bạn cần dán ID của mình.", "This build has no built-in ID, so paste your own.")
                    });
                } else {
                    let p = &Palette { muted: p.error, ..*p };
                    field(ui, p, "Discord Application ID", self.tr("ID chỉ gồm chữ số, dài 17 đến 20 số.", "The ID has digits only, 17 to 20 of them."));
                }
                ui.add(input(&mut self.form.client_id, "").char_limit(32));
                ui.hyperlink_to(self.tr("Lấy ID ở Discord Developer Portal", "Get an ID on the Discord Developer Portal"), PORTAL);

                ui.add_space(10.0);
                let mut on = data["autostart"] == true;
                if !on && data["can_autostart"] == false {
                    let text = self.tr(
                        "Muốn tự chạy khi mở máy: kéo MapLyric vào thư mục Applications rồi mở lại.",
                        "To start with the computer: move MapLyric to the Applications folder and open it again.",
                    );
                    ui.label(RichText::new(text).size(12.5).color(p.muted));
                    ui.add_space(6.0);
                } else {
                    ui.horizontal(|ui| {
                        let label = self.tr("Tự chạy khi mở máy", "Start when the computer starts");
                        ui.label(RichText::new(label).font(semi(14.0)).color(p.text));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if toggle(ui, p, &mut on, label) {
                                self.change(json!({"autostart": on}));
                            }
                        });
                    });
                    ui.add_space(6.0);
                }
                self.update_settings(ui, p, &data["update"]);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(self.tr("Ngôn ngữ", "Language")).font(semi(14.0)).color(p.text));
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        for (code, name) in [("en", "English"), ("vi", "Tiếng Việt")] {
                            let selected = (code == "en") == self.en;
                            if ui.selectable_label(selected, name).clicked() && !selected {
                                self.change(json!({"lang": code}));
                            }
                        }
                    });
                });
                ui.add_space(6.0);
                if ui.button(self.tr("Mở thư mục cài đặt", "Open the settings folder")).clicked() {
                    open_folder("");
                }
                ui.add_space(8.0);
            });
        });
    }
}

fn open_folder(name: &str) {
    let tool = if cfg!(windows) { "explorer" } else { "open" };
    let _ = Command::new(tool).arg(data_dir().join(name)).spawn();
}

// ---- look ----

pub fn semi(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semi".into()))
}

fn style(ctx: &egui::Context) {
    let mut fonts = FontDefinitions::default();
    let regular = FontData::from_static(include_bytes!("../assets/BeVietnamPro-Regular.ttf"));
    let bold = FontData::from_static(include_bytes!("../assets/BeVietnamPro-SemiBold.ttf"));
    fonts.font_data.insert("regular".into(), Arc::new(regular));
    fonts.font_data.insert("semi".into(), Arc::new(bold));
    let normal = fonts.families.entry(FontFamily::Proportional).or_default();
    normal.insert(0, "regular".into());
    let mut strong = normal.clone();
    strong[0] = "semi".into();
    fonts.families.insert(FontFamily::Name("semi".into()), strong);
    ctx.set_fonts(fonts);

    for (theme, p) in [(egui::Theme::Light, &LIGHT), (egui::Theme::Dark, &DARK)] {
        ctx.style_mut_of(theme, |s| {
            s.text_styles.insert(egui::TextStyle::Body, FontId::proportional(14.0));
            s.text_styles.insert(egui::TextStyle::Button, FontId::proportional(14.0));
            s.spacing.button_padding = vec2(12.0, 6.0);
            s.spacing.interact_size.y = 30.0;
            s.interaction.selectable_labels = false;
            let v = &mut s.visuals;
            v.panel_fill = p.bg;
            v.window_fill = p.bg;
            v.extreme_bg_color = p.card;
            v.text_edit_bg_color = Some(p.card);
            v.hyperlink_color = p.pink;
            v.selection.bg_fill = p.pink.gamma_multiply(0.28);
            v.selection.stroke = Stroke::new(1.5, p.pink);
            let w = &mut v.widgets;
            for state in [&mut w.noninteractive, &mut w.inactive, &mut w.hovered, &mut w.active, &mut w.open] {
                state.corner_radius = CornerRadius::same(8);
                state.expansion = 0.0;
                state.fg_stroke = Stroke::new(1.0, p.text);
                state.bg_stroke = Stroke::new(1.0, p.line);
                state.bg_fill = p.card;
                state.weak_bg_fill = p.card;
            }
            w.hovered.bg_stroke = Stroke::new(1.0, p.pink);
            w.active.bg_stroke = Stroke::new(1.0, p.pink);
            w.active.weak_bg_fill = p.line;
        });
    }
}

/// Seconds that a page takes to come in, and that the logo is alone when the window opens.
const TURN: f32 = 0.22;
const INTRO: f32 = 0.55;

/// Fast first, then slowing down.
fn ease(t: f32) -> f32 {
    1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3)
}

/// False when animations are turned off in the settings of Windows.
fn motion_wanted() -> bool {
    #[cfg(windows)]
    unsafe {
        use windows::core::BOOL;
        use windows::Win32::UI::WindowsAndMessaging::{SystemParametersInfoW, SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS};
        let mut on = BOOL(1);
        let known = SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, Some((&raw mut on).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        return known.is_err() || on.as_bool();
    }
    #[cfg(not(windows))]
    true
}

/// The three lyric lines of the app icon write themselves, then the window appears.
fn splash(ctx: &egui::Context, p: &Palette, age: f32, opacity: f32) {
    let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("splash"));
    let mut painter = ctx.layer_painter(layer);
    painter.set_opacity(opacity);
    let window = ctx.content_rect();
    painter.rect_filled(window, 0, p.bg);
    for (i, (width, color)) in [(56.0, p.muted), (92.0, p.pink), (56.0, p.muted)].into_iter().enumerate() {
        let width = width * ease((age - 0.1 * i as f32) / 0.32);
        if width > 1.0 {
            let center = window.center() + vec2(0.0, 24.0 * (i as f32 - 1.0));
            painter.rect_filled(Rect::from_center_size(center, vec2(width, 10.0)), 5, color);
        }
    }
}

fn card(p: &Palette) -> egui::Frame {
    egui::Frame::new().fill(p.card).stroke(Stroke::new(1.0, p.line)).corner_radius(14).inner_margin(14)
}

fn message(ui: &mut Ui, p: &Palette, title: &str, text: &str) {
    ui.add_space((ui.available_height() * 0.28).min(150.0));
    ui.vertical_centered(|ui| {
        ui.set_max_width(320.0);
        ui.label(RichText::new(title).font(semi(18.0)).color(p.text));
        if !text.is_empty() {
            ui.add_space(4.0);
            ui.label(RichText::new(text).color(p.muted));
        }
    });
}

fn field(ui: &mut Ui, p: &Palette, title: &str, note: &str) {
    ui.add_space(10.0);
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 1.0;
        ui.label(RichText::new(title).font(semi(14.0)).color(p.text));
        ui.label(RichText::new(note).size(12.5).color(p.muted));
    });
}

fn input<'a>(text: &'a mut String, hint: &'a str) -> egui::TextEdit<'a> {
    egui::TextEdit::singleline(text).hint_text(hint).desired_width(f32::INFINITY).margin(Margin::symmetric(10, 8))
}

pub fn primary(ui: &mut Ui, p: &Palette, text: &str, enabled: bool) -> bool {
    let on_pink = if ui.visuals().dark_mode { p.bg } else { Color32::WHITE };
    let button = egui::Button::new(RichText::new(text).font(semi(14.0)).color(on_pink)).fill(p.pink).stroke(Stroke::NONE);
    ui.add_enabled(enabled, button.min_size(vec2(84.0, 32.0))).clicked()
}

fn tab(ui: &mut Ui, p: &Palette, text: &str, selected: bool) -> (Rect, bool) {
    let color = if selected { p.text } else { p.muted };
    let response = ui.add(egui::Label::new(RichText::new(text).font(semi(17.0)).color(color)).sense(Sense::click()));
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, selected, text));
    let r = response.rect;
    if response.has_focus() && !selected {
        ui.painter().rect_filled(Rect::from_min_size(pos2(r.left(), r.bottom() + 1.0), vec2(r.width(), 3.0)), 2, p.line);
    }
    (r, response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked())
}

fn toggle(ui: &mut Ui, p: &Palette, on: &mut bool, label: &str) -> bool {
    let (rect, mut response) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Switch, true, *on, label));
    let t = ui.ctx().animate_bool_responsive(response.id, *on);
    let (off_fill, painter) = (p.muted, ui.painter());
    let fill = Color32::from_rgb(
        egui::lerp(off_fill.r() as f32..=p.pink.r() as f32, t) as u8,
        egui::lerp(off_fill.g() as f32..=p.pink.g() as f32, t) as u8,
        egui::lerp(off_fill.b() as f32..=p.pink.b() as f32, t) as u8,
    );
    painter.rect_filled(rect, 12, fill);
    if response.has_focus() {
        painter.rect_stroke(rect.expand(2.0), 14, Stroke::new(1.5, p.text), StrokeKind::Outside);
    }
    let x = egui::lerp(rect.left() + 12.0..=rect.right() - 12.0, t);
    painter.circle_filled(pos2(x, rect.center().y), 9.0, p.card);
    response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

fn draw_cover(ui: &Ui, p: &Palette, rect: Rect, picture: &Picture) {
    if let Picture::Ready(texture) = picture {
        egui::Image::from_texture(texture).corner_radius(10).paint_at(ui, rect);
        return;
    }
    // placeholder: the three lyric lines of the app icon
    ui.painter().rect_filled(rect, 10, p.line);
    let bar = |y: f32, width: f32, color: Color32| {
        let bar = Rect::from_center_size(pos2(rect.center().x, rect.center().y + y), vec2(rect.width() * width, 6.0));
        ui.painter().rect_filled(bar, 3, color);
    };
    bar(-14.0, 0.36, p.card);
    bar(0.0, 0.58, p.pink);
    bar(14.0, 0.36, p.card);
}

fn clock(seconds: f64) -> String {
    let s = seconds.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

fn progress(ui: &mut Ui, p: &Palette, position: f64, duration: f64) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    let position = if duration > 0.0 { position.min(duration) } else { position };
    let font = FontId::proportional(12.0);
    ui.painter().text(rect.left_center(), Align2::LEFT_CENTER, clock(position), font.clone(), p.muted);
    if duration <= 0.0 {
        return;
    }
    ui.painter().text(rect.right_center(), Align2::RIGHT_CENTER, clock(duration), font, p.muted);
    let bar = Rect::from_min_max(pos2(rect.left() + 40.0, rect.center().y - 2.0), pos2(rect.right() - 40.0, rect.center().y + 2.0));
    ui.painter().rect_filled(bar, 2, p.line);
    let done = Rect::from_min_size(bar.min, vec2(bar.width() * (position / duration) as f32, bar.height()));
    ui.painter().rect_filled(done, 2, p.text);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodes_images() {
        assert_eq!(decode(include_bytes!("../assets/icon.png")).unwrap().resolution(), [256, 256]);
        assert!(decode(b"<html>").is_none());
    }

    #[test]
    fn clock_text() {
        assert_eq!(clock(202.9), "3:22");
    }
}

//! Crop a picture from the computer to Discord's square and put it online.
//! Discord only shows images that have a public link.
use crate::window::{primary, semi, Palette};
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke, StrokeKind, TextureHandle, Ui};
use image::codecs::gif::{GifDecoder, GifEncoder, Repeat};
use image::codecs::jpeg::JpegEncoder;
use image::imageops::FilterType;
use image::{AnimationDecoder, DynamicImage, Frame, ImageDecoder, ImageReader};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::thread;
use std::time::Duration;

const MAX_SIDE: u32 = 2048;
const MAX_ZOOM: f32 = 6.0;
const STILL: u32 = 512;
const ANIMATED: u32 = 256;
const MAX_FRAMES: usize = 300;

/// The visible square: a center in image pixels, and a zoom of 1 (whole short side) or more.
#[derive(Clone, Copy)]
struct Square {
    size: egui::Vec2,
    center: egui::Pos2,
    zoom: f32,
}

impl Square {
    fn new(size: egui::Vec2) -> Self {
        Square { size, center: (size / 2.0).to_pos2(), zoom: 1.0 }
    }

    fn side(&self) -> f32 {
        self.size.min_elem() / self.zoom
    }

    fn rect(&self) -> Rect {
        Rect::from_center_size(self.center, vec2(self.side(), self.side()))
    }

    fn move_by(&mut self, delta: egui::Vec2) {
        let half = self.side() / 2.0;
        self.center.x = (self.center.x + delta.x).clamp(half, self.size.x - half);
        self.center.y = (self.center.y + delta.y).clamp(half, self.size.y - half);
    }

    /// `at` is a spot in the square, from (0, 0) to (1, 1), that stays in place.
    fn zoom_to(&mut self, zoom: f32, at: egui::Vec2) {
        let before = self.side();
        self.zoom = zoom.clamp(1.0, MAX_ZOOM);
        self.move_by((at - vec2(0.5, 0.5)) * (before - self.side()));
    }
}

pub enum Outcome {
    Editing,
    Cancelled,
    /// The link of the uploaded image.
    Done(String),
}

pub struct Crop {
    image: DynamicImage,
    /// The original file, kept for animated GIFs.
    gif: Option<Vec<u8>>,
    texture: TextureHandle,
    square: Square,
    upload: Option<Receiver<Result<String, Vec<String>>>>,
    errors: Vec<String>,
}

/// Shows the system's file dialog.
pub fn choose_file() -> Option<PathBuf> {
    #[cfg(any(windows, target_os = "macos"))]
    return rfd::FileDialog::new().add_filter("PNG, JPG, GIF, WebP", &["png", "jpg", "jpeg", "gif", "webp"]).pick_file();
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let out = std::process::Command::new("zenity").arg("--file-selection").output().ok()?;
        let path = String::from_utf8(out.stdout).ok()?.trim().to_string();
        (!path.is_empty()).then(|| path.into())
    }
}

/// Opens a picture, turned the way the camera meant it.
fn open(data: &[u8]) -> Option<DynamicImage> {
    let mut decoder = ImageReader::new(Cursor::new(data)).with_guessed_format().ok()?.into_decoder().ok()?;
    let orientation = decoder.orientation().ok()?;
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    if image.width().max(image.height()) > MAX_SIDE {
        image = image.resize(MAX_SIDE, MAX_SIDE, FilterType::Triangle);
    }
    Some(image)
}

impl Crop {
    pub fn load(ctx: &egui::Context, path: &Path) -> Option<Self> {
        let data = std::fs::read(path).ok()?;
        let image = open(&data)?;
        let rgba = image.to_rgba8();
        let size = [image.width() as usize, image.height() as usize];
        let pixels = egui::ColorImage::from_rgba_unmultiplied(size, &rgba);
        Some(Crop {
            texture: ctx.load_texture("crop", pixels, egui::TextureOptions::LINEAR),
            square: Square::new(vec2(image.width() as f32, image.height() as f32)),
            gif: data.starts_with(b"GIF8").then_some(data),
            image,
            upload: None,
            errors: Vec::new(),
        })
    }

    pub fn show(&mut self, ui: &mut Ui, p: &Palette, en: bool) -> Outcome {
        let tr = |vi: &'static str, english: &'static str| if en { english } else { vi };
        if let Some(result) = self.upload.as_ref().and_then(|u| u.try_recv().ok()) {
            self.upload = None;
            match result {
                Ok(link) => return Outcome::Done(link),
                Err(errors) => self.errors = errors,
            }
        }
        let busy = self.upload.is_some();
        let mut outcome = Outcome::Editing;

        ui.label(RichText::new(tr("Cắt ảnh cho vừa Discord", "Crop the image for Discord")).font(semi(18.0)).color(p.text));
        ui.label(RichText::new(tr("Kéo để di chuyển, lăn chuột để phóng to.", "Drag to move, scroll to zoom.")).color(p.muted));
        ui.add_space(10.0);

        let side = ui.available_width().min(ui.available_height() - if self.errors.is_empty() { 180.0 } else { 260.0 }).clamp(160.0, 420.0);
        ui.vertical(|ui| {
            let (frame, response) = ui.allocate_exact_size(vec2(side, side), if busy { Sense::hover() } else { Sense::drag() });
            if response.dragged() {
                self.square.move_by(-response.drag_delta() * self.square.side() / side);
            }
            if let (Some(at), false) = (response.hover_pos(), busy) {
                let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
                let factor = pinch * (scroll * 0.0015).exp();
                if factor != 1.0 {
                    self.square.zoom_to(self.square.zoom * factor, (at - frame.min) / side);
                }
            }
            let r = self.square.rect();
            let uv = Rect::from_min_max(
                pos2(r.min.x / self.square.size.x, r.min.y / self.square.size.y),
                pos2(r.max.x / self.square.size.x, r.max.y / self.square.size.y),
            );
            // same corner proportion as on Discord
            let corner = (side * 0.065) as u8;
            ui.painter().rect_filled(frame, corner, p.card);
            egui::Image::from_texture(&self.texture)
                .uv(uv)
                .corner_radius(corner)
                .tint(if busy { Color32::from_white_alpha(120) } else { Color32::WHITE })
                .paint_at(ui, frame);
            ui.painter().rect_stroke(frame, corner, Stroke::new(1.0, p.line), StrokeKind::Outside);
            response.on_hover_cursor(egui::CursorIcon::Grab);

            ui.add_space(10.0);
            let mut zoom = self.square.zoom;
            ui.spacing_mut().slider_width = side;
            ui.visuals_mut().widgets.inactive.bg_fill = p.line;
            let slider = egui::Slider::new(&mut zoom, 1.0..=MAX_ZOOM).show_value(false).trailing_fill(true);
            if ui.add_enabled(!busy, slider).changed() {
                self.square.zoom_to(zoom, vec2(0.5, 0.5));
            }
        });

        ui.add_space(8.0);
        let (note, color) = if !self.errors.is_empty() {
            (tr("Không trang nào nhận ảnh. Thử lại sau, hoặc dán link ảnh ở Cài đặt. Lý do từng trang:", "No site accepted the image. Try again later, or paste an image link in Settings. What each one said:"), p.error)
        } else {
            (tr(
                "Discord chỉ hiện ảnh có link công khai, nên ảnh sẽ được đưa lên freeimage.host (dự phòng catbox.moe, pomf.lain.la, qu.ax). Ai có link đều xem được và bạn không tự xoá được.",
                "Discord only shows images with a public link, so this one is uploaded to freeimage.host (or catbox.moe, pomf.lain.la, qu.ax). Anyone with the link can see it, and you can't delete it yourself.",
            ), p.muted)
        };
        ui.label(RichText::new(note).size(12.5).color(color));
        for error in &self.errors {
            ui.add(egui::Label::new(RichText::new(error).size(12.5).color(p.muted)).truncate()).on_hover_text(error);
        }
        ui.add_space(10.0);
        ui.horizontal(|ui| {
            if primary(ui, p, if busy { tr("Đang tải lên...", "Uploading...") } else { tr("Tải lên và dùng", "Upload and use") }, !busy) {
                self.errors.clear();
                self.upload = Some(self.start(ui.ctx().clone()));
            }
            if ui.button(tr("Huỷ", "Cancel")).clicked() {
                outcome = Outcome::Cancelled;
            }
        });
        outcome
    }

    fn start(&self, ctx: egui::Context) -> Receiver<Result<String, Vec<String>>> {
        let (send, receive) = channel();
        let (image, gif, square) = (self.image.clone(), self.gif.clone(), self.square);
        thread::spawn(move || {
            let file = gif.and_then(|g| crop_gif(&g, square)).or_else(|| crop_still(&image, square));
            let _ = send.send(match file {
                Some(file) => upload(&file, &HOSTS, &loads),
                None => Err(vec!["Không xử lý được ảnh này / This image could not be processed".into()]),
            });
            ctx.request_repaint();
        });
        receive
    }
}

/// Whole pixels of the square in an image that may be larger than the one on screen.
fn pixels(square: Square, width: u32, height: u32) -> (u32, u32, u32) {
    let scale = width as f32 / square.size.x;
    let r = square.rect();
    let side = ((square.side() * scale).round() as u32).clamp(1, width.min(height));
    let x = ((r.min.x * scale).round().max(0.0) as u32).min(width - side);
    let y = ((r.min.y * scale).round().max(0.0) as u32).min(height - side);
    (x, y, side)
}

struct File {
    data: Vec<u8>,
    extension: &'static str,
    mime: &'static str,
}

/// PNG if the image has see-through parts, JPG otherwise.
fn crop_still(image: &DynamicImage, square: Square) -> Option<File> {
    let (x, y, side) = pixels(square, image.width(), image.height());
    let out = image.crop_imm(x, y, side, side).resize_exact(STILL, STILL, FilterType::Lanczos3);
    let mut data = Vec::new();
    if out.to_rgba8().pixels().any(|p| p[3] < 255) {
        out.write_to(&mut Cursor::new(&mut data), image::ImageFormat::Png).ok()?;
        Some(File { data, extension: "png", mime: "image/png" })
    } else {
        JpegEncoder::new_with_quality(&mut data, 90).encode_image(&out.to_rgb8()).ok()?;
        Some(File { data, extension: "jpg", mime: "image/jpeg" })
    }
}

/// None if the GIF has a single frame.
fn crop_gif(gif: &[u8], square: Square) -> Option<File> {
    let mut data = Vec::new();
    let mut count = 0;
    {
        let mut encoder = GifEncoder::new_with_speed(&mut data, 10);
        encoder.set_repeat(Repeat::Infinite).ok()?;
        for frame in GifDecoder::new(Cursor::new(gif)).ok()?.into_frames().take(MAX_FRAMES) {
            let frame = frame.ok()?;
            let delay = frame.delay();
            let image = DynamicImage::ImageRgba8(frame.into_buffer());
            let (x, y, side) = pixels(square, image.width(), image.height());
            let out = image.crop_imm(x, y, side, side).resize_exact(ANIMATED, ANIMATED, FilterType::Triangle);
            encoder.encode_frame(Frame::from_parts(out.into_rgba8(), 0, 0, delay)).ok()?;
            count += 1;
        }
    }
    (count > 1).then_some(File { data, extension: "gif", mime: "image/gif" })
}

struct Host<'a> {
    name: &'a str,
    url: &'a str,
    fields: &'a [(&'a str, &'a str)],
    file_field: &'a str,
    /// Where the link is in a JSON answer. Empty = the answer is the link.
    link: &'a str,
}

const HOSTS: [Host; 4] = [
    Host {
        name: "freeimage.host",
        url: "https://freeimage.host/api/1/upload",
        // the public key from https://freeimage.host/page/api
        fields: &[("key", "6d207e02198a847aa98d0a2a901485a5"), ("action", "upload"), ("format", "json")],
        file_field: "source",
        link: "/image/url",
    },
    Host {
        name: "catbox.moe",
        url: "https://catbox.moe/user/api.php",
        fields: &[("reqtype", "fileupload")],
        file_field: "fileToUpload",
        link: "",
    },
    Host { name: "pomf.lain.la", url: "https://pomf.lain.la/upload.php", fields: &[], file_field: "files[]", link: "/files/0/url" },
    Host { name: "qu.ax", url: "https://qu.ax/upload", fields: &[("expiry", "-1")], file_field: "files[]", link: "/files/0/url" },
];

fn agent(seconds: u64) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(seconds))
        .user_agent(concat!("MapLyric/", env!("CARGO_PKG_VERSION")))
        .build()
}

fn loads(link: &str) -> bool {
    let mut data = Vec::new();
    agent(20).get(link).call().is_ok_and(|r| r.into_reader().take(12_000_000).read_to_end(&mut data).is_ok())
        && image::guess_format(&data).is_ok()
}

/// Tries each host in turn and returns the link to give to Discord, or why each one failed.
fn upload(file: &File, hosts: &[Host], loads: &dyn Fn(&str) -> bool) -> Result<String, Vec<String>> {
    let mut errors = Vec::new();
    let mut unchecked = None;
    for host in hosts {
        match post(file, host) {
            Ok(link) => {
                let served = for_discord(&link, file.extension == "gif");
                match [Some(served), Some(link.clone())].into_iter().flatten().find(|l| l.len() <= 256 && loads(l)) {
                    Some(works) => return Ok(works),
                    None => {
                        errors.push(format!("{}: ảnh đã lên nhưng không tải lại được / uploaded, but does not load", host.name));
                        unchecked.get_or_insert(link);
                    }
                }
            }
            Err(e) => errors.push(format!("{}: {e}", host.name)),
        }
    }
    // this computer may be the one that cannot reach it, Discord still can
    unchecked.ok_or(errors)
}

fn post(file: &File, host: &Host) -> Result<String, String> {
    let boundary = "maplyric-7f3a91c25e6b4d08";
    let mut body = Vec::new();
    for (name, value) in host.fields {
        body.extend(format!("--{boundary}\r\nContent-Disposition: form-data; name=\"{name}\"\r\n\r\n{value}\r\n").bytes());
    }
    // the original file name is not sent
    body.extend(
        format!(
            "--{boundary}\r\nContent-Disposition: form-data; name=\"{}\"; filename=\"image.{}\"\r\nContent-Type: {}\r\n\r\n",
            host.file_field, file.extension, file.mime
        )
        .bytes(),
    );
    body.extend(&file.data);
    body.extend(format!("\r\n--{boundary}--\r\n").bytes());

    let kind = format!("multipart/form-data; boundary={boundary}");
    let short = |text: String| text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect::<String>();
    let answer = match agent(60).post(host.url).set("Content-Type", &kind).send_bytes(&body) {
        Ok(response) => response.into_string().map_err(|e| short(e.to_string()))?,
        Err(ureq::Error::Status(code, response)) => {
            return Err(format!("HTTP {code} {}", short(response.into_string().unwrap_or_default())));
        }
        Err(ureq::Error::Transport(e)) => {
            return Err(short(format!("{} {}", e.kind(), e.message().unwrap_or(""))));
        }
    };
    let link = if host.link.is_empty() {
        answer.trim().to_string()
    } else {
        let json: serde_json::Value = serde_json::from_str(&answer).unwrap_or_default();
        json.pointer(host.link).and_then(|l| l.as_str()).unwrap_or("").replacen("http://", "https://", 1)
    };
    if !link.starts_with("https://") || link.contains(|c: char| c.is_whitespace() || "<>\"".contains(c)) {
        return Err(short(answer));
    }
    Ok(link)
}

/// Discord loads images more reliably through wsrv.nl than from the upload sites.
fn for_discord(link: &str, animated: bool) -> String {
    let size = if animated { "&w=256&h=256&n=-1" } else { "&w=512&h=512" };
    format!("https://wsrv.nl/?url={}{size}&fit=cover", urlencoding::encode(link))
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use std::io::Write;
    use std::net::TcpListener;

    fn halves(width: u32, height: u32, alpha: u8) -> RgbaImage {
        RgbaImage::from_fn(width, height, |x, _| if x < width / 2 { Rgba([255, 0, 0, alpha]) } else { Rgba([0, 0, 255, alpha]) })
    }

    #[test]
    fn square_stays_inside() {
        let mut s = Square::new(vec2(400.0, 200.0));
        assert_eq!(pixels(s, 400, 200), (100, 0, 200));
        s.move_by(vec2(-999.0, 50.0));
        assert_eq!(pixels(s, 400, 200), (0, 0, 200));
        s.zoom_to(2.0, vec2(1.0, 1.0)); // the bottom right corner stays in place
        assert_eq!(pixels(s, 400, 200), (100, 100, 100));
        assert_eq!(pixels(s, 800, 400), (200, 200, 200));
        s.zoom_to(0.1, vec2(0.0, 0.0));
        assert_eq!(s.side(), 200.0);
    }

    #[test]
    fn crops_what_is_shown() {
        let mut s = Square::new(vec2(400.0, 200.0));
        s.move_by(vec2(999.0, 0.0));
        let file = crop_still(&halves(400, 200, 255).into(), s).unwrap();
        let out = image::load_from_memory(&file.data).unwrap().into_rgb8();
        assert_eq!((file.extension, out.dimensions()), ("jpg", (512, 512)));
        assert!(out.get_pixel(20, 256)[2] > 200 && out.get_pixel(20, 256)[0] < 60);
        assert_eq!(crop_still(&halves(400, 200, 90).into(), s).unwrap().extension, "png");
    }

    #[test]
    fn keeps_gifs_moving() {
        let mut gif = Vec::new();
        {
            let mut e = GifEncoder::new(&mut gif);
            for _ in 0..3 {
                e.encode_frame(Frame::new(halves(60, 40, 255))).unwrap();
            }
        }
        let file = crop_gif(&gif, Square::new(vec2(60.0, 40.0))).unwrap();
        let frames = GifDecoder::new(Cursor::new(&file.data)).unwrap().into_frames().collect_frames().unwrap();
        assert_eq!((frames.len(), frames[0].buffer().dimensions()), (3, (256, 256)));
    }

    /// Answers one request and returns what it got.
    fn server(status: &'static str, answer: &'static str) -> (String, thread::JoinHandle<Vec<u8>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let job = thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let (mut data, mut chunk) = (Vec::new(), [0; 4096]);
            while !data.ends_with(b"--\r\n") {
                let n = stream.read(&mut chunk).unwrap();
                data.extend(&chunk[..n]);
            }
            write!(stream, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{answer}", answer.len()).unwrap();
            data
        });
        (url, job)
    }

    #[test]
    fn uploads_and_falls_back() {
        let (refuses, first) = server("412 Precondition Failed", "Invalid uploader");
        let (json, second) = server("200 OK", r#"{"status_code":200,"image":{"url":"http:\/\/iili.io\/a.jpg"}}"#);
        let hosts = [
            Host { name: "one", url: &refuses, fields: &[("reqtype", "fileupload")], file_field: "fileToUpload", link: "" },
            Host { name: "two", url: &json, fields: &[], file_field: "source", link: "/image/url" },
        ];
        let file = File { data: b"PIXELS".to_vec(), extension: "jpg", mime: "image/jpeg" };
        let link = upload(&file, &hosts, &|l| l.starts_with("https://wsrv.nl")).unwrap();
        assert_eq!(link, "https://wsrv.nl/?url=https%3A%2F%2Fiili.io%2Fa.jpg&w=512&h=512&fit=cover");
        let sent = String::from_utf8(first.join().unwrap()).unwrap();
        assert!(sent.contains("name=\"reqtype\"\r\n\r\nfileupload\r\n"));
        assert!(sent.contains("name=\"fileToUpload\"; filename=\"image.jpg\"\r\nContent-Type: image/jpeg\r\n\r\nPIXELS\r\n--"));
        assert!(String::from_utf8(second.join().unwrap()).unwrap().contains("name=\"source\""));
    }

    #[test]
    fn picks_a_link_that_loads() {
        let file = File { data: b"PIXELS".to_vec(), extension: "jpg", mime: "image/jpeg" };
        let (text, _job) = server("200 OK", "https://files.catbox.moe/a.jpg\n");
        let host = |url| Host { name: "one", url, fields: &[], file_field: "f", link: "" };
        assert_eq!(upload(&file, &[host(&text)], &|l| !l.contains("wsrv")).unwrap(), "https://files.catbox.moe/a.jpg");
        let (text, _job) = server("200 OK", "https://files.catbox.moe/a.jpg");
        assert_eq!(upload(&file, &[host(&text)], &|_| false).unwrap(), "https://files.catbox.moe/a.jpg");
    }

    #[test]
    fn says_why_it_failed() {
        let file = File { data: b"PIXELS".to_vec(), extension: "jpg", mime: "image/jpeg" };
        let (refuses, _job) = server("412 Precondition Failed", "Invalid\n uploader");
        let (odd, _job) = server("200 OK", "No request type given.");
        let host = |name, url| Host { name, url, fields: &[], file_field: "f", link: "" };
        let errors = upload(&file, &[host("a", &refuses), host("b", &odd), host("c", "http://127.0.0.1:1/")], &|_| true).unwrap_err();
        assert_eq!(errors[..2], ["a: HTTP 412 Invalid uploader", "b: No request type given."]);
        assert!(errors[2].starts_with("c: Connection Failed"), "{}", errors[2]);
    }
}

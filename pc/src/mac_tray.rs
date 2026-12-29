//! macOS menu bar icon.
use crate::{api, icon_pixels};
use objc2_foundation::{NSActivityOptions, NSProcessInfo, NSString};
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIconBuilder};

pub fn run() -> ! {
    // otherwise macOS slows the lyric loop down, because there is no window
    let _awake = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
        NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
        &NSString::from_str("Lyrics in time with the music"),
    );

    let mut event_loop = EventLoopBuilder::<MenuEvent>::with_user_event().build();
    // menu bar only, no Dock icon
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = proxy.send_event(event);
    }));

    let open = MenuItem::new("Mở MapLyric / Open", true, None);
    let toggle = MenuItem::new("Bật, tắt / Turn on, off", true, None);
    let quit = MenuItem::new("Thoát / Quit", true, None);
    let mut tray = None;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            // macOS requires the icon to be created after the event loop starts
            Event::NewEvents(StartCause::Init) => {
                let menu = Menu::new();
                menu.append_items(&[&open, &toggle, &quit]).expect("menu");
                tray = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("MapLyric")
                    .with_title("♪")
                    .with_icon(Icon::from_rgba(icon_pixels(32), 32, 32).expect("icon"))
                    .build()
                    .ok();
            }
            Event::UserEvent(event) => {
                if event.id == open.id() {
                    api::open_window();
                } else if event.id == toggle.id() {
                    api::set_paused(!api::paused());
                } else if event.id == quit.id() {
                    tray.take();
                    api::close_window();
                    *control_flow = ControlFlow::Exit;
                }
            }
            // the user opened MapLyric.app while it is already running
            Event::Reopen { .. } => api::open_window(),
            _ => {}
        }
    })
}

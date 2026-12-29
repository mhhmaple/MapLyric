//! macOS menu bar icon.
use crate::{data_dir, ui};
use std::fs;
use tao::event::{Event, StartCause};
use tao::event_loop::{ControlFlow, EventLoopBuilder};
use tao::platform::macos::{ActivationPolicy, EventLoopExtMacOS};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{Icon, TrayIconBuilder};

pub fn run() -> ! {
    let mut event_loop = EventLoopBuilder::<MenuEvent>::with_user_event().build();
    // menu bar only, no Dock icon
    event_loop.set_activation_policy(ActivationPolicy::Accessory);
    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(move |event| {
        let _ = proxy.send_event(event);
    }));

    let settings = MenuItem::new("Cài đặt / Settings", true, None);
    let toggle = MenuItem::new("Bật, tắt / Turn on, off", true, None);
    let quit = MenuItem::new("Thoát / Quit", true, None);
    let mut tray = None;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            // macOS requires the icon to be created after the event loop starts
            Event::NewEvents(StartCause::Init) => {
                let menu = Menu::new();
                menu.append_items(&[&settings, &toggle, &quit]).expect("menu");
                tray = TrayIconBuilder::new()
                    .with_menu(Box::new(menu))
                    .with_tooltip("MapLyric")
                    .with_title("♪")
                    .with_icon(icon())
                    .build()
                    .ok();
            }
            Event::UserEvent(event) => {
                if event.id == settings.id() {
                    ui::open_browser();
                } else if event.id == toggle.id() {
                    let flag = data_dir().join("paused");
                    if fs::remove_file(&flag).is_err() {
                        let _ = fs::write(&flag, "");
                    }
                } else if event.id == quit.id() {
                    tray.take();
                    *control_flow = ControlFlow::Exit;
                }
            }
            _ => {}
        }
    })
}

/// A pink circle.
fn icon() -> Icon {
    let mut pixels = Vec::with_capacity(32 * 32 * 4);
    for y in 0..32i32 {
        for x in 0..32i32 {
            let inside = (x - 16).pow(2) + (y - 16).pow(2) <= 169;
            pixels.extend_from_slice(&[235, 90, 140, if inside { 255 } else { 0 }]);
        }
    }
    Icon::from_rgba(pixels, 32, 32).expect("icon")
}

//! The standalone window stays mounted when hidden from the desktop.

use nsh_core::desktop::{CloseReason, WindowAttributes};
use nsh_core::element::{
    ImageSrc,
    desktop::{
        MenuItem, Window, cancel_quit_request, current_window, on_quit_request, on_reopen, quit,
        set_tray, tray, window,
    },
};
use nsh_core::platform::Os;
use nsh_core::prelude::*;

#[derive(Clone, Copy)]
struct QuitCheck(Stored<Option<Box<dyn Fn() -> bool>>>);

pub(crate) fn main_window(content: impl Fn() -> View + 'static) -> Window {
    let mut attributes = WindowAttributes::default();
    attributes.close_on_press = Some(false);
    window()
        .id("main")
        .attributes(attributes)
        .content(move || {
            install_tray();
            content()
        })
}

fn install_tray() {
    if !matches!(os(), Os::Windows | Os::MacOs) {
        return;
    }
    let check = QuitCheck(stored(None));
    provide_context(check);
    let window = current_window();
    let restore_window = window.clone();
    let restore = move || restore_window.focus();
    let request_quit = {
        let restore = restore.clone();
        move || {
            if check
                .0
                .with(|check| check.as_ref().is_none_or(|can_quit| can_quit()))
            {
                quit();
            } else {
                cancel_quit_request();
                // Let the user see the retained draft and the save error.
                restore();
            }
        }
    };
    on_quit_request(request_quit.clone());
    on_reopen(restore.clone());
    let on_close = window.clone();
    let quit_from_close = request_quit.clone();
    window.on_close_press(move |reason| {
        if reason == CloseReason::System {
            quit_from_close();
        } else {
            on_close.hide();
        }
    });
    let restore_from_icon = restore.clone();
    set_tray(
        tray()
            .icon(ImageSrc::svg_markup(include_str!("../assets/tray.svg")))
            .tooltip("Kanon")
            .on_click(move |_| restore_from_icon())
            .menu([
                MenuItem::new("显示 Kanon").on_select(restore),
                MenuItem::separator(),
                MenuItem::new("退出 Kanon").on_select(request_quit),
            ]),
    );
}

/// Only the mounted editor can have a pending draft; it owns this callback.
pub(crate) fn check_before_quit(can_quit: impl Fn() -> bool + 'static) {
    if let Some(check) = use_context::<QuitCheck>() {
        check.0.replace(Some(Box::new(can_quit)));
        cleanup(move || {
            check.0.try_with(|callback| *callback = None);
        });
    }
}

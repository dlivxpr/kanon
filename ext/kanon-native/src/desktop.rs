//! The standalone window stays mounted when hidden from the desktop.

use std::rc::Rc;
use std::sync::Arc;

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

use crate::domain::{Clock, LocalDate, LocalDateTime, LocalTime, SystemClock};

pub(crate) fn workspace_clock() -> Arc<dyn Clock> {
    let clock = nsh_core::time::current();
    if clock.is_manual() {
        Arc::new(HostClock(clock))
    } else {
        Arc::new(SystemClock)
    }
}

/// A manual host's wall time represents floating local time, independent of the test machine's zone.
struct HostClock(nsh_core::time::Clock);

impl Clock for HostClock {
    fn now(&self) -> LocalDateTime {
        let seconds = self.0.unix_ms().div_euclid(1_000.0) as i64;
        let now = time::OffsetDateTime::from_unix_timestamp(seconds).expect("valid host wall time");
        LocalDateTime::new(
            LocalDate::new(now.year(), now.month() as u8, now.day()),
            LocalTime::new(now.hour(), now.minute()),
        )
    }
}

pub(crate) type QuitAnswer = Rc<dyn Fn(bool)>;
type QuitGuard = Box<dyn Fn(QuitAnswer)>;

#[derive(Clone, Copy)]
struct QuitCheck(Stored<Option<QuitGuard>>);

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
    let reopen_after_failure = restore.clone();
    let answer: QuitAnswer = Rc::new(move |saved| {
        if saved {
            quit();
        } else {
            cancel_quit_request();
            reopen_after_failure();
        }
    });
    let request_quit = move || {
        check.0.with(|guard| match guard {
            Some(guard) => guard(answer.clone()),
            None => answer(true),
        });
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
            .icon(ImageSrc::svg_markup(include_str!("../../../assets/tray.svg")))
            .tooltip("Kanon")
            .on_click(move |_| restore_from_icon())
            .menu([
                MenuItem::new("显示 Kanon").on_select(restore),
                MenuItem::separator(),
                MenuItem::new("退出 Kanon").on_select(request_quit),
            ]),
    );
}

/// Register the workbench's quit check for the lifetime of the window.
pub(crate) fn check_before_quit(guard: impl Fn(QuitAnswer) + 'static) {
    if let Some(check) = use_context::<QuitCheck>() {
        check.0.replace(Some(Box::new(guard)));
        cleanup(move || {
            check.0.try_with(|callback| *callback = None);
        });
    }
}

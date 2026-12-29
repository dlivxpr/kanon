//! Integration tests for ticket #42: engine-level `set_font_scale` (including
//! `"system"` and unscaled topbar chrome) and live reactive `accent_color()`
//! with WCAG AA derivation and `None` fallback.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use kanon_native::domain::{FixedClock, LocalDate, LocalDateTime, NewTask, Workspace};
use kanon_native::{AppProps, LegacyApp};
use nsh_core::Color;
use nsh_core::color::Hsla;
use nsh_core::element::AdaptiveColor;
use nsh_core::platform::{ColorScheme, Idiom, Os};
use nsh_engine::{EngineConfig, Environment, Points, Root, Size};
use nsh_testing::Headless;

struct Fixture {
    path: PathBuf,
    _dir: tempfile::TempDir,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("create isolated appearance test dir");
        Self {
            path: dir.path().join("workspace.sqlite3"),
            _dir: dir,
        }
    }

    fn seed(&self, now: &str, f: impl FnOnce(&mut Workspace)) {
        let mut ws = Workspace::open(&self.path, FixedClock::at(at(now))).expect("open workspace");
        f(&mut ws);
    }

    fn start(&self, now: &str, env: Environment) -> Headless {
        let path = self.path.to_string_lossy().into_owned();
        Headless::start(EngineConfig {
            viewport: Size::new(Points(1280.0), Points(800.0)),
            clock: nsh_engine::Clock::manual(wall_time(now)),
            environment: env,
            ..EngineConfig::new(
                Root::new::<LegacyApp>(move || AppProps {
                    workspace_path: Some(path.clone()).into(),
                    fixed_now: None.into(),
                })
                .tokens(
                    nsh_base::Theme::from_json(include_str!("../../../../theme.json"))
                        .expect("theme.json")
                        .into_tokens(),
                ),
            )
        })
        .expect("start headless workbench")
    }
}

fn at(value: &str) -> LocalDateTime {
    LocalDateTime::parse(value).unwrap()
}

fn date(value: &str) -> LocalDate {
    LocalDate::parse(value).unwrap()
}

fn wall_time(value: &str) -> SystemTime {
    let local = at(value);
    let d = time::Date::from_calendar_date(
        local.date.year,
        local.date.month.try_into().unwrap(),
        local.date.day,
    )
    .unwrap();
    let t = time::Time::from_hms(local.time.hour, local.time.minute, 0).unwrap();
    let dt = time::PrimitiveDateTime::new(d, t).assume_utc();
    let secs = dt.unix_timestamp();
    if secs >= 0 {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs as u64)
    } else {
        SystemTime::UNIX_EPOCH
    }
}

fn approx_eq(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.05
}

fn contrast(fg: Color, bg: u32) -> f32 {
    Hsla::from(fg).contrast_ratio(Hsla::from(Color(bg)))
}

#[test]
fn text_size_presets_and_system_scale_scale_workbench_and_documents_while_keeping_topbar_fixed()
-> Result<(), String> {
    let fx = Fixture::new();
    let now = "2026-11-20 09:00";
    fx.seed(now, |ws| {
        let book = ws.create_knowledge_base("测试手册").unwrap();
        let doc = ws.create_document(book.id, None, "架构笔记").unwrap();
        ws.save_document(doc.id, "架构笔记", "# 架构主题\n\n正文段落")
            .unwrap();
    });

    let env = Environment {
        os: Os::MacOs,
        idiom: Idiom::Desktop,
        color_scheme: ColorScheme::Light,
        font_scale: 1.25,
        reduce_motion: true,
        ..Environment::default()
    };

    let mut app = fx.start(now, env);
    app.wait_for("id:date-strip")?;

    // Unset preference must keep 1.0x (Default), ignoring Environment::font_scale = 1.25.
    let today_size = app.screen().span_style("text:早上好")?.font_size.0;
    assert!(
        approx_eq(today_size, 24.0),
        "expected unset text_size to render today greeting at 24.0, got {today_size}"
    );
    assert!(
        approx_eq(
            app.screen()
                .layout("id:window-topbar")?
                .expect("topbar layout")
                .bounds
                .size
                .height
                .0,
            56.0
        ),
        "window topbar starts at 56pt"
    );

    // Open the Document and verify default reading heading (26pt) and body (15pt).
    app.press("id:nav-知识库")?;
    app.wait_for("打开知识库 测试手册")?;
    app.press("打开知识库 测试手册")?;
    app.wait_for("id:catalog-tree")?;
    app.press("id:catalog-tree >> text:架构笔记")?;
    app.wait_for("text:架构主题")?;
    assert!(approx_eq(
        app.screen()
            .span_style("text:架构主题 >> nth=0")?
            .font_size
            .0,
        26.0
    ));
    assert!(approx_eq(
        app.screen().span_style("text:正文段落")?.font_size.0,
        15.0
    ));

    // Pin the Document tab so navigating to Settings opens a second tab.
    app.press("固定标签页 >> nth=0")?;

    // Open Settings -> Appearance and switch to Small (0.92).
    app.press("id:nav-设置")?;
    app.press("label:外观")?;
    app.wait_for("label:文字大小")?;
    app.press("label:文字大小")?;
    app.press("role:listbox >> text:较小")?;

    app.wait_until("text size scales to 0.92x", Duration::from_secs(2), |s| {
        s.span_style("text:文字大小")
            .is_ok_and(|st| approx_eq(st.font_size.0, 13.0 * 0.92))
    })?;
    assert!(approx_eq(
        app.screen()
            .layout("id:window-topbar")?
            .expect("topbar layout")
            .bounds
            .size
            .height
            .0,
        56.0
    ));

    // Verify Document reading & editing modes also scale at 0.92x.
    app.press("label:标签页 架构笔记")?;
    app.wait_for("text:架构主题")?;
    assert!(approx_eq(
        app.screen()
            .span_style("text:架构主题 >> nth=0")?
            .font_size
            .0,
        26.0 * 0.92
    ));
    assert!(approx_eq(
        app.screen().span_style("text:正文段落")?.font_size.0,
        15.0 * 0.92
    ));
    app.press("编辑")?;
    app.wait_for("完成")?;
    assert!(approx_eq(
        app.screen()
            .span_style("text:架构主题 >> nth=0")?
            .font_size
            .0,
        26.0 * 0.92
    ));

    // Switch to Large (1.08) and then Follow system (1.25 -> live 1.5).
    app.press("label:标签页 设置")?;
    app.press("label:外观")?;
    app.wait_for("label:文字大小")?;
    app.press("label:文字大小")?;
    app.press("role:listbox >> text:较大")?;
    app.wait_until("text size scales to 1.08x", Duration::from_secs(2), |s| {
        s.span_style("text:文字大小")
            .is_ok_and(|st| approx_eq(st.font_size.0, 13.0 * 1.08))
    })?;

    app.press("label:文字大小")?;
    app.press("role:listbox >> text:跟随系统")?;
    app.wait_until(
        "text size follows host environment font_scale 1.25x",
        Duration::from_secs(2),
        |s| {
            s.span_style("text:文字大小")
                .is_ok_and(|st| approx_eq(st.font_size.0, 13.0 * 1.25))
        },
    )?;

    // Live environment font_scale change updates mounted text immediately while topbar stays 56pt.
    app.set_environment("os font scale 1.5", |env| env.font_scale = 1.5)?;
    app.wait_until(
        "text size updates live to 1.5x",
        Duration::from_secs(2),
        |s| {
            s.span_style("text:文字大小")
                .is_ok_and(|st| approx_eq(st.font_size.0, 13.0 * 1.5))
        },
    )?;
    assert!(approx_eq(
        app.screen()
            .layout("id:window-topbar")?
            .expect("topbar layout")
            .bounds
            .size
            .height
            .0,
        56.0
    ));
    let select_h = app
        .screen()
        .layout("label:文字大小")?
        .expect("select trigger layout")
        .bounds
        .size
        .height
        .0;
    assert!(
        select_h >= 32.0,
        "content select trigger must keep at least 32pt min height, got {select_h}"
    );

    // Chrome button tooltip uses allow_font_scaling(false), staying at 12.0.
    app.hover("label:全局搜索")?;
    app.wait_for("text:全局搜索")?;
    assert!(
        approx_eq(app.screen().span_style("text:全局搜索")?.font_size.0, 12.0),
        "chrome tooltip text stays unscaled at 12.0"
    );

    // Verify Document scales live to 1.5x too.
    app.press("label:标签页 架构笔记")?;
    app.wait_for("text:架构主题")?;
    assert!(approx_eq(
        app.screen()
            .span_style("text:架构主题 >> nth=0")?
            .font_size
            .0,
        26.0 * 1.5
    ));
    assert!(approx_eq(
        app.screen().span_style("text:正文段落")?.font_size.0,
        15.0 * 1.5
    ));

    // Verify system dialogs (`dialog_card`) also scale at 1.5x.
    app.press("label:快速新建")?;
    app.wait_for("role:dialog[快速新建]")?;
    assert!(approx_eq(
        app.screen()
            .span_style("role:dialog[快速新建] >> text:快速新建")?
            .font_size
            .0,
        20.0 * 1.5
    ));
    app.press_key("escape")?;
    app.wait_for_gone("role:dialog[快速新建]", Duration::from_secs(2))?;

    drop(app);

    // Reopen workspace: `"system"` persisted and applies host font_scale on launch.
    let ws = Workspace::open(&fx.path, FixedClock::at(at(now))).expect("reopen workspace");
    assert_eq!(
        ws.preference("text_size").unwrap().as_deref(),
        Some("system")
    );
    drop(ws);

    let mut reopened = fx.start(now, Environment { font_scale: 1.5, ..env });
    reopened.wait_for("id:date-strip")?;
    reopened.wait_until(
        "reopened workspace restores system font_scale 1.5x",
        Duration::from_secs(2),
        |s| {
            s.span_style("text:早上好")
                .is_ok_and(|st| approx_eq(st.font_size.0, 24.0 * 1.5))
        },
    )?;

    Ok(())
}

#[test]
fn system_accent_follows_environment_reactively_and_falls_back_to_coral() -> Result<(), String> {
    let fx = Fixture::new();
    let now = "2026-11-20 09:00";
    fx.seed(now, |ws| {
        ws.create_task(&NewTask {
            title: "昨日截止事项".into(),
            due_date: Some(date("2026-11-19")),
            ..Default::default()
        })
        .unwrap();
    });

    let os_blue = AdaptiveColor::rgb(0x005fb8, 0x60cdff);
    let os_yellow = AdaptiveColor::rgb(0xffff00, 0xffff00);
    let os_sky = AdaptiveColor::rgb(0x0ea5e9, 0x38bdf8);

    let env = Environment {
        os: Os::MacOs,
        idiom: Idiom::Desktop,
        color_scheme: ColorScheme::Light,
        accent_color: Some(os_blue),
        reduce_motion: true,
        ..Environment::default()
    };

    let mut app = fx.start(now, env);
    app.wait_for("id:nav-设置")?;
    app.press("id:nav-设置")?;
    app.press("label:外观")?;
    app.wait_for("id:accent-system")?;
    app.press("id:inbox-badge")?;
    app.wait_for("id:context-pane >> text:逾期 >> nth=1")?;

    // Unset workspace defaults to Coral even when OS reports an accent color.
    let coral = 0xff4f4fff_u32;
    let coral_ink_dark = Color(0xff8c8cff);
    let coral_soft_dark = 0x332321ff_u32;
    assert_eq!(
        app.screen()
            .view_style("id:context-pane >> label:添加任务")?
            .and_then(|s| s.background_color),
        Some(coral),
        "unset accent preference preserves Coral default"
    );

    // Select "Follow system" main accent.
    app.press("id:accent-system")?;
    app.wait_until(
        "mounted controls switch to OS blue accent",
        Duration::from_secs(2),
        |s| {
            s.view_style("id:context-pane >> label:添加任务")
                .ok()
                .flatten()
                .and_then(|st| st.background_color)
                == Some(0x005fb8ff)
                && s.span_style("id:context-pane >> text:逾期 >> nth=1")
                    .is_ok_and(|st| st.color == Color(0x005fb8ff))
        },
    )?;

    // Focused input border follows reactive accent token live.
    app.type_text("id:context-pane >> label:速记待办，回车保存", "a")?;
    app.wait_until(
        "focused input border follows OS blue accent",
        Duration::from_secs(2),
        |s| {
            s.view_style("id:context-pane >> label:速记待办，回车保存")
                .ok()
                .flatten()
                .map(|st| st.border_colors[0])
                == Some(0x005fb8ff)
        },
    )?;

    // Open Task Detail so `待办` status chip stays mounted (showing `accent-soft` bg).
    app.press("id:context-pane >> label:打开任务 昨日截止事项")?;
    app.wait_for("id:context-pane >> label:待办")?;

    // Live OS accent update to bright yellow edge case in light mode.
    app.set_environment("os accent bright yellow", |env| {
        env.accent_color = Some(os_yellow);
    })?;
    app.wait_until(
        "mounted controls update live to bright yellow accent with AA ink",
        Duration::from_secs(2),
        |s| {
            let chip_bg = s
                .view_style("id:context-pane >> label:待办")
                .ok()
                .flatten()
                .and_then(|st| st.background_color);
            let chip_border = s
                .view_style("id:context-pane >> label:待办")
                .ok()
                .flatten()
                .map(|st| st.border_colors[0]);
            let ink = s.span_style("label:外观 >> text:外观").ok().map(|st| st.color);
            chip_border == Some(0xffff00ff)
                && matches!((ink, chip_bg), (Some(fg), Some(bg)) if contrast(fg, bg) >= 4.5)
        },
    )?;

    // Live color scheme switch to Dark keeps AA contrast for bright yellow.
    app.set_environment("switch to dark mode", |env| {
        env.color_scheme = ColorScheme::Dark;
    })?;
    app.wait_until(
        "dark mode updates derived accent_soft and WCAG AA accent_ink",
        Duration::from_secs(2),
        |s| {
            let chip_bg = s
                .view_style("id:context-pane >> label:待办")
                .ok()
                .flatten()
                .and_then(|st| st.background_color);
            let ink = s.span_style("label:外观 >> text:外观").ok().map(|st| st.color);
            // Dark mode soft wash blends over #1c1e1a (not light #fdfdfb).
            matches!(
                (ink, chip_bg),
                (Some(fg), Some(bg)) if bg != 0xfdfddbff && contrast(fg, bg) >= 4.5
            )
        },
    )?;

    // Live fallback when OS reports `None`.
    app.set_environment("os accent none", |env| {
        env.accent_color = None;
    })?;
    app.wait_until(
        "accent_color() == None falls back cleanly to Coral",
        Duration::from_secs(2),
        |s| {
            let chip = s
                .view_style("id:context-pane >> label:待办")
                .ok()
                .flatten();
            chip.as_ref().and_then(|st| st.background_color) == Some(coral_soft_dark)
                && chip.as_ref().map(|st| st.border_colors[0]) == Some(coral)
                && s.span_style("label:外观 >> text:外观")
                    .is_ok_and(|st| st.color == coral_ink_dark)
        },
    )?;

    // Switching OS accent back to `Some(os_sky)` while `"system"` is persisted reactivates live.
    app.set_environment("os accent sky", |env| {
        env.accent_color = Some(os_sky);
    })?;
    app.wait_until(
        "system accent resumes when OS reports a color again",
        Duration::from_secs(2),
        |s| {
            s.view_style("id:context-pane >> label:待办")
                .ok()
                .flatten()
                .map(|st| st.border_colors[0])
                == Some(0x38bdf8ff)
        },
    )?;

    drop(app);

    // Reopen workspace and confirm `"system"` persisted and applies on launch.
    let ws = Workspace::open(&fx.path, FixedClock::at(at(now))).expect("reopen workspace");
    assert_eq!(
        ws.preference("accent").unwrap().as_deref(),
        Some("system")
    );
    drop(ws);

    let mut reopened = fx.start(
        now,
        Environment {
            accent_color: Some(os_sky),
            ..env
        },
    );
    reopened.wait_for("id:inbox-badge")?;
    reopened.press("id:inbox-badge")?;
    reopened.wait_for("id:context-pane >> label:添加任务")?;
    reopened.wait_until(
        "reopened workspace applies system accent",
        Duration::from_secs(2),
        |s| {
            s.view_style("id:context-pane >> label:添加任务")
                .ok()
                .flatten()
                .and_then(|st| st.background_color)
                == Some(0x0ea5e9ff)
        },
    )?;

    Ok(())
}

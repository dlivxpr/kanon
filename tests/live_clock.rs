//! Live planning views on a mounted workbench with independent wall time and timers.

use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use nsh_app_kanon::domain::{FixedClock, LocalDateTime, NewTask, Workspace};
use nsh_app_kanon::{App, AppProps};
use nsh_core::platform::Lifecycle;
use nsh_engine::{EngineConfig, Environment, Points, Root, Size};
use nsh_testing::Headless;
use rusqlite::{Connection, OpenFlags};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        Self(std::env::temp_dir().join(format!(
            "kanon-live-clock-{}-{nonce}.sqlite3",
            std::process::id()
        )))
    }

    fn start(&self, now: &str) -> Headless {
        let path = self.0.to_string_lossy().into_owned();
        Headless::start(EngineConfig {
            viewport: Size::new(Points(1280.0), Points(800.0)),
            clock: nsh_engine::Clock::manual(wall_time(now)),
            environment: Environment {
                reduce_motion: true,
                ..Environment::default()
            },
            ..EngineConfig::new(Root::new::<App>(move || AppProps {
                workspace_path: Some(path.clone()).into(),
                fixed_now: None.into(),
            }))
        })
        .expect("start the workbench")
    }

    fn observer(&self) -> Connection {
        Connection::open_with_flags(&self.0, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap()
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn at(value: &str) -> LocalDateTime {
    LocalDateTime::parse(value).unwrap()
}

fn wall_time(value: &str) -> SystemTime {
    let local = at(value);
    let date = time::Date::from_calendar_date(
        local.date.year,
        local.date.month.try_into().unwrap(),
        local.date.day,
    )
    .unwrap();
    let seconds = date
        .with_hms(local.time.hour, local.time.minute, 0)
        .unwrap()
        .assume_utc()
        .unix_timestamp();
    SystemTime::UNIX_EPOCH + Duration::from_secs(seconds.try_into().unwrap())
}

fn data_version(connection: &Connection) -> i64 {
    connection
        .pragma_query_value(None, "data_version", |row| row.get(0))
        .unwrap()
}

#[test]
fn due_minutes_refresh_mounted_rows_overview_and_start_counts() -> Result<(), String> {
    let fixture = Fixture::new();
    let clock = FixedClock::at(at("2026-11-20 10:00"));
    let mut workspace = Workspace::open(&fixture.0, clock).unwrap();
    for (title, due) in [
        ("第一项定时任务", "2026-11-20 10:00"),
        ("第二项定时任务", "2026-11-20 10:01"),
    ] {
        let due = at(due);
        workspace
            .create_task(&NewTask {
                title: title.into(),
                scheduled_date: Some(due.date),
                due_date: Some(due.date),
                due_time: Some(due.time),
                ..NewTask::default()
            })
            .unwrap();
    }
    workspace
        .create_task(&NewTask {
            title: "待分拣任务".into(),
            ..NewTask::default()
        })
        .unwrap();
    drop(workspace);

    let mut app = fixture.start("2026-11-20 10:00");
    app.wait_for("id:date-strip")?;
    app.press("id:inbox-badge")?;
    app.wait_for("任务速览")?;
    app.wait_for("label:收件箱 1 项任务")?;
    assert_eq!(app.screen().count("text:第一项定时任务")?, 2);
    assert_eq!(app.screen().count("text:逾期")?, 0);
    let observer = fixture.observer();
    let before = data_version(&observer);

    app.run_for(Duration::from_secs(60))?;
    assert_eq!(
        app.screen().count("text:逾期")?,
        3,
        "Today row, Overview group and Overview row"
    );
    assert_eq!(app.screen().count("id:context-pane >> text:逾期")?, 2);
    assert_eq!(app.screen().count("id:context-pane >> text:今天")?, 1);
    assert_eq!(app.screen().count("label:收件箱 1 项任务")?, 1);

    app.press("label:新建标签页")?;
    app.wait_for("2 项待办 · 0 个项目 · 1 项逾期")?;
    app.run_for(Duration::from_secs(60))?;
    assert!(app.shows("2 项待办 · 0 个项目 · 2 项逾期"));
    assert_eq!(app.screen().count("id:context-pane >> text:今天")?, 0);
    assert_eq!(app.screen().count("label:收件箱 1 项任务")?, 1);
    assert_eq!(
        data_version(&observer),
        before,
        "clock refresh must not commit workspace writes"
    );
    Ok(())
}

#[test]
fn midnight_moves_today_and_carryover_without_changing_tab_dates() -> Result<(), String> {
    let fixture = Fixture::new();
    let clock = FixedClock::at(at("2026-11-20 23:59"));
    let mut workspace = Workspace::open(&fixture.0, clock).unwrap();
    for (title, when) in [
        ("旧计划", "2026-11-19 00:00"),
        ("午夜截止任务", "2026-11-20 00:00"),
        ("周六计划", "2026-11-21 00:00"),
    ] {
        let day = at(when).date;
        workspace
            .create_task(&NewTask {
                title: title.into(),
                scheduled_date: Some(day),
                due_date: (title == "午夜截止任务").then_some(day),
                ..NewTask::default()
            })
            .unwrap();
    }
    drop(workspace);

    let mut app = fixture.start("2026-11-20 23:59");
    app.wait_for("id:date-strip")?;
    app.press("id:inbox-badge")?;
    app.wait_for("任务速览")?;
    app.press("label:选择 2026-11-19")?;
    app.wait_for("11月19日")?;
    app.press("id:nav-待办")?;
    app.press("label:新建标签页")?;
    app.press("id:nav-今天")?;
    app.press("label:选择 2026-11-21")?;
    app.wait_for("11月21日")?;
    assert_eq!(app.screen().count("id:carryover-strip")?, 0);
    assert_eq!(app.screen().count("text:逾期")?, 0);

    let observer = fixture.observer();
    let before = data_version(&observer);
    app.run_for(Duration::from_secs(60))?;
    let today = "id:date-strip >> label:选择 2026-11-21 >> text:今天";
    assert_eq!(app.screen().count(today)?, 1);
    assert_eq!(
        app.screen()
            .count("id:date-strip >> label:选择 2026-11-20 >> text:今天")?,
        0
    );
    assert!(app.shows("周六计划"));
    assert!(app.shows("昨日结转 · 2 项"));
    assert_eq!(app.screen().count("id:context-pane >> text:逾期")?, 2);

    app.set_environment("same minute wake", |env| env.wake_count += 1)?;
    assert_eq!(app.screen().count(today)?, 1);
    assert_eq!(app.screen().count("text:昨日结转 · 2 项")?, 1);
    app.press("label:标签页 待办")?;
    app.press("label:后退")?;
    app.wait_for("11月19日")?;
    assert_eq!(app.screen().count("id:carryover-strip")?, 0);
    assert_eq!(app.screen().count(today)?, 1);
    app.press("id:tab-chip-2 >> label:标签页 今天")?;
    app.wait_for("昨日结转 · 2 项")?;
    assert_eq!(data_version(&observer), before);
    Ok(())
}

#[test]
fn wake_updates_upcoming_and_foreground_resume_updates_calendar_markers() -> Result<(), String> {
    let fixture = Fixture::new();
    let clock = FixedClock::at(at("2026-11-20 23:59"));
    let mut workspace = Workspace::open(&fixture.0, clock).unwrap();
    for (title, when) in [
        ("即将成为今天的任务", "2026-11-21 00:00"),
        ("之后的任务", "2026-11-22 00:00"),
    ] {
        workspace
            .create_task(&NewTask {
                title: title.into(),
                scheduled_date: Some(at(when).date),
                ..NewTask::default()
            })
            .unwrap();
    }
    drop(workspace);

    let mut app = fixture.start("2026-11-20 23:59");
    app.wait_for("id:date-strip")?;
    app.press("id:inbox-badge")?;
    app.wait_for("任务速览")?;
    app.press("id:nav-即将到来")?;
    let moving = "id:upcoming-list >> text:即将成为今天的任务";
    app.wait_for(moving)?;
    let observer = fixture.observer();
    let before = data_version(&observer);
    app.set_system_time(wall_time("2026-11-21 00:00"))?;
    // Rust Headless exposes the environment updates used by the JS driver.
    app.set_environment("system wake", |env| env.wake_count += 1)?;
    assert_eq!(app.screen().count(moving)?, 0);
    assert_eq!(app.screen().count("id:upcoming-list >> text:之后的任务")?, 1);
    assert_eq!(
        app.screen()
            .count("id:context-pane >> text:即将成为今天的任务")?,
        1
    );
    assert_eq!(data_version(&observer), before);

    app.press("id:nav-日历")?;
    app.press("label:迷你日历")?;
    app.press("label:2026-11-24 添加任务")?;
    let selected = "id:calendar-add-2026-11-24";
    app.wait_for(selected)?;
    let markers = [
        ("label:2026-11-21 添加任务", "label:2026-11-22 添加任务"),
        ("id:mini-day-2026-11-21", "id:mini-day-2026-11-22"),
    ];
    let background = |app: &Headless, selector| {
        app.screen()
            .view_style(selector)?
            .map(|style| style.background_color)
            .ok_or_else(|| format!("missing calendar marker {selector}"))
    };
    let before = data_version(&observer);
    let colors = [background(&app, markers[0].0)?, background(&app, markers[1].0)?];
    for (_, next) in markers {
        assert_eq!(background(&app, next)?, None);
    }
    assert!(colors.iter().all(Option::is_some));

    app.set_environment("background", |env| env.lifecycle = Lifecycle::Background)?;
    app.set_system_time(wall_time("2026-11-22 00:00"))?;
    app.set_environment("foreground", |env| env.lifecycle = Lifecycle::Active)?;
    for ((previous, next), color) in markers.into_iter().zip(colors) {
        assert_eq!(background(&app, previous)?, None);
        assert_eq!(background(&app, next)?, color);
    }
    assert_eq!(app.screen().count(selected)?, 1);
    assert_eq!(data_version(&observer), before);
    Ok(())
}

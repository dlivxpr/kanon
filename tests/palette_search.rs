use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use nsh_app_kanon::AppProps;
use nsh_app_kanon::domain::{
    FixedClock, LocalDate, LocalDateTime, LocalTime, NewTask, TaskPatch, TaskStatus, Workspace,
};
use nsh_engine::{EngineConfig, Points, Root, Size};
use nsh_testing::Headless;

const NOW: &str = "2026-11-20 09:00";
const SEARCH: &str = "label:搜索工作区";
const RESULTS: &str = "label:搜索结果";

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        Self(std::env::temp_dir().join(format!(
            "kanon-palette-{}-{nonce}.sqlite3",
            std::process::id()
        )))
    }

    fn workspace(&self) -> (Workspace, Arc<FixedClock>) {
        let clock = FixedClock::at(LocalDateTime::parse(NOW).unwrap());
        (Workspace::open(&self.0, clock.clone()).unwrap(), clock)
    }

    fn start(&self) -> Headless {
        let path = self.0.to_string_lossy().into_owned();
        let mut app = Headless::start(EngineConfig {
            viewport: Size::new(Points(1280.0), Points(800.0)),
            ..EngineConfig::new(Root::new::<nsh_app_kanon::App>(move || AppProps {
                workspace_path: Some(path.clone()).into(),
                fixed_now: Some(NOW.to_owned()).into(),
            }))
        })
        .unwrap();
        app.wait_for("label:全局搜索").unwrap();
        app
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn assert_ordered_matches(app: &mut Headless, names: &[&str]) -> Result<(), String> {
    let mut found = Vec::new();
    for step in [0.0, 170.0, 170.0] {
        if step > 0.0 {
            app.scroll(RESULTS, Points(step))?;
        }
        for text in app.screen().texts() {
            if text.starts_with(['甲', '乙']) {
                assert_eq!(app.screen().count(&format!("{RESULTS} >> text:{text}"))?, 1);
                if !found.iter().any(|name| name == text) {
                    found.push(text.to_owned());
                }
            }
        }
    }
    assert_eq!(found, names);
    Ok(())
}

fn assert_results(app: &Headless, names: &[&str]) -> Result<(), String> {
    for name in names {
        assert_eq!(
            app.screen().count(&format!("{RESULTS} >> text:{name}"))?,
            1,
            "{name}"
        );
    }
    let texts = app.screen().texts();
    let visible: Vec<_> = texts
        .into_iter()
        .filter(|text| names.contains(text))
        .collect();
    assert_eq!(visible, names);
    Ok(())
}

#[test]
fn palette_search_returns_the_first_eight_distinct_tasks_and_notes_in_order() -> Result<(), String>
{
    let fixture = Fixture::new();
    let (mut ws, clock) = fixture.workspace();
    let today = LocalDate::parse("2026-11-20").unwrap();
    let tomorrow = today.add_days(1);
    let yesterday = today.add_days(-1);
    let tag_a = ws.ensure_tag("杭州现场").unwrap();
    let tag_b = ws.ensure_tag("杭州材料").unwrap();
    for (name, status, scheduled, due, due_time) in [
        ("甲 待办", TaskStatus::Todo, None, None, None),
        (
            "甲 完成",
            TaskStatus::Done,
            Some(today),
            Some(yesterday),
            None,
        ),
        ("甲 未来", TaskStatus::Todo, Some(tomorrow), None, None),
        (
            "甲 取消",
            TaskStatus::Cancelled,
            Some(today),
            Some(yesterday),
            None,
        ),
        (
            "甲 逾期一",
            TaskStatus::Doing,
            Some(today),
            Some(today),
            Some(LocalTime::new(8, 59)),
        ),
        (
            "甲 无排期",
            TaskStatus::Todo,
            None,
            Some(today),
            Some(LocalTime::new(9, 0)),
        ),
        ("甲 今天", TaskStatus::Todo, Some(today), None, None),
        (
            "甲 逾期二",
            TaskStatus::Todo,
            Some(tomorrow),
            Some(yesterday),
            None,
        ),
        ("甲 待办二", TaskStatus::Doing, None, None, None),
    ] {
        let task = ws
            .create_task(&NewTask {
                title: name.into(),
                status: Some(status),
                scheduled_date: scheduled,
                due_date: due,
                due_time,
                ..Default::default()
            })
            .unwrap();
        ws.attach_tag(task.task.id, tag_a.id).unwrap();
        ws.attach_tag(task.task.id, tag_b.id).unwrap();
    }
    let task = ws
        .create_task(&NewTask {
            title: "甲 回收任务".into(),
            ..Default::default()
        })
        .unwrap();
    ws.attach_tag(task.task.id, tag_a.id).unwrap();
    ws.move_task_to_trash(task.task.id).unwrap();
    for i in 0..10 {
        let note = ws
            .publish_quick_note(
                &format!("乙 小记{i}"),
                &["杭州现场".into(), "杭州材料".into()],
            )
            .unwrap();
        if i < 2 {
            ws.set_quick_note_pinned(note.id, true).unwrap();
        }
    }
    let book = ws.create_knowledge_base("来源").unwrap();
    let archived = ws
        .publish_quick_note("转成文档的归档小记", &["杭州现场".into()])
        .unwrap();
    ws.set_quick_note_pinned(archived.id, true).unwrap();
    ws.convert_quick_note_to_document(archived.id, book.id)
        .unwrap();
    let trashed = ws
        .publish_quick_note("乙 回收小记", &["杭州现场".into()])
        .unwrap();
    ws.set_quick_note_pinned(trashed.id, true).unwrap();
    ws.trash_quick_note(trashed.id).unwrap();
    clock.advance_to(LocalDateTime::new(yesterday, LocalTime::new(9, 0)));
    ws.publish_quick_note("乙 较早小记", &["杭州现场".into()])
        .unwrap();
    drop(ws);

    let mut app = fixture.start();
    app.press("id:nav-设置")?;
    app.press("label:全局搜索")?;
    app.type_text(SEARCH, "杭州")?;
    assert_ordered_matches(
        &mut app,
        &[
            "甲 逾期一",
            "甲 逾期二",
            "甲 今天",
            "甲 未来",
            "甲 待办",
            "甲 待办二",
            "甲 无排期",
            "甲 完成",
            "乙 小记1",
            "乙 小记0",
            "乙 小记9",
            "乙 小记8",
            "乙 小记7",
            "乙 小记6",
            "乙 小记5",
            "乙 小记4",
        ],
    )?;
    app.clear(SEARCH)?;
    app.type_text(SEARCH, "甲 取消")?;
    assert_results(&app, &["甲 取消"])?;
    app.clear(SEARCH)?;
    app.type_text(SEARCH, "杭州")?;
    app.press(&format!("{RESULTS} >> text:甲 逾期二"))?;
    app.wait_for_gone(SEARCH, Duration::from_secs(2))?;
    assert_eq!(
        app.screen().input_text("label:任务标题")?,
        Some("甲 逾期二")
    );
    app.press("label:关闭任务详情")?;
    app.press("label:全局搜索")?;
    app.type_text(SEARCH, "杭州")?;
    app.scroll(RESULTS, Points(170.0))?;
    app.press(&format!("{RESULTS} >> text:乙 小记1"))?;
    app.wait_for("label:返回全部小记")?;
    app.wait_for("text:乙 小记1")?;
    assert!(!app.screen().matches("text:乙 小记0")?);
    Ok(())
}

#[test]
fn palette_search_preserves_literal_unicode_matching_and_command_modes() -> Result<(), String> {
    let fixture = Fixture::new();
    let (mut ws, _) = fixture.workspace();
    for (name, memo) in [
        ("丙 标题ÄPFEL", ""),
        ("丙 备注", "正文 ÄPFEL"),
        ("丙 50%", ""),
        ("丙 a_b", ""),
        ("丙 50X acb", ""),
        ("丙 新建标签页", ""),
    ] {
        let task = ws
            .create_task(&NewTask {
                title: name.into(),
                ..Default::default()
            })
            .unwrap();
        if !memo.is_empty() {
            ws.update_task(
                task.task.id,
                &TaskPatch {
                    memo: Some(memo.into()),
                    ..Default::default()
                },
            )
            .unwrap();
        }
    }
    let matching_tags = ["ÄPFEL 分类".into()];
    for body in [
        "丁 正文\nÄPFEL",
        "丁 标签",
        "丁 50%",
        "丁 a_b",
        "丁 50X acb",
        "丁 新建标签页",
    ] {
        ws.publish_quick_note(
            body,
            if body == "丁 标签" {
                &matching_tags
            } else {
                &[]
            },
        )
        .unwrap();
    }
    drop(ws);

    let mut app = fixture.start();
    let tabs_before = app.screen().count("label:标签页 开始")?;
    app.press("id:nav-设置")?;
    app.press("label:全局搜索")?;
    assert_eq!(
        app.screen()
            .count(&format!("{RESULTS} >> text:/^[丙丁] /"))?,
        0
    );
    app.wait_for(&format!("{RESULTS} >> text:新建标签页"))?;
    for (query, expected) in [
        (
            "äpfel",
            &["丙 标题ÄPFEL", "丙 备注", "丁 标签", "丁 正文"][..],
        ),
        ("%", &["丙 50%", "丁 50%"]),
        ("_", &["丙 a_b", "丁 a_b"]),
        (
            "新建标签页",
            &["丙 新建标签页", "丁 新建标签页", "新建标签页"],
        ),
    ] {
        app.type_text(SEARCH, query)?;
        assert_results(&app, expected)?;
        assert_eq!(
            app.screen()
                .count(&format!("{RESULTS} >> text:/^[丙丁] /"))?,
            expected
                .iter()
                .filter(|name| name.starts_with(['丙', '丁']))
                .count()
        );
        app.clear(SEARCH)?;
    }
    app.type_text(SEARCH, ">> 新建标签页")?;
    assert_results(&app, &["新建标签页"])?;
    assert_eq!(
        app.screen()
            .count(&format!("{RESULTS} >> text:/^[丙丁] /"))?,
        0
    );
    app.press(&format!("{RESULTS} >> text:新建标签页"))?;
    app.wait_for_gone(SEARCH, Duration::from_secs(2))?;
    assert_eq!(app.screen().count("label:标签页 开始")?, tabs_before + 1);
    Ok(())
}

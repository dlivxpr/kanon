//! The startup-typography and modal-dialog seam: the real Rust root driven
//! headlessly. Covers issue #34 — the startup `zh-CN` locale pin reaches the
//! platform text engines (CJK glyph shaping, NSH 0.9.0 #4135), and every
//! modal flow dismisses cleanly on Escape under NSH 0.10.0's native dialog
//! semantics (`autoFocus`, and #5445 where Escape inside a dialog's focused
//! field closes the dialog on macOS without a custom `When::Always` handler).
//!
//! Focus note: the headless driver, like Android, does not move the focus
//! into a presented modal — the focus stays on the view under the dialog
//! (see NSH's own `dialog-escape` test). The tests below therefore give the
//! field the focus by typing into it (as every existing UI test does),
//! which is exactly the state the Escape audit cares about: with the focus
//! inside a dialog's field on desktop (`Os::MacOs`), one Escape must close
//! the dialog natively, not just blur the field.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use kanon_native::AppProps;
use nsh_core::platform::{Idiom, Os};
use nsh_core::{ApproxTextEngine, AttributedText, Size, TextEngine, TextLayout};
use nsh_engine::{EngineConfig, Environment, Points, Root};
use nsh_testing::Headless;

const NOW: &str = "2026-11-20 09:00";

fn temp_db(name: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "kanon-dialogs-{name}-{}-{}.sqlite3",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ));
    let _ = std::fs::remove_file(&path);
    path
}

fn start(path: &std::path::Path, now: &str) -> Headless {
    let path = path.to_string_lossy().into_owned();
    let now = now.to_owned();
    Headless::start(EngineConfig {
        viewport: Size::new(Points(1280.0), Points(800.0)),
        environment: Environment {
            os: Os::MacOs,
            idiom: Idiom::Desktop,
            ..Default::default()
        },
        ..EngineConfig::new(Root::new::<kanon_native::LegacyApp>(move || AppProps {
            workspace_path: Some(path.clone()).into(),
            fixed_now: Some(now.clone()).into(),
        }))
    })
    .expect("start the app")
}

/// Seeds a workspace file through the domain facade, so a UI test starts
/// from a deterministic world. Returns the closure's value.
fn seed<T>(
    path: &std::path::Path,
    now: &str,
    setup: impl FnOnce(&mut kanon_native::domain::Workspace) -> T,
) -> T {
    use kanon_native::domain::{FixedClock, LocalDateTime, Workspace};
    let clock = FixedClock::at(LocalDateTime::parse(now).expect("valid fixed datetime"));
    let mut ws = Workspace::open(path, clock).expect("seed workspace");
    let value = setup(&mut ws);
    drop(ws);
    value
}

/// Reopens the persisted SQLite workspace after the app closes.
fn reopen(path: &std::path::Path, now: &str) -> kanon_native::domain::Workspace {
    use kanon_native::domain::{FixedClock, LocalDateTime, Workspace};
    let clock = FixedClock::at(LocalDateTime::parse(now).expect("valid fixed datetime"));
    Workspace::open(path, clock).expect("reopen workspace")
}

/// Records the locale of every text it prepares, so a test sees which
/// locale the platform text engine shaped with.
#[derive(Clone, Default)]
struct Recording {
    locales: Arc<Mutex<Vec<Option<String>>>>,
}

impl TextEngine for Recording {
    type Prepared = <ApproxTextEngine as TextEngine>::Prepared;

    fn prepare(&self, text: &AttributedText) -> Self::Prepared {
        self.locales
            .lock()
            .expect("locales")
            .push(text.locale.map(|locale| locale.as_str().to_owned()));
        ApproxTextEngine.prepare(text)
    }

    fn measure(&self, prepared: &Self::Prepared, max_width: Option<Points>) -> Size<Points> {
        ApproxTextEngine.measure(prepared, max_width)
    }

    fn layout(&self, prepared: &Self::Prepared, size: Size<Points>) -> TextLayout {
        ApproxTextEngine.layout(prepared, size)
    }
}

#[test]
fn startup_pins_zh_cn_for_cjk_text_shaping() {
    let path = temp_db("locale-pin");
    let recording = Recording::default();
    let locales = recording.locales.clone();
    let db = path.to_string_lossy().into_owned();
    let mut app = Headless::start_with_text_engine(
        EngineConfig {
            viewport: Size::new(Points(1280.0), Points(800.0)),
            ..EngineConfig::new(Root::new::<kanon_native::LegacyApp>(move || AppProps {
                workspace_path: Some(db.clone()).into(),
                fixed_now: Some(NOW.to_owned()).into(),
            }))
        },
        move || recording,
    )
    .expect("start the app");
    app.wait_for("今天").expect("the workbench opens");

    let locales = locales.lock().expect("locales");
    assert!(
        locales
            .iter()
            .any(|locale| locale.as_deref() == Some("zh-CN")),
        "the startup locale pin reaches the text engine, recorded: {locales:?}"
    );
    assert_eq!(
        locales.last().and_then(|locale| locale.as_deref()),
        Some("zh-CN"),
        "every settled layout shapes with the pinned locale, recorded: {locales:?}"
    );
    drop(app);
    let _ = std::fs::remove_file(path);
}

#[test]
fn quick_create_escape_closes_even_while_the_name_field_has_focus() -> Result<(), String> {
    let path = temp_db("quick-create-dialog");
    let mut app = start(&path, NOW);
    app.wait_for("今天")?;

    app.press("label:快速新建")?;
    app.press("label:新建任务")?;
    app.wait_for("label:名称")?;

    // Type into the name field, then dismiss with Escape: one press must
    // close the dialog natively under NSH 0.10.0 (#5445).
    app.type_text("label:名称", "验收任务")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:名称", Duration::from_secs(2))?;

    // Escape cancels: nothing was created.
    app.press("id:nav-待办")?;
    app.wait_for("暂无任务")?;
    drop(app);

    let ws = reopen(&path, NOW);
    assert!(
        ws.search_tasks("验收任务", 10).unwrap().is_empty(),
        "Escape in Quick Create persisted no Task"
    );
    assert!(ws.inbox_tasks().unwrap().is_empty());
    assert!(ws.tasks_for_date(ws.now().date).unwrap().is_empty());
    drop(ws);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn command_palette_escape_clears_the_query_then_closes() -> Result<(), String> {
    let path = temp_db("palette-dialog");
    let mut app = start(&path, NOW);
    app.wait_for("今天")?;

    app.press_key("mod+k")?;
    app.wait_for("label:搜索工作区")?;

    // `nsh_base::command` binds Escape: the first press clears the query,
    // the second cancels and closes the dialog.
    app.type_text("label:搜索工作区", "x")?;
    app.press_key("escape")?;
    assert_eq!(
        app.screen().input_field_text("label:搜索工作区")?,
        Some(""),
        "the first Escape clears the query"
    );
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;

    // With an empty query, the very first Escape closes the palette immediately.
    app.press_key("mod+k")?;
    app.wait_for("label:搜索工作区")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:搜索工作区", Duration::from_secs(2))?;
    drop(app);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn tag_rename_escape_closes_even_while_the_field_has_focus() -> Result<(), String> {
    let path = temp_db("rename-dialog");
    seed(&path, NOW, |ws| {
        ws.publish_quick_note("素材", &["设计".into()]).unwrap();
    });
    let mut app = start(&path, NOW);
    app.wait_for("id:nav-标签")?;
    app.press("id:nav-标签")?;
    app.press("label:查看标签 设计")?;
    app.press("label:重命名标签")?;
    app.wait_for("label:新名称")?;

    // With the focus in the field, one Escape closes the dialog natively
    // under NSH 0.10.0 (#5445).
    app.type_text("label:新名称", "计划")?;
    app.press_key("escape")?;
    app.wait_for_gone("label:新名称", Duration::from_secs(2))?;

    // Escape cancels: the tag is unchanged.
    app.wait_for("label:查看标签 设计")?;
    drop(app);

    let ws = reopen(&path, NOW);
    let usages = ws.tag_usages().unwrap();
    let design = usages
        .iter()
        .find(|usage| usage.tag.name == "设计")
        .expect("the original tag persists");
    assert_eq!(design.notes, 1);
    assert!(
        usages.iter().all(|usage| usage.tag.name != "计划"),
        "Escape in tag rename persisted no renamed tag"
    );
    let tagged = ws.quick_notes_for_tag(design.tag.id).unwrap();
    assert_eq!(tagged.len(), 1);
    assert_eq!(tagged[0].content, "素材");
    drop(ws);
    let _ = std::fs::remove_file(path);
    Ok(())
}

#[test]
fn quick_note_convert_dialog_opens_and_escape_cancels() -> Result<(), String> {
    let path = temp_db("convert-dialog");
    seed(&path, NOW, |ws| {
        ws.create_knowledge_base("会议资料").expect("book");
        ws.publish_quick_note("待转换", &[]).unwrap();
    });
    let mut app = start(&path, NOW);
    app.wait_for("id:nav-小记")?;
    app.press("id:nav-小记")?;
    app.wait_for("id:quick-notes-heading")?;
    app.wait_for("待转换")?;

    // The picker (no text field) presents its choices; Escape cancels it
    // without converting.
    app.press("label:/小记操作/")?;
    app.press("role:menuitem[转为知识库文档]")?;
    app.wait_for("role:dialog[转为知识库文档]")?;
    app.press_key("escape")?;
    app.wait_for_gone("role:dialog[转为知识库文档]", Duration::from_secs(2))?;

    // The note is still active (the explicit-choice conversion flow is
    // covered by collections_controls.rs).
    app.wait_for("待转换")?;
    drop(app);

    let ws = reopen(&path, NOW);
    let active = ws.quick_notes().unwrap();
    assert_eq!(active.len(), 1);
    assert_eq!(active[0].content, "待转换");
    assert!(!active[0].archived, "Escape in convert dialog did not archive the note");
    assert!(ws.archived_quick_notes().unwrap().is_empty());
    let book = ws.knowledge_bases().unwrap().into_iter().next().expect("book persists");
    assert!(
        ws.catalog_outline(book.id).unwrap().is_empty(),
        "Escape in convert dialog created no Document"
    );
    drop(ws);
    let _ = std::fs::remove_file(path);
    Ok(())
}

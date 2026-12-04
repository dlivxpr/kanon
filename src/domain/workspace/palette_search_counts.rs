use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use rusqlite::trace::{TraceEvent, TraceEventCodes};

use super::Workspace;
use crate::domain::{FixedClock, LocalDateTime, NewTask};

#[test]
fn palette_search_statement_counts_stay_fixed_for_each_kind() {
    let (tasks_10, notes_10) = statement_counts(10);
    let (tasks_100, notes_100) = statement_counts(100);
    println!("Task search statements: 10 candidates = {tasks_10}, 100 = {tasks_100}");
    println!("Quick Note search statements: 10 candidates = {notes_10}, 100 = {notes_100}");
    assert_eq!((tasks_10, tasks_100, notes_10, notes_100), (1, 1, 1, 1));
}

fn statement_counts(candidates: usize) -> (usize, usize) {
    let now = LocalDateTime::parse("2026-11-20 09:00").unwrap();
    let mut workspace = Workspace::open_in_memory_with_clock(FixedClock::at(now)).unwrap();
    let tag = workspace.ensure_tag("杭州").unwrap();
    for i in 0..candidates {
        let task = workspace
            .create_task(&NewTask {
                title: format!("任务 {i}"),
                ..Default::default()
            })
            .unwrap();
        workspace.attach_tag(task.task.id, tag.id).unwrap();
        workspace
            .publish_quick_note(&format!("小记 {i}"), &["杭州".into()])
            .unwrap();
    }

    let count = Arc::new(AtomicUsize::new(0));
    let trace_count = Arc::clone(&count);
    workspace
        .conn
        .trace_v2(
            TraceEventCodes::SQLITE_TRACE_STMT,
            Some(move |event: TraceEvent<'_>| {
                if let TraceEvent::Stmt(_, sql) = event
                    && !sql.starts_with("--")
                {
                    trace_count.fetch_add(1, Ordering::Relaxed);
                }
            }),
        )
        .unwrap();

    let task_matches = workspace.search_tasks("杭州", 8).unwrap();
    let tasks = count.swap(0, Ordering::Relaxed);
    let note_matches = workspace.search_quick_notes("杭州", 8).unwrap();
    let notes = count.load(Ordering::Relaxed);
    assert_eq!(task_matches.len(), 8);
    assert_eq!(note_matches.len(), 8);
    (tasks, notes)
}

#[test]
fn palette_search_preserves_legacy_task_date_order() {
    let now = LocalDateTime::parse("2026-11-20 09:00").unwrap();
    let mut workspace = Workspace::open_in_memory_with_clock(FixedClock::at(now)).unwrap();
    let inbox = workspace
        .create_task(&NewTask {
            title: "杭州收件箱任务".into(),
            ..Default::default()
        })
        .unwrap();
    let legacy = workspace
        .create_task(&NewTask {
            title: "杭州旧日期任务".into(),
            ..Default::default()
        })
        .unwrap();
    // Older versions accepted this Due Date, which the workspace still reads.
    workspace
        .conn
        .execute(
            "UPDATE tasks SET due_date = '2026-02-30' WHERE id = ?",
            [legacy.task.id],
        )
        .unwrap();

    let matches = workspace.search_tasks("杭州", 8).unwrap();
    assert_eq!(
        matches,
        vec![
            (legacy.task.id, legacy.task.title),
            (inbox.task.id, inbox.task.title)
        ]
    );
}

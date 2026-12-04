//! Bounded projections for command-palette results.

use rusqlite::functions::FunctionFlags;
use rusqlite::{Connection, params};

use super::quick_notes::note_preview;
use super::{Result, Workspace};
use crate::domain::task::TaskPlacement;
use crate::domain::{LocalDate, LocalDateTime, LocalTime, TaskStatus};

pub(super) fn register_functions(conn: &Connection) -> rusqlite::Result<()> {
    let flags = FunctionFlags::SQLITE_UTF8
        | FunctionFlags::SQLITE_DETERMINISTIC
        | FunctionFlags::SQLITE_DIRECTONLY;
    conn.create_scalar_function("kanon_contains_lowercase", 2, flags, |ctx| {
        let text = ctx.get_raw(0).as_str()?;
        let needle = ctx.get_raw(1).as_str()?;
        // Match Rust's Unicode lowercase semantics, including contextual mappings.
        Ok(text.to_lowercase().contains(needle))
    })?;
    conn.create_scalar_function("kanon_task_group", 6, flags, |ctx| {
        let now =
            LocalDateTime::parse(ctx.get_raw(5).as_str()?).ok_or(rusqlite::Error::InvalidQuery)?;
        let placement = TaskPlacement {
            status: TaskStatus::parse(ctx.get_raw(0).as_str()?)
                .ok_or(rusqlite::Error::InvalidQuery)?,
            project_id: ctx.get(1)?,
            scheduled_date: ctx
                .get_raw(2)
                .as_str_or_null()?
                .and_then(LocalDate::decode_stored),
            due_date: ctx
                .get_raw(3)
                .as_str_or_null()?
                .and_then(LocalDate::decode_stored),
            due_time: ctx.get_raw(4).as_str_or_null()?.and_then(LocalTime::parse),
        };
        Ok(placement.group_at(now) as i64)
    })?;
    conn.create_scalar_function("kanon_note_preview", 1, flags, |ctx| {
        Ok(note_preview(ctx.get_raw(0).as_str()?, 70))
    })
}

impl Workspace {
    /// Task IDs and titles in task-group and manual order, matching a lowercased literal needle.
    pub fn search_tasks(&self, needle: &str, limit: u32) -> Result<Vec<(i64, String)>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, title FROM tasks
             WHERE trashed_at IS NULL
               AND (kanon_contains_lowercase(title, ?1) OR kanon_contains_lowercase(memo, ?1)
                    OR EXISTS (SELECT 1 FROM task_tags AS assoc JOIN tags ON tags.id = assoc.tag_id
                               WHERE assoc.task_id = tasks.id AND kanon_contains_lowercase(tags.name, ?1)))
             ORDER BY kanon_task_group(status, project_id, scheduled_date, due_date, due_time, ?2),
                      sort_order, id
             LIMIT ?3",
        )?;
        Ok(stmt
            .query_map(params![needle, self.now().to_string(), limit], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?)
    }

    /// Active Quick Note IDs and palette previews, matching a lowercased literal needle.
    pub fn search_quick_notes(&self, needle: &str, limit: u32) -> Result<Vec<(i64, String)>> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT id, kanon_note_preview(content) FROM (
                 SELECT id, content, pinned, created_at FROM quick_notes
                 WHERE trashed_at IS NULL AND archived = 0
                   AND (kanon_contains_lowercase(content, ?1)
                        OR EXISTS (SELECT 1 FROM quick_note_tags AS assoc JOIN tags ON tags.id = assoc.tag_id
                                   WHERE assoc.quick_note_id = quick_notes.id AND kanon_contains_lowercase(tags.name, ?1)))
                 ORDER BY pinned DESC, created_at DESC, id DESC
                 LIMIT ?2
             ) ORDER BY pinned DESC, created_at DESC, id DESC",
        )?;
        Ok(stmt
            .query_map(params![needle, limit], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect::<rusqlite::Result<_>>()?)
    }
}

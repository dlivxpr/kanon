use std::io;
use std::path::Path;

use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, Error, ErrorCode, OpenFlags, Transaction, ffi};

use super::identity::{WorkspaceFormat, classify_workspace};
use super::{Result, Workspace, WorkspaceError};

impl Workspace {
    /// Recovers a verified snapshot at a new path without modifying the source
    /// or replacing an existing destination.
    pub fn restore_backup_copy(backup: &Path, destination: &Path) -> Result<()> {
        let source = Connection::open_with_flags(
            backup,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        let destination = std::path::absolute(destination).map_err(WorkspaceError::Io)?;
        let parent = destination.parent().ok_or_else(|| {
            WorkspaceError::Io(io::Error::new(
                io::ErrorKind::InvalidInput,
                "missing file name",
            ))
        })?;
        let staging = tempfile::TempDir::with_prefix_in(".kanon-restore-", parent)
            .map_err(WorkspaceError::Io)?;
        let file = tempfile::NamedTempFile::new_in(staging.path())
            .map_err(WorkspaceError::Io)?
            .into_temp_path();
        let mut copy = Connection::open(&file)?;
        copy.pragma_update(None, "trusted_schema", false)?;

        // Read all pages from one SQLite snapshot, including committed WAL data.
        copy_database(&source, &mut copy).map_err(backup_sqlite_error)?;
        drop(source);
        verify_snapshot(&mut copy).map_err(|error| match error {
            WorkspaceError::Sqlite(error) => backup_sqlite_error(error),
            other => other,
        })?;
        copy.close().map_err(|(_, error)| error)?;

        // Publish the exact checked file, with an atomic no-replace destination
        // check. No validation or error path writes to the final name.
        file.persist_noclobber(destination)
            .map_err(|error| WorkspaceError::Io(error.error))?;
        Ok(())
    }
}

fn copy_database(source: &Connection, copy: &mut Connection) -> rusqlite::Result<()> {
    let backup = Backup::new(source, copy)?;
    match backup.step(-1)? {
        StepResult::Done => Ok(()),
        StepResult::Busy => Err(Error::SqliteFailure(
            ffi::Error::new(ffi::SQLITE_BUSY),
            None,
        )),
        StepResult::Locked => Err(Error::SqliteFailure(
            ffi::Error::new(ffi::SQLITE_LOCKED),
            None,
        )),
        _ => unreachable!("a negative page count copies all remaining pages"),
    }
}

fn backup_sqlite_error(error: Error) -> WorkspaceError {
    match error.sqlite_error_code() {
        Some(ErrorCode::NotADatabase) => WorkspaceError::UnknownWorkspace,
        Some(ErrorCode::DatabaseCorrupt) => WorkspaceError::DamagedBackup(error.to_string()),
        _ => error.into(),
    }
}

fn verify_snapshot(copy: &mut Connection) -> Result<()> {
    let snapshot = copy.transaction()?;
    if matches!(classify_workspace(&snapshot)?, WorkspaceFormat::Empty) {
        return Err(WorkspaceError::UnknownWorkspace);
    }
    let integrity: String =
        snapshot.query_row("PRAGMA main.integrity_check(1)", [], |row| row.get(0))?;
    if integrity != "ok" {
        return Err(WorkspaceError::DamagedBackup(integrity));
    }

    let foreign_key = snapshot.query_row("PRAGMA main.foreign_key_check", [], |row| {
        Ok((row.get::<_, String>(0)?, row.get::<_, String>(2)?))
    });
    match foreign_key {
        Ok((table, parent)) => {
            return Err(WorkspaceError::BrokenBackupRelationships(format!(
                "{table} refers to a missing {parent}"
            )));
        }
        Err(Error::QueryReturnedNoRows) => {}
        Err(error) if error.sqlite_error_code() == Some(ErrorCode::Unknown) => {
            return Err(WorkspaceError::BrokenBackupRelationships(error.to_string()));
        }
        Err(error) => return Err(error.into()),
    }
    verify_ownership(&snapshot)?;
    snapshot.commit()?;
    Ok(())
}

fn verify_ownership(snapshot: &Transaction<'_>) -> Result<()> {
    let mut table_exists = snapshot.prepare(
        "SELECT EXISTS (SELECT 1 FROM main.sqlite_schema WHERE type = 'table' AND name = ?)",
    )?;
    let mut has_table =
        |name| -> Result<bool> { Ok(table_exists.query_row([name], |row| row.get(0))?) };
    // Older tables can omit FK declarations or be absent altogether.
    // Mention targets can go away; only the referencing Document must exist.
    for &WorkspaceLink {
        child,
        foreign_key,
        parent,
        presence,
    } in WORKSPACE_LINKS
    {
        if !has_table(child)? {
            continue;
        }
        let parent_exists = has_table(parent)?;
        let predicate = match (presence, parent_exists) {
            (LinkPresence::Required, true) => {
                format!("NOT EXISTS (SELECT 1 FROM {parent} WHERE id = child.{foreign_key})")
            }
            (LinkPresence::Optional, true) => format!(
                "child.{foreign_key} IS NOT NULL AND
                 NOT EXISTS (SELECT 1 FROM {parent} WHERE id = child.{foreign_key})"
            ),
            (LinkPresence::Required, false) => "1".to_owned(),
            (LinkPresence::Optional, false) => format!("child.{foreign_key} IS NOT NULL"),
        };
        let sql = format!("SELECT EXISTS (SELECT 1 FROM {child} AS child WHERE {predicate})");
        if snapshot.query_row(&sql, [], |row| row.get(0))? {
            return Err(WorkspaceError::BrokenBackupRelationships(format!(
                "{child}.{foreign_key} has no {parent}"
            )));
        }
    }

    if has_table("catalog_nodes")? {
        // Both parents and attached Documents must belong to this same book.
        verify_link(
            snapshot,
            "catalog node ownership",
            "SELECT EXISTS (
                SELECT 1 FROM catalog_nodes AS node
                LEFT JOIN catalog_nodes AS parent ON parent.id = node.parent_id
                LEFT JOIN documents AS doc ON doc.id = node.document_id
                WHERE node.parent_id IS NOT NULL AND parent.book_id IS NOT node.book_id
                   OR node.document_id IS NOT NULL AND doc.book_id IS NOT node.book_id
            )",
        )?;
        // Every node has at most one parent, so traversing from roots never
        // enters a cycle; any nodes left unvisited after the check are cyclic.
        verify_link(
            snapshot,
            "catalog parent cycle",
            "WITH RECURSIVE tree(id) AS (
                SELECT id FROM catalog_nodes WHERE parent_id IS NULL
                UNION ALL
                SELECT node.id FROM catalog_nodes node JOIN tree ON node.parent_id = tree.id
             )
             SELECT (SELECT count(*) FROM tree) <> (SELECT count(*) FROM catalog_nodes)",
        )?;
    }
    if has_table("projects")? && has_table("catalog_nodes")? {
        verify_link(
            snapshot,
            "Project Knowledge Base binding",
            "SELECT EXISTS (
                SELECT 1 FROM projects AS project JOIN catalog_nodes AS node
                  ON node.id = project.linked_group_node_id
                WHERE project.linked_book_id IS NOT NULL AND project.linked_book_id <> node.book_id
            )",
        )?;
    }
    Ok(())
}

fn verify_link(snapshot: &Transaction<'_>, name: &str, sql: &str) -> Result<()> {
    if snapshot.query_row(sql, [], |row| row.get(0))? {
        return Err(WorkspaceError::BrokenBackupRelationships(name.to_owned()));
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum LinkPresence {
    Required,
    Optional,
}

struct WorkspaceLink {
    child: &'static str,
    foreign_key: &'static str,
    parent: &'static str,
    presence: LinkPresence,
}

impl WorkspaceLink {
    const fn new(
        child: &'static str,
        foreign_key: &'static str,
        parent: &'static str,
        presence: LinkPresence,
    ) -> Self {
        Self {
            child,
            foreign_key,
            parent,
            presence,
        }
    }
}

use LinkPresence::{Optional, Required};

const WORKSPACE_LINKS: &[WorkspaceLink] = &[
    WorkspaceLink::new("documents", "book_id", "knowledge_bases", Required),
    WorkspaceLink::new("catalog_nodes", "book_id", "knowledge_bases", Required),
    WorkspaceLink::new("catalog_nodes", "parent_id", "catalog_nodes", Optional),
    WorkspaceLink::new("catalog_nodes", "document_id", "documents", Optional),
    WorkspaceLink::new("document_visits", "document_id", "documents", Required),
    WorkspaceLink::new("document_revisions", "document_id", "documents", Required),
    WorkspaceLink::new("document_references", "document_id", "documents", Required),
    WorkspaceLink::new("document_assets", "document_id", "documents", Required),
    WorkspaceLink::new("projects", "linked_book_id", "knowledge_bases", Optional),
    WorkspaceLink::new(
        "projects",
        "linked_group_node_id",
        "catalog_nodes",
        Optional,
    ),
    WorkspaceLink::new("milestones", "project_id", "projects", Required),
    WorkspaceLink::new("tasks", "project_id", "projects", Optional),
    WorkspaceLink::new("tasks", "milestone_id", "milestones", Optional),
    WorkspaceLink::new("task_subtasks", "task_id", "tasks", Required),
    WorkspaceLink::new("task_tags", "task_id", "tasks", Required),
    WorkspaceLink::new("task_tags", "tag_id", "tags", Required),
    WorkspaceLink::new("document_tags", "document_id", "documents", Required),
    WorkspaceLink::new("document_tags", "tag_id", "tags", Required),
    WorkspaceLink::new("quick_note_tags", "quick_note_id", "quick_notes", Required),
    WorkspaceLink::new("quick_note_tags", "tag_id", "tags", Required),
];

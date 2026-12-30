//! Single-editor lock, draft, checkpoint, conflict, and leave-tab coordination
//! for `WorkspaceEntry`.

use crate::domain::WorkspaceError;

use super::dto::{
    ConflictResolutionDto, DocumentDto, EditorLockInfoDto, EditorLockOutcomeDto,
    EditorSaveStateDto, FlushAllResultDto, LeaveTabCheckDto,
};
use super::registry::{WorkspaceEntry, format_workspace_error};

/// Active Document editor draft state coordinated across TSX tabs and Rust canvases.
#[derive(Debug, Clone)]
pub(crate) struct EditorDraft {
    pub(crate) tab_id: u32,
    pub(crate) document_id: i64,
    pub(crate) session_id: u64,
    pub(crate) book_id: i64,
    pub(crate) title: String,
    pub(crate) body: String,
    pub(crate) base_version: i64,
    pub(crate) conflict_version: Option<i64>,
    pub(crate) save_state: EditorSaveStateDto,
    pub(crate) composing_title: bool,
    pub(crate) composing_body: bool,
    pub(crate) last_edit_ms: Option<u64>,
    pub(crate) dirty_since_ms: Option<u64>,
    pub(crate) save_retry_at_ms: Option<u64>,
    pub(crate) pending_checkpoint: Option<(String, String)>,
    pub(crate) last_checkpoint_ms: Option<u64>,
    pub(crate) history_since_ms: Option<u64>,
    pub(crate) history_retry_at_ms: Option<u64>,
}

impl EditorDraft {
    pub(crate) fn to_dto(&self) -> EditorLockInfoDto {
        EditorLockInfoDto {
            tab_id: self.tab_id,
            document_id: self.document_id,
            session_id: self.session_id,
            title: self.title.clone(),
            body: self.body.clone(),
            base_version: self.base_version,
            conflict_version: self.conflict_version,
            save_state: self.save_state,
            composing_title: self.composing_title,
            composing_body: self.composing_body,
        }
    }

    pub(crate) fn composing(&self) -> bool {
        self.composing_title || self.composing_body
    }

    pub(crate) fn dirty(&self) -> bool {
        !matches!(self.save_state, EditorSaveStateDto::Saved)
    }
}

impl WorkspaceEntry {
    pub(crate) fn acquire_lock(&mut self, tab_id: u32, document_id: i64) -> EditorLockOutcomeDto {
        if let Some(existing) = self.drafts.iter().find(|d| d.document_id == document_id) {
            return if existing.tab_id == tab_id {
                EditorLockOutcomeDto::Granted {
                    lock: existing.to_dto(),
                }
            } else {
                EditorLockOutcomeDto::FocusOther {
                    tab_id: existing.tab_id,
                }
            };
        }
        if self.drafts.iter().any(|d| d.tab_id == tab_id) {
            return EditorLockOutcomeDto::Unavailable {
                reason: "该标签页正在编辑另一篇文档。请先完成当前编辑。".to_owned(),
            };
        }
        let doc = match self.workspace.document(document_id) {
            Ok(Some(doc)) => doc,
            Ok(None) => {
                return EditorLockOutcomeDto::Unavailable {
                    reason: format!("文档 {document_id} 不存在或已移入回收站。"),
                };
            }
            Err(err) => {
                return EditorLockOutcomeDto::Unavailable {
                    reason: format!("读取文档失败：{err}"),
                };
            }
        };
        self.next_editor_session = self.next_editor_session.saturating_add(1);
        let draft = EditorDraft {
            tab_id,
            document_id,
            session_id: self.next_editor_session,
            book_id: doc.book_id,
            title: doc.title,
            body: doc.body,
            base_version: doc.version,
            conflict_version: None,
            save_state: EditorSaveStateDto::Saved,
            composing_title: false,
            composing_body: false,
            last_edit_ms: None,
            dirty_since_ms: None,
            save_retry_at_ms: None,
            pending_checkpoint: None,
            last_checkpoint_ms: None,
            history_since_ms: None,
            history_retry_at_ms: None,
        };
        let dto = draft.to_dto();
        self.drafts.push(draft);
        self.bump_editor_revision();
        EditorLockOutcomeDto::Granted { lock: dto }
    }

    pub(crate) fn record_draft_edit(
        &mut self,
        tab_id: u32,
        document_id: i64,
        title: Option<String>,
        body: Option<String>,
        now_ms: u64,
    ) -> Option<u64> {
        let draft = self
            .drafts
            .iter_mut()
            .find(|d| d.tab_id == tab_id && d.document_id == document_id)?;
        let mut changed = false;
        if let Some(next_title) = title
            && draft.title != next_title
        {
            draft.title = next_title;
            changed = true;
        }
        if let Some(next_body) = body
            && draft.body != next_body
        {
            draft.body = next_body;
            changed = true;
        }
        if !changed {
            return None;
        }
        draft.last_edit_ms = Some(now_ms);
        draft.dirty_since_ms.get_or_insert(now_ms);
        draft.history_since_ms.get_or_insert(now_ms);
        if draft.save_state == EditorSaveStateDto::Saved
            || draft.save_state == EditorSaveStateDto::Failed
        {
            draft.save_state = EditorSaveStateDto::Dirty;
        }
        Some(self.bump_editor_revision())
    }

    pub(crate) fn finish_editor_lock(
        &mut self,
        tab_id: u32,
        document_id: i64,
        now_ms: u64,
    ) -> Result<bool, String> {
        let flushed = self.flush_one(tab_id, document_id)?;
        if !flushed {
            return Ok(false);
        }
        let _ = self.save_checkpoint_if_due(tab_id, document_id, now_ms, true);
        let _ = self.release_lock(tab_id, document_id);
        Ok(true)
    }

    pub(crate) fn promote_checklist_for_tab(
        &mut self,
        tab_id: u32,
        document_id: i64,
        editor_body: &str,
        title: &str,
        project_id: Option<i64>,
        now_ms: u64,
    ) -> Result<crate::domain::Promotion, String> {
        let Some(index) = self
            .drafts
            .iter()
            .position(|d| d.tab_id == tab_id && d.document_id == document_id)
        else {
            return Err(format!(
                "[NotFound] no editor lock for document {document_id} in tab {tab_id}"
            ));
        };
        if self.drafts[index].composing() {
            return Err("[InvalidOperation] finish IME composition before promoting".to_owned());
        }
        let base_version = self.drafts[index].base_version;
        match self.workspace.promote_checklist_item(
            document_id,
            Some(base_version),
            editor_body,
            title,
            project_id,
        ) {
            Ok(promotion) => {
                let draft = &mut self.drafts[index];
                draft.base_version = promotion.document.version;
                draft.title = promotion.document.title.clone();
                draft.body = promotion.document.body.clone();
                draft.conflict_version = None;
                draft.save_state = EditorSaveStateDto::Saved;
                draft.dirty_since_ms = None;
                draft.save_retry_at_ms = None;
                draft.last_edit_ms = Some(now_ms);
                draft.history_since_ms.get_or_insert(now_ms);
                draft.pending_checkpoint = Some((
                    promotion.document.title.clone(),
                    promotion.document.body.clone(),
                ));
                self.bump_editor_revision();
                self.bump_revision();
                Ok(promotion)
            }
            Err(WorkspaceError::StaleDocument) => {
                let current_version = self.workspace.document_version(document_id).ok().flatten();
                let draft = &mut self.drafts[index];
                draft.save_state = EditorSaveStateDto::Conflict;
                draft.conflict_version = current_version;
                self.bump_editor_revision();
                Err(format_workspace_error(WorkspaceError::StaleDocument))
            }
            Err(err) => Err(format_workspace_error(err)),
        }
    }

    pub(crate) fn save_checkpoint_if_due(
        &mut self,
        tab_id: u32,
        document_id: i64,
        now_ms: u64,
        force: bool,
    ) -> bool {
        const CHECKPOINT_IDLE_MS: u64 = 10_000;
        const CHECKPOINT_LIMIT_MS: u64 = 60_000;
        const WRITE_RETRY_MS: u64 = 5_000;

        let Some(index) = self
            .drafts
            .iter()
            .position(|d| d.tab_id == tab_id && d.document_id == document_id)
        else {
            return false;
        };
        let draft = &self.drafts[index];
        if draft.composing() {
            return false;
        }
        if !force {
            if let Some(retry_at) = draft.history_retry_at_ms
                && now_ms < retry_at
            {
                return false;
            }
            let Some(last_edit) = draft.last_edit_ms else {
                return false;
            };
            if !crate::domain::should_snapshot(
                last_edit,
                draft.last_checkpoint_ms,
                now_ms,
                CHECKPOINT_IDLE_MS,
                CHECKPOINT_LIMIT_MS,
            ) {
                return false;
            }
        }
        let Some((title, body)) = draft.pending_checkpoint.clone() else {
            return false;
        };
        match self
            .workspace
            .save_automatic_revision(document_id, &title, &body)
        {
            Ok(saved) => {
                let draft = &mut self.drafts[index];
                draft.pending_checkpoint = None;
                draft.history_since_ms = None;
                draft.history_retry_at_ms = None;
                draft.last_checkpoint_ms = Some(now_ms);
                if saved {
                    self.bump_revision();
                }
                saved
            }
            Err(_) => {
                self.drafts[index].history_retry_at_ms =
                    Some(now_ms.saturating_add(WRITE_RETRY_MS));
                false
            }
        }
    }

    pub(crate) fn release_lock(&mut self, tab_id: u32, document_id: i64) -> bool {
        let before = self.drafts.len();
        self.drafts
            .retain(|d| !(d.tab_id == tab_id && d.document_id == document_id));
        let removed = self.drafts.len() != before;
        if removed {
            self.bump_editor_revision();
        }
        removed
    }

    pub(crate) fn flush_one(&mut self, tab_id: u32, document_id: i64) -> Result<bool, String> {
        let Some(index) = self
            .drafts
            .iter()
            .position(|d| d.tab_id == tab_id && d.document_id == document_id)
        else {
            return Ok(true);
        };
        let draft = &self.drafts[index];
        if draft.composing() {
            return Ok(false);
        }
        match draft.save_state {
            EditorSaveStateDto::Saved => return Ok(true),
            EditorSaveStateDto::Conflict => {
                return Ok(false);
            }
            EditorSaveStateDto::Dirty | EditorSaveStateDto::Failed => {}
        }
        let title = draft.title.clone();
        let body = draft.body.clone();
        let base_version = draft.base_version;
        match self.workspace.update_document_body_and_references(
            document_id,
            &title,
            &body,
            Some(base_version),
        ) {
            Ok(doc) => {
                let draft = &mut self.drafts[index];
                draft.base_version = doc.version;
                draft.title = doc.title.clone();
                draft.body = doc.body.clone();
                draft.conflict_version = None;
                draft.save_state = EditorSaveStateDto::Saved;
                draft.dirty_since_ms = None;
                draft.save_retry_at_ms = None;
                draft.pending_checkpoint = Some((doc.title, doc.body));
                self.bump_editor_revision();
                self.bump_revision();
                Ok(true)
            }
            Err(WorkspaceError::StaleDocument) => {
                let current_version = self.workspace.document_version(document_id).ok().flatten();
                let draft = &mut self.drafts[index];
                draft.save_state = EditorSaveStateDto::Conflict;
                draft.conflict_version = current_version;
                self.bump_editor_revision();
                Ok(false)
            }
            Err(err) => {
                let draft = &mut self.drafts[index];
                draft.save_state = EditorSaveStateDto::Failed;
                draft.save_retry_at_ms =
                    Some((nsh_core::time::unix_ms() as u64).saturating_add(5_000));
                self.bump_editor_revision();
                Err(format_workspace_error(err))
            }
        }
    }

    pub(crate) fn save_named_revision_for_tab(
        &mut self,
        tab_id: u32,
        document_id: i64,
        name: &str,
        shown_version: Option<i64>,
    ) -> Result<DocumentDto, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err("[InvalidOperation] revision name cannot be empty".to_owned());
        }
        let lock_idx = self
            .drafts
            .iter()
            .position(|d| d.document_id == document_id);
        if let Some(index) = lock_idx {
            let draft = &self.drafts[index];
            if draft.tab_id != tab_id && (draft.dirty() || draft.composing()) {
                return Err(format!(
                    "[InvalidOperation] document {document_id} has pending edits in tab {}",
                    draft.tab_id
                ));
            }
            if draft.tab_id == tab_id {
                if draft.composing() {
                    return Err(
                        "[InvalidOperation] please finish IME composition before saving a version"
                            .to_owned(),
                    );
                }
                if draft.save_state == EditorSaveStateDto::Conflict {
                    return Err(
                        "[StaleDocument] resolve the document conflict before saving a version"
                            .to_owned(),
                    );
                }
                let edit = draft
                    .dirty()
                    .then(|| (draft.title.clone(), draft.body.clone()));
                let base_version = draft.base_version;
                let edit_refs = edit.as_ref().map(|(t, b)| (t.as_str(), b.as_str()));
                match self.workspace.save_named_revision(
                    document_id,
                    trimmed,
                    base_version,
                    edit_refs,
                ) {
                    Ok(Some(doc)) => {
                        let draft = &mut self.drafts[index];
                        draft.base_version = doc.version;
                        draft.title = doc.title.clone();
                        draft.body = doc.body.clone();
                        draft.conflict_version = None;
                        draft.save_state = EditorSaveStateDto::Saved;
                        draft.dirty_since_ms = None;
                        draft.save_retry_at_ms = None;
                        draft.pending_checkpoint = None;
                        draft.history_since_ms = None;
                        draft.history_retry_at_ms = None;
                        self.bump_editor_revision();
                        self.bump_revision();
                        return Ok(doc.into());
                    }
                    Ok(None) => {
                        return Err(format!("[NotFound] document {document_id} not found"));
                    }
                    Err(WorkspaceError::StaleDocument) => {
                        let current_version =
                            self.workspace.document_version(document_id).ok().flatten();
                        let draft = &mut self.drafts[index];
                        draft.save_state = EditorSaveStateDto::Conflict;
                        draft.conflict_version = current_version;
                        self.bump_editor_revision();
                        return Err(format_workspace_error(WorkspaceError::StaleDocument));
                    }
                    Err(err) => return Err(format_workspace_error(err)),
                }
            }
        }
        let version = match shown_version {
            Some(v) => v,
            None => self
                .workspace
                .document_version(document_id)
                .map_err(format_workspace_error)?
                .ok_or_else(|| format!("[NotFound] document {document_id} not found"))?,
        };
        let doc = self
            .workspace
            .save_named_revision(document_id, trimmed, version, None)
            .map_err(format_workspace_error)?
            .ok_or_else(|| format!("[NotFound] document {document_id} not found"))?;
        self.bump_revision();
        Ok(doc.into())
    }

    pub(crate) fn resolve_conflict(
        &mut self,
        tab_id: u32,
        document_id: i64,
        resolution: ConflictResolutionDto,
    ) -> Result<Option<DocumentDto>, String> {
        let Some(index) = self
            .drafts
            .iter()
            .position(|d| d.tab_id == tab_id && d.document_id == document_id)
        else {
            return Err(format!(
                "[NotFound] no editor lock for document {document_id} in tab {tab_id}"
            ));
        };
        if self.drafts[index].composing() {
            return Err(
                "[InvalidOperation] please finish IME composition before resolving conflict"
                    .to_owned(),
            );
        }
        match resolution {
            ConflictResolutionDto::Discard => {
                self.drafts.remove(index);
                self.bump_editor_revision();
                self.bump_revision();
                Ok(None)
            }
            ConflictResolutionDto::Overwrite => {
                let current_version = self.drafts[index]
                    .conflict_version
                    .or_else(|| self.workspace.document_version(document_id).ok().flatten());
                let title = self.drafts[index].title.clone();
                let body = self.drafts[index].body.clone();
                let doc = self
                    .workspace
                    .update_document_body_and_references(
                        document_id,
                        &title,
                        &body,
                        current_version,
                    )
                    .map_err(format_workspace_error)?;
                let draft = &mut self.drafts[index];
                draft.base_version = doc.version;
                draft.title = doc.title.clone();
                draft.body = doc.body.clone();
                draft.conflict_version = None;
                draft.save_state = EditorSaveStateDto::Saved;
                draft.dirty_since_ms = None;
                draft.save_retry_at_ms = None;
                draft.pending_checkpoint = Some((doc.title.clone(), doc.body.clone()));
                self.bump_editor_revision();
                self.bump_revision();
                Ok(Some(doc.into()))
            }
        }
    }

    pub(crate) fn can_leave_tab(&self, tab_id: u32) -> LeaveTabCheckDto {
        let Some(draft) = self.drafts.iter().find(|d| d.tab_id == tab_id) else {
            return LeaveTabCheckDto {
                can_leave: true,
                document_id: None,
                dirty: false,
                composing: false,
                has_conflict: false,
                reason: None,
            };
        };
        let composing = draft.composing();
        let has_conflict = draft.save_state == EditorSaveStateDto::Conflict;
        let dirty = draft.dirty();
        let (can_leave, reason) = if composing {
            (false, Some("请先确认输入法文字后再离开。".to_owned()))
        } else if has_conflict {
            (false, Some("文档存在版本冲突，请先处理冲突。".to_owned()))
        } else if draft.save_state == EditorSaveStateDto::Failed {
            (false, Some("文档保存失败，请重试后再离开。".to_owned()))
        } else {
            (true, None)
        };
        LeaveTabCheckDto {
            can_leave,
            document_id: Some(draft.document_id),
            dirty,
            composing,
            has_conflict,
            reason,
        }
    }

    pub(crate) fn flush_all(&mut self) -> FlushAllResultDto {
        let keys: Vec<(u32, i64)> = self
            .drafts
            .iter()
            .map(|d| (d.tab_id, d.document_id))
            .collect();
        let mut blocked = Vec::new();
        let mut first_reason = None;
        let now_ms = nsh_core::time::unix_ms() as u64;
        for (tab_id, doc_id) in keys {
            match self.flush_one(tab_id, doc_id) {
                Ok(true) => {
                    let _ = self.save_checkpoint_if_due(tab_id, doc_id, now_ms, true);
                }
                Ok(false) => {
                    blocked.push(doc_id);
                    if first_reason.is_none() {
                        first_reason = self.can_leave_tab(tab_id).reason;
                    }
                }
                Err(err) => {
                    blocked.push(doc_id);
                    if first_reason.is_none() {
                        first_reason = Some(err);
                    }
                }
            }
        }
        FlushAllResultDto {
            all_saved: blocked.is_empty(),
            blocked_document_ids: blocked,
            reason: first_reason,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::bridge::dto::{ConflictResolutionDto, EditorLockOutcomeDto, EditorSaveStateDto};
    use crate::bridge::registry::WorkspaceEntry;
    use crate::domain::{FixedClock, LocalDateTime, Workspace};

    fn test_entry() -> (WorkspaceEntry, i64, i64) {
        let clock = FixedClock::at(LocalDateTime::parse("2026-11-20 09:00").expect("valid clock"));
        let mut ws = Workspace::open_in_memory_with_clock(clock.clone()).expect("open in-memory");
        let book = ws.create_knowledge_base("手册").expect("book");
        let doc1 = ws.create_document(book.id, None, "文档 A").expect("doc1");
        let doc2 = ws.create_document(book.id, None, "文档 B").expect("doc2");
        let entry = WorkspaceEntry::new(ws, clock.clone(), Some(clock), true);
        (entry, doc1.id, doc2.id)
    }

    #[test]
    fn single_editor_lock_grants_focuses_other_and_blocks_second_doc_on_same_tab() {
        let (mut entry, doc1, doc2) = test_entry();
        assert!(matches!(
            entry.acquire_lock(1, doc1),
            EditorLockOutcomeDto::Granted { .. }
        ));
        // Re-acquiring on the same tab returns Granted.
        assert!(matches!(
            entry.acquire_lock(1, doc1),
            EditorLockOutcomeDto::Granted { .. }
        ));
        // Another tab asking for the same Document gets FocusOther.
        assert!(matches!(
            entry.acquire_lock(2, doc1),
            EditorLockOutcomeDto::FocusOther { tab_id: 1 }
        ));
        // Same tab asking for a different Document is Unavailable.
        assert!(matches!(
            entry.acquire_lock(1, doc2),
            EditorLockOutcomeDto::Unavailable { .. }
        ));
        assert!(entry.release_lock(1, doc1));
        assert!(matches!(
            entry.acquire_lock(2, doc1),
            EditorLockOutcomeDto::Granted { .. }
        ));
    }

    #[test]
    fn composing_guard_blocks_flush_leave_and_named_revision() {
        let (mut entry, doc1, _) = test_entry();
        entry.acquire_lock(1, doc1);
        entry.record_draft_edit(1, doc1, None, Some("草稿".to_owned()), 1_000);
        entry.drafts[0].composing_body = true;

        assert!(!entry.can_leave_tab(1).can_leave);
        assert!(entry.can_leave_tab(1).composing);
        assert!(!entry.flush_one(1, doc1).unwrap());
        assert!(!entry.flush_all().all_saved);
        assert!(
            entry
                .save_named_revision_for_tab(1, doc1, "v1", None)
                .is_err()
        );

        entry.drafts[0].composing_body = false;
        assert!(entry.can_leave_tab(1).can_leave);
        assert!(entry.flush_one(1, doc1).unwrap());
        assert_eq!(entry.drafts[0].save_state, EditorSaveStateDto::Saved);
    }

    #[test]
    fn conflict_detection_and_resolution_overwrite_or_discard() {
        let (mut entry, doc1, _) = test_entry();
        entry.acquire_lock(1, doc1);
        entry.record_draft_edit(1, doc1, None, Some("本地修改".to_owned()), 1_000);

        // Simulate an external write advancing the DB version.
        entry
            .workspace
            .update_document_body_and_references(doc1, "文档 A", "外部修改", None)
            .expect("external update");

        assert!(!entry.flush_one(1, doc1).unwrap());
        assert_eq!(entry.drafts[0].save_state, EditorSaveStateDto::Conflict);
        assert!(!entry.can_leave_tab(1).can_leave);

        let overwritten = entry
            .resolve_conflict(1, doc1, ConflictResolutionDto::Overwrite)
            .expect("overwrite ok")
            .expect("returns doc");
        assert_eq!(overwritten.body, "本地修改");
        assert_eq!(entry.drafts[0].save_state, EditorSaveStateDto::Saved);

        // Test discard path releases the lock cleanly.
        entry.record_draft_edit(1, doc1, None, Some("将被丢弃".to_owned()), 2_000);
        entry
            .resolve_conflict(1, doc1, ConflictResolutionDto::Discard)
            .expect("discard ok");
        assert!(entry.drafts.is_empty());
        assert_eq!(
            entry.workspace.document(doc1).unwrap().unwrap().body,
            "本地修改"
        );
    }

    #[test]
    fn checkpoint_respects_idle_window_and_force_flag() {
        let (mut entry, doc1, _) = test_entry();
        entry.acquire_lock(1, doc1);
        entry.record_draft_edit(1, doc1, None, Some("快照内容".to_owned()), 1_000);
        assert!(entry.flush_one(1, doc1).unwrap());

        // Too soon before 10s idle window.
        assert!(!entry.save_checkpoint_if_due(1, doc1, 5_000, false));
        // Past 10s idle window saves an automatic checkpoint.
        assert!(entry.save_checkpoint_if_due(1, doc1, 12_000, false));
        // Second call without new edits does nothing.
        assert!(!entry.save_checkpoint_if_due(1, doc1, 30_000, true));
    }
}

//! A close, exit or workspace change has one pending action. A discard is only
//! final once the last modified document has been answered.
use super::*;

pub struct CloseConfirmation {
    pub doc_id: u32,
    pub action: PendingAction,
    pub error: Option<String>,
    resume_block: bool,
    discarded: Vec<u32>,
}

impl State {
    /// Return true only when Rune can close synchronously.
    pub fn request_exit(&mut self, intent: ExitIntent, tx: &mut Tx) -> bool {
        if self.close_confirm.is_some() {
            return false;
        }
        let resume_block = self.editing_block.is_some();
        self.commit_block();
        if let Some(doc) = self.docs.iter().find(|doc| doc.dirty) {
            self.confirm(doc.id, PendingAction::Exit(intent), resume_block, tx);
            return false;
        }
        true
    }

    pub fn request_close_active(&mut self, tx: &mut Tx) {
        if self.close_confirm.is_some() {
            return;
        }
        let resume_block = self.editing_block.is_some();
        self.commit_block();
        let doc = self.doc();
        if doc.dirty {
            self.confirm(doc.id, PendingAction::CloseDocument, resume_block, tx);
        } else {
            self.remove_document(doc.id, tx, "已关闭");
        }
    }

    pub(super) fn request_workspace_action(&mut self, action: PendingAction, tx: &mut Tx) {
        if self.close_confirm.is_some() {
            return;
        }
        let resume_block = self.editing_block.is_some();
        self.commit_block();
        if let Some(doc) = self.docs.iter().find(|doc| doc.dirty) {
            self.confirm(doc.id, action, resume_block, tx);
        } else {
            self.finish_action(action, &[], tx);
        }
    }

    fn confirm(&mut self, doc_id: u32, action: PendingAction, resume_block: bool, tx: &mut Tx) {
        self.dismiss_transient_menus();
        self.close_confirm = Some(CloseConfirmation {
            doc_id,
            action,
            resume_block,
            error: None,
            discarded: Vec::new(),
        });
        tx.set_document_edited(true);
        tx.focus_when_shown("close-save", true);
    }

    pub fn cancel_close(&mut self, tx: &mut Tx) {
        if let Some(confirm) = self.close_confirm.take() {
            if matches!(confirm.action, PendingAction::Exit(ExitIntent::QuitApp)) {
                tx.cancel_quit();
            }
            tx.set_document_edited(self.doc().dirty);
            if confirm.resume_block {
                self.resume_live_selection(tx);
            }
            self.restore_input_focus(tx);
        }
    }

    pub fn save_and_close(&mut self, tx: &mut Tx) {
        let Some(confirm) = &self.close_confirm else {
            return;
        };
        let id = confirm.doc_id;
        let Some(doc) = self.docs.iter().find(|doc| doc.id == id) else {
            return;
        };
        if let Some(path) = doc.path.clone() {
            self.save_confirmed_document(id, path, tx);
            return;
        }

        // The prompt may be for a background tab. Save by id even if a
        // different tab was active when the native picker opened.
        let options = FileDialogOptions {
            title: "另存为".into(),
            file_name: Some(format!("{}.md", doc.title)),
            ..FileDialogOptions::default()
        }
        .filter("Markdown", &["md", "markdown", "txt"]);
        tx.save_file(options, move |s: &mut State, result, tx| match result {
            Ok(Some(path)) => s.save_confirmed_document(id, path, tx),
            Ok(None) => {} // Keep the confirmation open.
            Err(err) => s.confirm_error(id, format!("无法打开保存对话框：{err}")),
        });
    }

    fn confirm_error(&mut self, id: u32, error: String) {
        if let Some(confirm) = self.close_confirm.as_mut().filter(|c| c.doc_id == id) {
            self.status = error.clone();
            confirm.error = Some(error);
        }
    }

    pub(super) fn save_confirmed_document(&mut self, id: u32, path: PathBuf, tx: &mut Tx) {
        if !self.close_confirm.as_ref().is_some_and(|c| c.doc_id == id) {
            return;
        }
        if self.docs.iter().any(|doc| doc.id != id && doc.path.as_ref().is_some_and(|p| normalized_path_key(p) == normalized_path_key(&path))) {
            self.confirm_error(id, "保存失败：目标路径已被其他打开的文档使用".into());
            return;
        }
        let Some(doc) = self.docs.iter_mut().find(|doc| doc.id == id) else {
            return;
        };
        if let Err(err) = std::fs::write(&path, &doc.text.text) {
            self.confirm_error(id, format!("保存失败：{err}"));
            return;
        }
        doc.dirty = false;
        if doc.path.is_none() {
            doc.title = path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            doc.path = Some(path.clone());
            self.record_recent_file(&path);
            self.sync_title(tx);
            self.save_prefs();
        }
        if let Some(dir) = app_data_dir() {
            clear_draft_in(&dir, id);
        }
        self.advance_confirmation(false, tx);
    }

    pub fn discard_and_close(&mut self, tx: &mut Tx) {
        self.advance_confirmation(true, tx);
    }

    fn advance_confirmation(&mut self, discard: bool, tx: &mut Tx) {
        let Some(mut confirm) = self.close_confirm.take() else {
            return;
        };
        if matches!(confirm.action, PendingAction::CloseDocument) {
            let message = if discard {
                "已关闭（未保存修改已丢弃）"
            } else {
                "已保存并关闭"
            };
            self.remove_document(confirm.doc_id, tx, message);
            tx.set_document_edited(self.doc().dirty);
            return;
        }

        if discard {
            confirm.discarded.push(confirm.doc_id);
        }
        if let Some(doc) = self
            .docs
            .iter()
            .find(|d| d.dirty && !confirm.discarded.contains(&d.id))
        {
            confirm.doc_id = doc.id;
            confirm.error = None;
            self.close_confirm = Some(confirm);
            tx.focus_when_shown("close-save", true);
            return;
        }
        self.finish_action(confirm.action, &confirm.discarded, tx);
    }

    fn finish_action(&mut self, action: PendingAction, discarded: &[u32], tx: &mut Tx) {
        match action {
            PendingAction::Exit(intent) => {
                for doc in &mut self.docs {
                    if discarded.contains(&doc.id) {
                        doc.dirty = false;
                    }
                }
                match intent {
                    ExitIntent::CloseWindow => tx.close_window(),
                    ExitIntent::QuitApp => tx.quit(),
                }
            }
            PendingAction::OpenFolder(folder) => {
                if !self.open_folder_unchecked(folder, tx) {
                    return; // The old workspace and its drafts are still in use.
                }
            }
            PendingAction::CloseFolderWorkspace => self.close_folder_workspace_unchecked(tx),
            PendingAction::NewDocument | PendingAction::OpenPaths(_) => {
                // These actions keep the other tabs. Never leave discarded
                // edits in an open, apparently clean document.
                for &id in discarded {
                    self.remove_document(id, tx, "已关闭");
                }
                if let PendingAction::OpenPaths(paths) = action {
                    for path in paths {
                        self.open_path_unchecked(path, tx);
                    }
                } else {
                    self.new_doc_unchecked(tx);
                }
            }
            PendingAction::CloseDocument => {
                unreachable!("single-document close is handled separately")
            }
        }
        if let Some(dir) = app_data_dir() {
            for &id in discarded {
                clear_draft_in(&dir, id);
            }
        }
        tx.set_document_edited(self.doc().dirty);
    }
}

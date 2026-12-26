//! Shared source transaction for structural menu operations.
use super::*;

impl State {
    pub fn heading_at_caret(&self) -> Option<u8> {
        let (source, caret) = self.structural_source()?;
        let block = markdown_blocks(&source).into_iter().find(|r| r.start <= caret && caret <= r.end);
        let Some(range) = block else { return Some(0); };
        match block_kind(&source[range]) {
            BlockKind::Heading(level) => Some(level),
            BlockKind::Paragraph => Some(0),
            _ => None,
        }
    }

    /// Insert a genuinely editable blank paragraph on either side of the
    /// current Markdown block. Source mode preserves the same blank space.
    pub fn insert_adjacent_paragraph(&mut self, after: bool, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some(block) = markdown_blocks(&source).into_iter().find(|r| r.start <= caret && caret <= r.end) else { return false; };
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
        let position = if after { block.end } else { block.start };
        let separator = newline.repeat(2);
        let new_caret = if after { position + separator.len() } else { position };
        self.push_undo_checkpoint();
        self.commit_block();
        let doc = self.doc_mut();
        doc.text.text.insert_str(position, &separator);
        doc.text.set_selection(new_caret, new_caret);
        doc.dirty = true;
        if self.view_mode == ViewMode::Live {
            self.activate_empty_paragraph(new_caret, tx);
        } else { tx.focus_when_shown("source-editor", false); }
        self.observe_history();
        self.sync_title(tx);
        tx.set_document_edited(true);
        self.autosave_active_draft();
        self.status = "已插入段落".into();
        true
    }

    pub fn insert_alert(&mut self, kind: &'static str, tx: &mut Tx) -> bool {
        if self.read_only || !matches!(kind, "NOTE" | "TIP" | "IMPORTANT" | "WARNING" | "CAUTION") { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let range = markdown_blocks(&source).into_iter().find(|r| r.start <= caret && caret <= r.end).unwrap_or(caret..caret);
        let raw = &source[range.clone()];
        if !raw.is_empty() && block_kind(raw) != BlockKind::Paragraph { return false; }
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
        let body = if raw.is_empty() { "> ".to_owned() } else { raw.lines().map(|line| format!("> {line}")).collect::<Vec<_>>().join(newline) };
        let head = format!("> [!{kind}]{newline}");
        let replacement = format!("{head}{body}");
        let new_caret = range.start + head.len() + 2;
        self.apply_structural_edit(range, &replacement, new_caret, "已插入警告框", tx);
        true
    }

    pub fn insert_footnote(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        if crate::markdown::extensions::front_matter_range(&source).is_some_and(|r| caret < r.end) { return false; }
        let name = (1..).map(|n| n.to_string()).find(|name| !source.contains(&format!("[^{name}]"))).unwrap();
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
        let mut result = source.clone();
        result.insert_str(caret, &format!("[^{name}]"));
        if !result.ends_with(newline) { result.push_str(newline); }
        if !result.ends_with(&newline.repeat(2)) { result.push_str(newline); }
        result.push_str(&format!("[^{name}]: "));
        let edit_at = result.len();
        self.apply_structural_edit(0..source.len(), &result, edit_at, "已添加脚注", tx);
        true
    }

    pub fn insert_toc(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let at = markdown_blocks(&source).iter().find(|r| r.start <= caret && caret <= r.end).map_or(caret, |r| r.start);
        let at = at.max(crate::markdown::extensions::front_matter_range(&source).map_or(0, |r| r.end));
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
        let replacement = format!("[TOC]{newline}{newline}");
        self.apply_structural_edit(at..at, &replacement, at, "已插入内容目录", tx);
        true
    }

    pub fn insert_front_matter(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, _)) = self.structural_source() else { return false; };
        if let Some(range) = crate::markdown::extensions::front_matter_range(&source) {
            self.status = "文档已有 YAML Front Matter".into();
            if self.view_mode == ViewMode::Source {
                self.doc_mut().text.set_selection(range.start, range.end);
                tx.focus_when_shown("source-editor", false);
            }
            return false;
        }
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
        let replacement = format!("---{newline}title: {newline}---{newline}{newline}");
        self.apply_structural_edit(0..0, &replacement, 3 + newline.len() + 7, "已插入 YAML Front Matter", tx);
        true
    }

    /// Look at the active block's pending source in its enclosing document.
    pub(super) fn structural_source(&self) -> Option<(String, usize)> {
        let mut text = self.doc().text.text.clone();
        let caret = if let Some(range) = self.block_range.clone() {
            if self.active_block_is_rich() {
                let (source, _, focus) = crate::markdown::blocks::markdown_from_rich_edit_with_selection(&self.block_visual);
                let pos = range.start + focus.min(source.len());
                text.replace_range(range, &source);
                pos
            } else {
                let pos = range.start + self.block_edit.focus.min(self.block_edit.text.len());
                text.replace_range(range, &self.block_edit.text);
                pos
            }
        } else { self.doc().text.focus.min(text.len()) };
        Some((text, caret))
    }

    pub(super) fn apply_structural_edit(&mut self, range: Range<usize>, replacement: &str, caret: usize, status: &str, tx: &mut Tx) {
        let restore_block = self.editing_block.is_some() && self.view_mode == ViewMode::Live;
        self.push_undo_checkpoint();
        self.commit_block();
        let doc = self.doc_mut();
        doc.text.text.replace_range(range, replacement);
        doc.text.set_selection(caret, caret);
        doc.dirty = true;
        if restore_block {
            if let Some((index, range)) = self.blocks().into_iter().enumerate()
                .find(|(_, r)| r.start <= caret && caret <= r.end)
            {
                if self.activate_block(index) {
                    let local = caret - range.start;
                    if self.active_block_is_rich() {
                        // Convert the prefix using the same Markdown rich model.
                        // If a partial delimiter cannot round-trip, leave the
                        // normal end caret rather than splitting a character.
                        if let Some(prefix) = self.block_edit.text.get(..local).filter(|p| can_edit_as_rich(p)) {
                            let visible = markdown_to_rich_edit(prefix).text.len().min(self.block_visual.text.len());
                            if self.block_visual.text.is_char_boundary(visible) { self.block_visual.set_selection(visible, visible); }
                        }
                    } else {
                        self.block_edit.set_selection(local, local);
                    }
                    tx.focus_when_shown("block-editor", false);
                }
            }
        }
        self.observe_history();
        self.sync_title(tx);
        tx.set_document_edited(true);
        self.autosave_active_draft();
        if self.view_mode == ViewMode::Source { tx.focus_when_shown("source-editor", false); }
        self.status = status.into();
    }
}

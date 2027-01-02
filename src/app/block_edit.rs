use super::*;

impl State {
    /// Ranges of the document's top-level Markdown blocks.
    pub fn blocks(&self) -> Vec<Range<usize>> {
        let mut blocks = markdown_blocks(&self.doc().text.text);
        // A newly inserted blank paragraph has no parser block until typed
        // into. Keep its exact empty source range mounted during editing.
        if let (Some(index), Some(range)) = (self.editing_block, self.block_range.clone()) {
            if range.is_empty() && index <= blocks.len() { blocks.insert(index, range); }
        }
        blocks
    }

    /// Start inline editing of top-level block `idx`. Any previously edited
    /// block is committed first. The rest of the document stays rendered.
    pub fn begin_block(&mut self, idx: usize) -> bool {
        if self.read_only { return false; }
        if self.editing_block == Some(idx) {
            return false;
        }
        self.commit_block();
        self.clear_preview_selection();
        self.close_find();
        if !self.activate_block(idx) { return false; }
        // Entering another block changes selection, not document history.
        self.writing_doc = None;
        self.observe_history();
        true
    }

    /// Activate a block without clearing edit history. Structural menu
    /// commands use this to keep the caret in the updated live block.
    pub(super) fn activate_block(&mut self, idx: usize) -> bool {
        let blocks = markdown_blocks(&self.doc().text.text);
        let Some(range) = blocks.get(idx).cloned() else {
            return false;
        };
        let source = self.doc().text.text[range.clone()].to_string();
        let len = source.len();
        let mut edit = TextEdit::new(source);
        edit.anchor = len;
        edit.focus = len;
        self.block_edit = edit;
        self.block_visual = markdown_to_rich_edit(&self.block_edit.text);
        self.block_range = Some(range);
        self.editing_block = Some(idx);
        self.view_mode = ViewMode::Live;
        self.active_heading = None;
        self.status.clear();
        true
    }

    pub(super) fn activate_empty_paragraph(&mut self, at: usize, tx: &mut Tx) {
        let blocks = markdown_blocks(&self.doc().text.text);
        let index = blocks.iter().take_while(|r| r.end < at).count();
        self.block_edit = TextEdit::new("");
        self.block_visual = TextEdit::new("").rich();
        self.editing_block = Some(index);
        self.block_range = Some(at..at);
        self.blank_column = 0;
        self.view_mode = ViewMode::Live;
        self.writing_doc = None;
        tx.focus_when_shown("block-editor", false);
    }

    pub fn start_block(&mut self, idx: usize, tx: &mut Tx) {
        if self.begin_block(idx) {
            tx.focus_when_shown("block-editor", false);
            if self.typewriter_mode { tx.scroll_center_in("live-scroll", "block-editor"); }
        }
    }

    /// Saving flushes pending Markdown but is not an instruction to stop
    /// typing. Reparse in case the edit changed the block boundaries.
    pub(super) fn commit_for_save(&mut self, tx: &mut Tx) {
        if self.editing_block.is_some() {
            self.commit_block();
            self.resume_live_selection(tx);
            self.observe_history();
        } else {
            self.restore_input_focus(tx);
        }
    }

    /// Remount the block containing the document selection after a command
    /// that had to commit and reparse it. Keep both ends of a reversed range.
    pub(super) fn resume_live_selection(&mut self, tx: &mut Tx) {
        if self.view_mode != ViewMode::Live || self.read_only || self.editing_block.is_some() {
            return;
        }
        let (a, b) = (self.doc().text.anchor, self.doc().text.focus);
        if self.uses_writing_field() && !self.doc().text.text.is_empty() {
            self.writing_doc = Some(self.doc().id);
            tx.focus_when_shown("writing-editor", false);
            return;
        }
        let Some((idx, range)) = self.blocks().into_iter().enumerate()
            .find(|(_, r)| r.start <= a.min(b) && a.max(b) <= r.end)
        else {
            if a != b {
                self.focus_page(a, b, tx);
            } else if self.doc().text.text.get(..a).is_some()
                && !self.doc().text.text.is_empty()
            {
                self.activate_empty_paragraph(a, tx);
            } else {
                self.focus_empty_page(tx);
            }
            return;
        };
        if self.activate_block(idx) {
            self.writing_doc = None;
            let (a, b) = (a - range.start, b - range.start);
            if self.active_block_is_rich() {
                crate::markdown::blocks::select_rich_source_range(&mut self.block_visual, a, b);
            } else {
                self.block_edit.set_selection(a, b);
            }
            tx.focus_when_shown("block-editor", false);
        }
    }

    /// Whether the active block can safely use the visual rich-text editor.
    /// Unsupported Markdown must stay in the source editor so links, math and
    /// comments are never silently discarded during a commit.
    pub fn active_block_is_rich(&self) -> bool {
        let (Some(_), Some(range)) = (self.editing_block, self.block_range.as_ref()) else {
            return false;
        };
        let Some(source) = self.doc().text.text.get(range.clone()) else {
            return false;
        };
        block_kind(source) == BlockKind::Paragraph
            && self.block_edit.text == source
            && (!self.markdown_highlight || crate::markdown::highlight::spans(source).is_empty())
            && can_edit_as_rich(source)
            && markdown_from_rich_edit(&markdown_to_rich_edit(source)) == source
    }

    pub fn jump_document_edge(&mut self, end: bool, tx: &mut Tx) -> bool {
        if self.view_mode != ViewMode::Live || self.writing_doc == Some(self.doc().id) { return false; }
        self.commit_block();
        let at = if end { self.doc().text.text.len() } else { 0 };
        self.doc_mut().text.set_selection(at, at);
        if end { tx.scroll_to_bottom_instant("live-scroll"); }
        else { tx.scroll_to_instant("live-scroll", 0.0, 0.0); }
        true
    }

    pub fn jump_to_document_selection(&mut self, tx: &mut Tx) -> bool {
        if self.view_mode != ViewMode::Live || self.writing_doc == Some(self.doc().id) { return false; }
        if self.editing_block.is_some() {
            tx.scroll_center_in("live-scroll", "block-editor");
            return true;
        }
        let at = self.doc().text.focus;
        let Some(index) = self.blocks().iter().position(|r| r.start <= at && at <= r.end) else { return false; };
        let range = self.blocks()[index].clone();
        let key = self.outline().iter().position(|entry| entry.offset == range.start)
            .map(|heading| format!("heading-{heading}")).unwrap_or_else(|| format!("edit-block-{index}"));
        tx.scroll_center_in("live-scroll", key);
        true
    }

    /// Enter in a live paragraph splits the visible text and its semantic
    /// marks into two independently serializable Markdown paragraphs.
    pub fn split_live_paragraph(&mut self, tx: &mut Tx) -> bool {
        if self.read_only || self.view_mode != ViewMode::Live { return false; }
        if self.uses_writing_field() {
            if self.doc().text.preedit().is_some() { return false; }
            // Authored empty rows have no AST block. Keep the full input
            // mounted so every further Enter advances the actual caret.
            if self.doc().text.text.is_empty() || self.doc().text.text.contains('\n') {
                let newline = if self.doc().text.text.contains("\r\n") { "\r\n" } else { "\n" };
                self.writing_doc = Some(self.doc().id);
                self.push_undo_checkpoint();
                self.doc_mut().text.insert(newline);
                self.doc_mut().dirty = true;
                self.observe_history();
                self.autosave_active_draft();
                self.sync_title(tx);
                tx.set_document_edited(true);
                return true;
            }
            let range = self.selection_range();
            if let Some((index, block)) = self.blocks().into_iter().enumerate().find(|(_, block)| block.start <= range.start && range.end <= block.end) {
                let source = &self.doc().text.text[block.clone()];
                if block_kind(source) != BlockKind::Paragraph || !can_edit_as_rich(source) || markdown_to_rich_edit(source).text != source { return false; }
                let (anchor, focus) = (self.doc().text.anchor - block.start, self.doc().text.focus - block.start);
                self.start_block(index, tx);
                self.block_visual.set_selection(anchor, focus);
            } else { return false; }
        }
        if !self.active_block_is_rich() || self.block_visual.preedit().is_some() { return false; }
        let Some(range) = self.block_range.clone() else { return false; };
        let edit = &self.block_visual;
        let (a, b) = edit.range();
        let fragment = |start: usize, end: usize| {
            let text = &edit.text[start..end];
            // Keep formatting delimiters inside whitespace boundaries so the
            // newly created paragraphs parse as independent inline spans.
            let marks = edit.marks().iter().filter_map(|mark| {
                let lo = mark.start.max(start);
                let hi = mark.end.min(end);
                if lo >= hi { return None; }
                let part = &edit.text[lo..hi];
                let lo = lo + part.len() - part.trim_start().len();
                let hi = hi - (part.len() - part.trim_end().len());
                (lo < hi).then(|| rune::MarkRange::new(lo - start..hi - start, mark.mark.clone()))
            }).collect();
            markdown_from_rich_edit(&TextEdit::from_parts(text.to_owned(), marks, Vec::new()))
        };
        let left = fragment(0, a);
        let right = fragment(b, edit.text.len());
        let newline = if self.doc().text.text.contains("\r\n") { "\r\n" } else { "\n" };
        // A blank source row already has a separator on either side.
        let separator = newline.repeat(if range.is_empty() && edit.text.is_empty() { 1 } else { 2 });
        let right_at = range.start + left.len() + separator.len();
        let replacement = format!("{left}{separator}{right}");
        self.push_undo_checkpoint();
        self.doc_mut().text.text.replace_range(range, &replacement);
        self.doc_mut().text.set_selection(right_at, right_at);
        self.doc_mut().dirty = true;
        self.editing_block = None;
        self.block_range = None;
        if right.is_empty() && self.uses_writing_field() {
            self.writing_doc = Some(self.doc().id);
            tx.focus_when_shown("writing-editor", false);
        } else if right.is_empty() {
            self.activate_empty_paragraph(right_at, tx);
        } else if let Some(index) = self.blocks().iter().position(|r| r.start == right_at) {
            self.activate_block(index);
            self.block_visual.set_selection(0, 0);
            self.block_edit.set_selection(0, 0);
            tx.focus_when_shown("block-editor", false);
        }
        self.observe_history();
        self.autosave_active_draft();
        self.sync_title(tx);
        tx.set_document_edited(true);
        true
    }

    /// Shift+Enter creates a Markdown hard line break inside the current
    /// paragraph, unlike Enter which starts a new paragraph.
    pub fn insert_live_line_break(&mut self, tx: &mut Tx) -> bool {
        if self.read_only || self.view_mode != ViewMode::Live { return false; }
        let rich = self.active_block_is_rich();
        let writing = self.editing_block.is_none() && (self.writing_doc == Some(self.doc().id) || self.doc().text.text.is_empty());
        if !rich && !writing { return false; }
        if (rich && self.block_visual.preedit().is_some()) || (writing && self.doc().text.preedit().is_some()) { return false; }
        self.push_undo_checkpoint();
        let newline = if self.doc().text.text.contains("\r\n") { "  \r\n" } else { "  \n" };
        let edit = if rich { &mut self.block_visual } else { &mut self.doc_mut().text };
        edit.insert(newline);
        if writing { self.doc_mut().dirty = true; self.writing_doc = Some(self.doc().id); }
        self.observe_history();
        self.autosave_active_draft();
        self.sync_title(tx);
        tx.set_document_edited(true);
        true
    }

    /// Write the active block editor's text back into the document. Returns
    /// whether the document changed. The document caret/selection is mapped
    /// to the committed text so a following format command acts on it.
    pub fn commit_block(&mut self) -> bool {
        let (Some(_), Some(range)) = (self.editing_block, self.block_range.clone()) else {
            return false;
        };
        // The same eligibility check must drive rendering and commit. A raw
        // block can contain unsupported syntax that cannot round-trip as rich text.
        let visual_selection = self.active_block_is_rich();
        let (new, selection) = if visual_selection {
            let (source, anchor, focus) =
                crate::markdown::blocks::markdown_from_rich_edit_with_selection(&self.block_visual);
            (source, (anchor, focus))
        } else {
            (self.block_edit.text.clone(), (self.block_edit.anchor, self.block_edit.focus))
        };
        let new_len = new.len();
        let anchor = range.start + selection.0.min(new_len);
        let focus = range.start + selection.1.min(new_len);
        let old = self.doc().text.text.get(range.clone()).map(str::to_string);
        let changed = old.as_deref() != Some(new.as_str());
        if changed {
            let doc = self.doc_mut();
            doc.text.text.replace_range(range, &new);
            doc.dirty = true;
        }
        let doc = self.doc_mut();
        let len = doc.text.text.len();
        doc.text.anchor = anchor.min(len);
        doc.text.focus = focus.min(len);
        self.editing_block = None;
        self.block_range = None;
        self.block_visual = TextEdit::new("").rich();
        self.autosave_active_draft();
        changed
    }

    pub fn finish_block(&mut self, tx: &mut Tx) {
        if self.editing_block.is_none() {
            return;
        }
        let changed = self.commit_block();
        if changed {
            self.record_history_change();
        }
        self.status.clear();
        self.sync_title(tx);
        let dirty = self.doc().dirty;
        tx.set_document_edited(dirty);
    }

    #[cfg(test)]
    pub fn cancel_block(&mut self) {
        if self.editing_block.is_some() {
            self.editing_block = None;
            self.block_range = None;
            self.block_visual = TextEdit::new("").rich();
            self.status = "已退出当前块编辑（未保留本轮修改）".into();
            self.autosave_active_draft();
        }
    }

    /// Resolve the rendered leaf with Rune's shaped, scrolled text layout.
    pub fn enter_live_edit_at(&mut self, x: f32, y: f32, tx: &mut Tx) {
        tx.text_at_in("typora-markdown", x, y, true, move |s: &mut State, hit, tx| {
            let Some(hit) = hit else { return; };
            let Some(index) = s.rendered_block_index(hit.path()) else { return; };
            let [left, top, width, height] = hit.rect();
            if (top..top + height).contains(&y) {
                if (left..left + width).contains(&x) {
                    s.activate_rendered_range(index, hit.offset(), hit.offset(), tx);
                }
                return;
            }
            // The normal inter-paragraph margin has no text node. Resolve it
            // to an actual blank line only, never to page padding or a glyph
            // somewhere else in the nearest block.
            let next = if y < top { index } else { index + 1 };
            if next == 0 { return; }
            let blocks = s.blocks();
            let Some(pair) = blocks.get(next - 1..=next) else { return; };
            let start = pair[0].end;
            let gap = &s.doc().text.text[start..pair[1].start];
            if let Some(first) = gap.find('\n') && gap[first + 1..].contains('\n') {
                s.edit_blank_line(start + first + 1, tx);
            }
        });
    }

    pub fn edit_rendered_block_at(&mut self, index: usize, x: f32, y: f32, tx: &mut Tx) {
        tx.text_at_in(format!("block-md-{index}"), x, y, false, move |s: &mut State, hit, tx| {
            if let Some(hit) = hit {
                s.activate_rendered_range(index, hit.offset(), hit.offset(), tx);
            }
        });
    }

    pub(super) fn rendered_block_index(&self, path: &str) -> Option<usize> {
        if let Some((_, suffix)) = path.split_once("/block-md-") {
            return suffix.split('/').next()?.parse().ok();
        }
        let key = path.split_once("/typora-markdown/")?.1.split('/').next()?;
        if let Some(idx) = key.strip_prefix("edit-block-") {
            return idx.parse().ok();
        }
        let index = key.strip_prefix("heading-")?.parse::<usize>().ok()?;
        let offset = self.outline().get(index)?.offset;
        self.blocks().iter().position(|r| r.start == offset)
    }

    /// Resolve shape offsets against the original node. The previous editor
    /// may create or remove blocks on commit, so carry a byte position across
    /// the reparse instead of reusing the old ordinal.
    fn activate_rendered_range(&mut self, index: usize, anchor: usize, focus: usize, tx: &mut Tx) {
        if self.read_only || self.has_blocking_overlay() || self.view_mode != ViewMode::Live { return; }
        let Some(target) = self.blocks().get(index).cloned() else { return; };
        let mut start = target.start;
        if let Some(active) = self.block_range.clone() {
            let before = self.doc().text.text.len();
            self.commit_block();
            if start > active.start {
                start = self.doc().text.text.len().saturating_sub(before - start);
            }
        }
        let Some((idx, range)) = self.blocks().into_iter().enumerate()
            .find(|(_, r)| r.start <= start && start <= r.end) else { return; };
        let source = self.doc().text.text[range.clone()].to_owned();
        self.start_block(idx, tx);
        if self.editing_block != Some(idx) { return; }
        let base = start - range.start;
        if self.active_block_is_rich() {
            let text = &self.block_visual.text;
            let position = |byte: usize| text.floor_char_boundary((base + byte).min(text.len()));
            self.block_visual.set_selection(position(anchor), position(focus));
        } else {
            // A single visible leaf maps unambiguously to source. For complex
            // tables and lists retain the original editor's safe fallback.
            let rendered = rune_kit::markdown::Rendered::new_with_transform(
                &source, self.markdown_dialect(),
                &crate::markdown::extensions::transform_with_highlight(&source, range.start == 0, self.markdown_highlight),
            );
            let texts: Vec<_> = rendered.texts().collect();
            if let [visible] = texts.as_slice() {
                let position = |byte: usize| {
                    let byte = visible.floor_char_boundary((base + byte).min(visible.len()));
                    if byte == 0 {
                        rendered.source_ranges(&source, 0, 0..visible.len()).first().map_or(0, |r| r.start)
                    } else {
                        rendered.source_ranges(&source, 0, 0..byte).last().map_or(source.len(), |r| r.end)
                    }
                };
                self.block_edit.set_selection(position(anchor), position(focus));
            }
        }
        self.observe_history();
    }

    pub(super) fn activate_drag_selection(&mut self, selection: &rune::TextSelection, tx: &mut Tx) -> bool {
        if self.read_only || self.has_blocking_overlay() || self.find_bar_open { return false; }
        let mut nodes = selection.texts().iter().filter(|n| n.is_selected());
        let Some(node) = nodes.next() else { return false; };
        let Some(index) = self.rendered_block_index(node.path()) else { return false; };
        let Some(range) = self.blocks().get(index).cloned() else { return false; };
        let raw = &self.doc().text.text[range];
        if block_kind(raw) != BlockKind::Paragraph || !can_edit_as_rich(raw) { return false; }
        let edit = markdown_to_rich_edit(raw);
        if edit.text.len() != node.len() || edit.text.get(node.range()) != Some(node.text()) {
            return false;
        }
        if let Some(last) = nodes.next_back() {
            // A range across paragraphs belongs to the document. Project
            // both endpoints independently, never search repeated words.
            if self.editing_block.is_some() { return false; }
            let Some(last_idx) = self.rendered_block_index(last.path()) else { return false; };
            let blocks = self.blocks();
            let Some(tail) = blocks.get(last_idx) else { return false; };
            let last_raw = &self.doc().text.text[tail.clone()];
            if last_idx <= index || block_kind(last_raw) != BlockKind::Paragraph
                || !can_edit_as_rich(last_raw) { return false; }
            let mut end_edit = markdown_to_rich_edit(last_raw);
            if end_edit.text.len() != last.len() || end_edit.text.get(last.range()) != Some(last.text()) {
                return false;
            }
            let mut start_edit = edit;
            start_edit.set_selection(node.range().start, node.range().end);
            end_edit.set_selection(last.range().start, last.range().end);
            let project = crate::markdown::blocks::markdown_from_rich_edit_with_selection;
            let start = blocks[index].start + if node.range().start == 0 { 0 } else { project(&start_edit).1 };
            let end = if last.range().end == last.len() { tail.end } else { tail.start + project(&end_edit).2 };
            let (a, b) = if selection.backward() { (end, start) } else { (start, end) };
            self.focus_page(a, b, tx);
            return true;
        }
        let r = node.range();
        let (a, b) = if selection.backward() { (r.end, r.start) } else { (r.start, r.end) };
        self.activate_rendered_range(index, a, b, tx);
        true
    }
}

impl State {
    /// Optional bracket/quote pairing in the active input. Code-point
    /// boundaries, selection direction, rich marks and IME composition are
    /// preserved. The standard input path handles all other keystrokes.
    pub fn auto_pair_key(&mut self, ev: &rune::KeyEvent, tx: &mut Tx) -> bool {
        use rune::Key;
        if (!self.auto_pair && !self.auto_pair_markdown) || self.read_only { return false; }
        let rich = self.active_block_is_rich();
        let block = self.editing_block.is_some();
        let edit = if rich { &self.block_visual } else if block { &self.block_edit } else { &self.doc().text };
        if edit.preedit().is_some() || edit.carets().len() != 1 { return false; }
        let (a, b) = edit.range();
        if self.auto_pair_markdown && self.markdown_highlight && a != b && matches!(&ev.key, Key::Text(value) if value == "=") {
            return self.apply_format(FormatAction::Highlight, tx);
        }
        let before = edit.text[..a].chars().next_back();
        let after = edit.text[b..].chars().next();
        let normal = self.auto_pair;
        let markdown = self.auto_pair_markdown;
        let left_run = |c| edit.text[..a].chars().rev().take_while(|ch| *ch == c).count();
        let right_run = |c| edit.text[b..].chars().take_while(|ch| *ch == c).count();
        let pair = |c| match c {
            '(' if normal => Some(')'), '[' if normal => Some(']'), '{' if normal => Some('}'),
            '\'' | '"' if normal => Some(c),
            '*' | '_' | '`' | '$' if markdown => Some(c),
            // A single tilde is only paired around a selection, since `~`
            // can begin a fence or a double-tilde strike marker.
            '~' if markdown && a != b => Some(c),
            _ => None,
        };
        enum PairAction { Remove(char, char), Skip(char), Wrap(char, char) }
        let action = match &ev.key {
            Key::Backspace if a == b && !ev.mods.shift && before.and_then(pair).is_some_and(|close| Some(close) == after) => PairAction::Remove(before.unwrap(), after.unwrap()),
            Key::Text(value) if value.chars().count() == 1 => {
                let c = value.chars().next().unwrap();
                let empty_markdown_pair = markdown && a == b && before == Some(c) && after == Some(c) && matches!(c, '*' | '_' | '`' | '$')
                    && left_run(c) == right_run(c) && left_run(c) < if c == '`' { 3 } else { 2 }
                    && edit.text[..a-left_run(c)].chars().next_back().is_none_or(|ch| ch.is_whitespace() || matches!(ch, '(' | '[' | '{'));
                if empty_markdown_pair {
                    PairAction::Wrap(c, c)
                } else if a == b && after == Some(c) && (normal && matches!(c, ')' | ']' | '}' | '\'' | '"') || markdown && matches!(c, '*' | '_' | '`' | '$')) {
                    PairAction::Skip(c)
                } else if let Some(close) = pair(c) {
                    // Apostrophes in words and smart-quote conversion belong to
                    // the regular input handler, not raw ASCII auto-pairing.
                    if a == b && (matches!(c, '\'' | '"') && (self.smart_quotes && (rich || !block && self.view_mode == ViewMode::Live) || before.is_some_and(char::is_alphanumeric)) || after.is_some_and(char::is_alphanumeric)) { return false; }
                    PairAction::Wrap(c, close)
                } else { return false; }
            }
            _ => return false,
        };
        if let PairAction::Skip(close) = action {
            let edit = if rich { &mut self.block_visual } else if block { &mut self.block_edit } else { &mut self.doc_mut().text };
            edit.set_selection(b + close.len_utf8(), b + close.len_utf8());
            return true;
        }
        if rich && a != b && let PairAction::Wrap(open, _) = action {
            let mark = match open { '*' | '_' => Some(rune::Mark::Italic), '`' => Some(rune::Mark::Code), _ => None };
            if let Some(mark) = mark {
                self.push_undo_checkpoint();
                self.block_visual.toggle_mark(mark);
                self.observe_history();
                self.autosave_active_draft();
                tx.set_document_edited(true);
                return true;
            }
        }
        self.push_undo_checkpoint();
        let edit = if rich { &mut self.block_visual } else if block { &mut self.block_edit } else { &mut self.doc_mut().text };
        if let PairAction::Remove(open, close) = action {
            edit.set_selection(a - open.len_utf8(), b + close.len_utf8());
            edit.insert("");
        } else if let PairAction::Wrap(open, close) = action {
            let reversed = edit.anchor > edit.focus;
            // Insert on either side instead of replacing the selection, so
            // marks within selected rich text survive the wrapping operation.
            edit.set_selection(b, b);
            edit.insert(&close.to_string());
            edit.set_selection(a, a);
            edit.insert(&open.to_string());
            let start = a + open.len_utf8();
            let end = b + open.len_utf8();
            if reversed { edit.set_selection(end, start); } else { edit.set_selection(start, end); }
        }
        if !block {
            self.doc_mut().dirty = true;
            if self.view_mode == ViewMode::Live { self.writing_doc = Some(self.doc().id); }
        }
        self.observe_history();
        self.autosave_active_draft();
        self.sync_title(tx);
        tx.set_document_edited(true);
        true
    }
}

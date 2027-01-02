use super::*;
use rune::Mark;

impl State {
    pub(crate) fn selection_range(&self) -> Range<usize> {
        let doc = self.doc();
        let len = doc.text.text.len();
        let a = doc.text.anchor.min(len);
        let b = doc.text.focus.min(len);
        if a <= b { a..b } else { b..a }
    }

    fn format_selection_range(&self) -> Range<usize> {
        let range = self.selection_range();
        if range.start != range.end {
            return range;
        }
        Self::word_range(&self.doc().text.text, range)
    }

    /// Expand a collapsed selection in the same coordinate space as its text.
    pub(super) fn word_range(text: &str, range: Range<usize>) -> Range<usize> {
        if !range.is_empty() || text.get(range.clone()).is_none() {
            return range;
        }
        // Rune's segmentation covers combining marks, apostrophes and CJK
        // word boundaries. Keep the established behavior at a word's end.
        let at = range.start;
        // Keep contiguous Han characters selected as a phrase.
        let is_han = |ch: char| matches!(ch as u32, 0x3400..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x323AF);
        let mut left = at;
        let mut right = at;
        while let Some((index, ch)) = text[..left].char_indices().next_back() {
            if !is_han(ch) { break; }
            left = index;
        }
        while let Some(ch) = text[right..].chars().next() {
            if !is_han(ch) { break; }
            right += ch.len_utf8();
        }
        if left != right { return left..right; }
        let mut start = 0;
        let mut preceding = None;
        for end in rune::text::word_ends(text) {
            let is_word = text[start..end].chars().any(char::is_alphanumeric);
            if is_word && start <= at && at < end { return start..end; }
            if is_word && end == at { preceding = Some(start..end); }
            if start > at { break; }
            start = end;
        }
        preceding.unwrap_or(range)
    }

    /// Select the same recognized word that inline format commands target.
    pub fn select_current_word(&mut self) -> bool {
        let edit = if self.active_block_is_rich() {
            &mut self.block_visual
        } else if self.editing_block.is_some() {
            &mut self.block_edit
        } else {
            &mut self.doc_mut().text
        };
        let (a, b) = edit.range();
        let selected = Self::word_range(&edit.text, a..b);
        if selected.is_empty() { return false; }
        edit.set_selection(selected.start, selected.end);
        true
    }

    /// A pair of Markdown delimiters and the visible content they surround.
    /// Keeping both ranges lets every inline command operate on the same
    /// semantic span, whether the caret is inside the content or at its edge.
    pub(super) fn find_inline_span(
        text: &str,
        selection: Range<usize>,
        prefix: &str,
        suffix: &str,
    ) -> Option<InlineSpan> {
        if prefix == "==" && suffix == "==" {
            return crate::markdown::highlight::spans(text).into_iter().find_map(|span| {
                let full = span.open.start..span.close.end;
                let inside = span.body.start <= selection.start && selection.end <= span.body.end;
                let covers = selection.start <= full.start && full.end <= selection.end;
                let at_end = selection.start == full.end && selection.end == full.end;
                (inside || covers || at_end).then_some(InlineSpan { full, content: span.body })
            });
        }
        if prefix.is_empty() || suffix.is_empty() || selection.start > selection.end {
            return None;
        }
        let start_limit = selection.start.min(text.len());
        let end_limit = selection.end.min(text.len());
        let mut search_end = start_limit.saturating_add(prefix.len()).min(text.len());
        while search_end > 0 && !text.is_char_boundary(search_end) {
            search_end -= 1;
        }
        while let Some(prefix_start) = text[..search_end].rfind(prefix) {
            let content_start = prefix_start + prefix.len();
            let Some(suffix_rel) = text[content_start..].find(suffix) else {
                search_end = prefix_start;
                continue;
            };
            let suffix_start = content_start + suffix_rel;
            let full_end = suffix_start + suffix.len();
            if !text.is_char_boundary(prefix_start)
                || !text.is_char_boundary(content_start)
                || !text.is_char_boundary(suffix_start)
                || !text.is_char_boundary(full_end)
                || !text.is_char_boundary(start_limit)
                || !text.is_char_boundary(end_limit)
            {
                search_end = prefix_start;
                continue;
            }
            if prefix == "<!-- " && suffix == " -->" && text[..prefix_start].ends_with("<!--") {
                search_end = prefix_start;
                continue;
            }
            // Do not interpret one star/backtick from a longer delimiter run
            // as a separate inline span. For example, `**word**` is bold, not
            // an italic span beginning at its second star.
            if Self::delimiter_is_embedded(text, prefix_start, prefix)
                || Self::delimiter_is_embedded(text, suffix_start, suffix)
            {
                search_end = prefix_start;
                continue;
            }
            let selection_covers_span = start_limit <= prefix_start && end_limit >= full_end;
            let inside_content = start_limit >= content_start && end_limit <= suffix_start;
            let at_span_end = start_limit == full_end && end_limit == full_end;
            if selection_covers_span || inside_content || at_span_end {
                return Some(InlineSpan {
                    full: prefix_start..full_end,
                    content: content_start..suffix_start,
                });
            }
            search_end = prefix_start;
        }
        None
    }

    fn delimiter_is_embedded(text: &str, start: usize, delimiter: &str) -> bool {
        if delimiter.len() != 1 {
            return false;
        }
        let marker = delimiter.as_bytes()[0];
        let bytes = text.as_bytes();
        (start > 0 && bytes[start - 1] == marker)
            || (start + delimiter.len() < bytes.len()
                && bytes[start + delimiter.len()] == marker)
    }

    /// Return the visible span around a caret, including one existing pair of
    /// inline markers. This is shared by every inline format command so a
    /// second Ctrl+I/B/etc. toggles the same phrase instead of an adjacent byte.
    fn inline_span_at_caret(&self, prefix: &str, suffix: &str) -> Option<InlineSpan> {
        Self::find_inline_span(
            &self.doc().text.text,
            self.selection_range(),
            prefix,
            suffix,
        )
    }

    #[cfg(test)]
    pub(crate) fn select(&mut self, anchor: usize, focus: usize) {
        let len = self.doc().text.text.len();
        let doc = self.doc_mut();
        doc.text.anchor = anchor.min(len);
        doc.text.focus = focus.min(len);
    }

    /// Edit the link URL separately from the visible label; cancelling never
    /// mutates either the Markdown buffer or its undo history.
    pub fn begin_rich_link(&mut self, tx: &mut Tx) -> bool {
        if self.read_only || !self.active_block_is_rich() { return false; }
        let Some(block) = self.editing_block else { return false; };
        let edit = &self.block_visual;
        let (start, end) = edit.range();
        let existing = edit.marks().iter().find(|m| matches!(m.mark, Mark::Link(_)) && m.start <= start && end <= m.end);
        let (range, url) = if let Some(mark) = existing {
            (mark.start..mark.end, mark.mark.link_url().unwrap_or("").to_owned())
        } else {
            (Self::word_range(&edit.text, start..end), String::new())
        };
        let mut url = TextEdit::new(if url.is_empty() { "https://" } else { &url });
        url.set_selection(0, url.text.len());
        self.link_dialog = Some(RichLinkDialog { url, error: None, range, doc_id: self.doc().id, block });
        tx.focus_when_shown("link-url", true);
        true
    }

    pub fn cancel_rich_link(&mut self, tx: &mut Tx) {
        self.link_dialog = None;
        tx.focus_when_shown("block-editor", false);
    }

    pub fn confirm_rich_link(&mut self, tx: &mut Tx) {
        let Some(dialog) = self.link_dialog.as_ref() else { return; };
        let url = dialog.url.text.trim().to_owned();
        if !crate::markdown::blocks::valid_rich_link(&url) || matches!(url.as_str(), "https://" | "http://") {
            self.link_dialog.as_mut().unwrap().error = Some("请输入有效的链接地址（不含空格或控制字符）".into());
            return;
        }
        if self.doc().id != dialog.doc_id || self.editing_block != Some(dialog.block) || !self.active_block_is_rich() {
            self.cancel_rich_link(tx); return;
        }
        let range = dialog.range.clone();
        self.link_dialog = None;
        if self.block_visual.text.get(range.clone()).is_none() { return; }
        self.push_undo_checkpoint();
        self.block_visual.set_selection(range.start, range.end);
        if range.is_empty() {
            self.block_visual.insert(&url);
            self.block_visual.set_selection(range.start, range.start + url.len());
        }
        self.block_visual.set_link(None);
        self.block_visual.set_link(Some(&url));
        self.observe_history();
        self.autosave_active_draft();
        tx.set_document_edited(true);
        tx.focus_when_shown("block-editor", false);
        self.status = "已设置超链接".into();
    }

    /// Apply formatting in place, retaining the current editor and view mode.
    pub fn apply_format(&mut self, action: FormatAction, tx: &mut Tx) -> bool {
        if self.read_only || matches!(action, FormatAction::Highlight) && !self.markdown_highlight { return false; }
        if self.uses_writing_field() && self.doc().text.text.is_empty()
            && matches!(action, FormatAction::Italic | FormatAction::Bold | FormatAction::Underline
                | FormatAction::Strikethrough | FormatAction::InlineCode)
        {
            self.activate_empty_paragraph(0, tx);
            self.observe_history();
        }
        // For a continuous page keep one caret and one document across all
        // lines. The field paints emphasis without losing source positions.
        if self.view_mode == ViewMode::Live && self.editing_block.is_none()
            && self.writing_doc == Some(self.doc().id) && self.doc().text.text.contains('\n')
            && matches!(action, FormatAction::Italic | FormatAction::Bold)
        {
            return self.toggle_page_emphasis(action, tx);
        }
        // A single typed paragraph can be promoted to the rich editor.
        if self.view_mode == ViewMode::Live && self.editing_block.is_none()
            && self.writing_doc == Some(self.doc().id)
            && matches!(action, FormatAction::Bold | FormatAction::Italic | FormatAction::Underline | FormatAction::Strikethrough | FormatAction::InlineCode | FormatAction::Link | FormatAction::ClearFormat)
        {
            let selection = self.selection_range();
            let bounds = self.blocks();
            if let Some((idx, block)) = bounds.into_iter().enumerate().find(|(_, r)| r.start <= selection.start && selection.end <= r.end) {
                let source = &self.doc().text.text[block.clone()];
                if block_kind(source) == BlockKind::Paragraph && can_edit_as_rich(source) && markdown_to_rich_edit(source).text == source {
                    let (anchor, focus) = (self.doc().text.anchor - block.start, self.doc().text.focus - block.start);
                    self.start_block(idx, tx);
                    self.block_visual.set_selection(anchor, focus);
                    self.observe_history();
                }
            }
        }
        if matches!(action, FormatAction::Link) && self.active_block_is_rich() { return self.begin_rich_link(tx); }
        let editing_before = self.editing_block.is_some();
        let undo_depth = self.undo_stack.len();
        let redo_before = self.redo_stack.clone();
        let observed_before = self.undo_observed.clone();
        self.push_undo_checkpoint();
        if self.active_block_is_rich() {
            if matches!(action, FormatAction::ClearFormat) {
                let edit = &mut self.block_visual;
                let (a, b) = edit.range();
                if a == b {
                    let range = Self::word_range(&edit.text, a..b);
                    if !range.is_empty() {
                        edit.set_selection(range.start, range.end);
                    }
                }
                let (a, b) = edit.range();
                let marks: Vec<Mark> = if a == b {
                    edit.active_marks()
                } else {
                    edit.marks().iter()
                        .filter(|m| m.start < b && a < m.end)
                        .map(|m| m.mark.clone())
                        .collect()
                };
                let changed = !marks.is_empty();
                for mark in marks {
                    edit.remove_mark(&mark);
                }
                self.status = if changed { action.label().into() } else { "当前选区没有格式".into() };
                self.settle_format_history(undo_depth, redo_before, observed_before, changed);
                return changed;
            }
            let mark = match action {
                FormatAction::Bold => Some(Mark::Bold),
                FormatAction::Italic => Some(Mark::Italic),
                FormatAction::Underline => Some(Mark::Underline),
                FormatAction::Strikethrough => Some(Mark::Strike),
                FormatAction::InlineCode => Some(Mark::Code),
                _ => None,
            };
            if let Some(mark) = mark {
                let edit = &mut self.block_visual;
                let (a, b) = edit.range();
                let mut implicit_word = false;
                if a == b {
                    let range = edit.marks().iter()
                        .find(|m| m.mark == mark && m.start <= a && a <= m.end)
                        .map(|m| m.start..m.end)
                        .unwrap_or_else(|| Self::word_range(&edit.text, a..b));
                    if !range.is_empty() {
                        edit.set_selection(range.start, range.end);
                        implicit_word = true;
                    }
                }
                edit.toggle_mark(mark);
                // Word expansion is a temporary formatting target. Enter or
                // the next IME commit must not replace that word.
                if implicit_word { edit.set_selection(a, a); }
                self.status = action.label().into();
                self.settle_format_history(undo_depth, redo_before, observed_before, true);
                return true;
            }
            // Commands not represented by Rune marks must first preserve the
            // current visual buffer, including its mapped selection.
            self.commit_block();
        }
        // Structure-aware commands that can be applied without leaving the
        // active block: headings on a paragraph/heading, and line prefixes on a
        // plain paragraph. They edit the block editor's raw Markdown in place.
        if let Some(idx) = self.editing_block {
            let kind = self
                .blocks()
                .get(idx)
                .map(|range| block_kind(&self.doc().text.text[range.clone()]));
            let structure = match (action, kind) {
                (
                    FormatAction::Heading(level),
                    Some(BlockKind::Paragraph | BlockKind::Heading(_)),
                ) => Some(self.apply_block_heading(level.clamp(1, 6))),
                (FormatAction::Paragraph, Some(BlockKind::Paragraph | BlockKind::Heading(_))) => Some(self.apply_block_heading(0)),
                (FormatAction::Quote, Some(BlockKind::Paragraph)) => {
                    Some(self.toggle_block_line_prefix("> "))
                }
                (FormatAction::BulletList, Some(BlockKind::Paragraph)) => {
                    Some(self.toggle_block_line_prefix("- "))
                }
                (FormatAction::NumberedList, Some(BlockKind::Paragraph)) => {
                    Some(self.toggle_block_line_prefix("1. "))
                }
                (FormatAction::TaskList, Some(BlockKind::Paragraph)) => {
                    Some(self.toggle_block_line_prefix("- [ ] "))
                }
                _ => None,
            };
            if let Some(changed) = structure {
                if changed {
                    self.status = format!("块内格式：{} · Ctrl+Enter 提交渲染", action.label());
                    tx.focus("block-editor", false);
                }
                self.settle_format_history(
                    undo_depth,
                    redo_before.clone(),
                    observed_before.clone(),
                    changed,
                );
                return changed;
            }
        }
        // While a block is being edited in place, inline formatting commands
        // wrap the raw Markdown selection inside that block editor and keep the
        // user there; Ctrl+Enter then commits and renders the formatted block.
        let inline_capable = self.editing_block.is_some_and(|idx| {
            self.blocks().get(idx).is_some_and(|range| {
                matches!(
                    block_kind(&self.doc().text.text[range.clone()]),
                    BlockKind::Paragraph
                )
            })
        });
        if inline_capable {
            let inline = match action {
                FormatAction::Bold => Some(self.wrap_block_selection("**", "**", "粗体文字", true)),
                FormatAction::Italic => Some(self.wrap_block_selection("*", "*", "斜体文字", true)),
                FormatAction::Underline => {
                    Some(self.wrap_block_selection("<u>", "</u>", "下划线文字", true))
                }
                FormatAction::Strikethrough => {
                    Some(self.wrap_block_selection("~~", "~~", "删除线文字", true))
                }
                FormatAction::InlineCode => {
                    Some(self.wrap_block_selection("`", "`", "行内代码", true))
                }
                FormatAction::InlineMath => Some(self.wrap_block_selection("$", "$", "公式", true)),
                FormatAction::Highlight => Some(self.wrap_block_selection("==", "==", "", true)),
                FormatAction::Comment => {
                    Some(self.wrap_block_selection("<!-- ", " -->", "注释", true))
                }
                FormatAction::Link => Some(self.insert_block_link()),
                _ => None,
            };
            if let Some(changed) = inline {
                if changed {
                    self.status = format!("块内格式：{} · Ctrl+Enter 提交渲染", action.label());
                    tx.focus("block-editor", false);
                }
                self.settle_format_history(
                    undo_depth,
                    redo_before.clone(),
                    observed_before.clone(),
                    changed,
                );
                return changed;
            }
        }
        if self.editing_block.is_some() {
            self.commit_block();
        }
        let changed = match action {
            FormatAction::Bold => self.wrap_selection("**", "**", "粗体文字", true),
            FormatAction::Italic => self.wrap_selection("*", "*", "斜体文字", true),
            FormatAction::Underline => self.wrap_selection("<u>", "</u>", "下划线文字", true),
            FormatAction::Strikethrough => self.wrap_selection("~~", "~~", "删除线文字", true),
            FormatAction::InlineCode => self.wrap_selection("`", "`", "行内代码", true),
            FormatAction::InlineMath => self.wrap_selection("$", "$", "公式", true),
            FormatAction::Highlight => self.wrap_selection("==", "==", "", true),
            FormatAction::Comment => self.wrap_selection("<!-- ", " -->", "注释", true),
            FormatAction::Link => self.insert_link(),
            FormatAction::Heading(level) => self.apply_heading(level.clamp(1, 6)),
            FormatAction::Paragraph => self.apply_heading(0),
            FormatAction::Quote => self.toggle_line_prefix("> "),
            FormatAction::BulletList => self.toggle_line_prefix("- "),
            FormatAction::NumberedList => self.toggle_line_prefix("1. "),
            FormatAction::TaskList => self.toggle_line_prefix("- [ ] "),
            FormatAction::CodeBlock => self.insert_code_block(),
            FormatAction::MathBlock => self.insert_math_block(),
            FormatAction::Table => self.insert_table(),
            FormatAction::HorizontalRule => self.insert_horizontal_rule(),
            FormatAction::ClearFormat => self.clear_format_selection(),
            FormatAction::IncreaseHeading => self.adjust_heading_level(true),
            FormatAction::DecreaseHeading => self.adjust_heading_level(false),
            FormatAction::TaskComplete => self.set_task_at_caret(true),
            FormatAction::TaskIncomplete => self.set_task_at_caret(false),
        };
        // A completed highlight stays rendered so the next command can
        // toggle the same source span without exposing its delimiters.
        let rendered_highlight = matches!(action, FormatAction::Highlight)
            && !self.selection_range().is_empty();
        if editing_before && self.editing_block.is_none() && !rendered_highlight {
            self.resume_live_selection(tx);
        }
        if changed {
            // Formatting in Live mode must stay in the visual editor. Source
            // mode remains explicit and keeps its source-editor focus.
            let source_mode = self.view_mode == ViewMode::Source;
            self.active_heading = None;
            self.status = action.label().into();
            self.doc_mut().dirty = true;
            self.sync_title(tx);
            tx.set_document_edited(true);
            self.autosave_active_draft();
            if source_mode {
                tx.focus("source-editor", false);
            }
        }
        self.settle_format_history(undo_depth, redo_before, observed_before, changed);
        changed
    }

    pub(crate) fn block_selection_range(&self) -> Range<usize> {
        let len = self.block_edit.text.len();
        let anchor = self.block_edit.anchor.min(len);
        let focus = self.block_edit.focus.min(len);
        if anchor <= focus {
            anchor..focus
        } else {
            focus..anchor
        }
    }

    /// Toggle/wrap Markdown markers on the active block editor's selection.
    /// Mirrors `wrap_selection` but leaves the document untouched until commit.
    pub(crate) fn wrap_block_selection(
        &mut self,
        prefix: &str,
        suffix: &str,
        _placeholder: &str,
        allow_unwrap: bool,
    ) -> bool {
        let mut range = self.block_selection_range();
        if self.block_edit.text.get(range.clone()).is_none() {
            return false;
        }
        let existing = Self::find_inline_span(&self.block_edit.text, range.clone(), prefix, suffix);
        if let Some(span) = existing.as_ref() {
            range = span.content.clone();
        }
        if range.is_empty() {
            range = Self::word_range(&self.block_edit.text, range);
        }
        let Range { start, end } = range;
        let text = self.block_edit.text.clone();
        let p = prefix.len();
        let s = suffix.len();
        if start == end {
            // A second toggle while the caret is inside an empty span removes
            // that span instead of stacking another pair of markers.
            if start >= p
                && let Some(span_end) = start.checked_add(s)
                && span_end <= text.len()
                && text.is_char_boundary(start - p)
                && text.is_char_boundary(span_end)
                && text[start - p..start] == *prefix
                && text[start..span_end] == *suffix
            {
                let mut new = String::with_capacity(text.len() - p - s);
                new.push_str(&text[..start - p]);
                new.push_str(&text[span_end..]);
                self.block_edit.text = new;
                self.block_edit.anchor = start - p;
                self.block_edit.focus = start - p;
                return true;
            }
            // An empty span places the caret between the two markers.
            let replacement = format!("{prefix}{suffix}");
            self.block_edit.text.replace_range(start..end, &replacement);
            self.block_edit.anchor = start + p;
            self.block_edit.focus = start + p;
            return true;
        }
        let wrapped = existing.is_some()
            || (allow_unwrap
            && start >= p
            && end + s <= text.len()
            && text.is_char_boundary(start - p)
            && text.is_char_boundary(end + s)
            && text[start - p..start] == *prefix
            && text[end..end + s] == *suffix);
        if wrapped {
            let mut new = String::with_capacity(text.len() - p - s);
            new.push_str(&text[..start - p]);
            new.push_str(&text[start..end]);
            new.push_str(&text[end + s..]);
            self.block_edit.text = new;
            self.block_edit.anchor = start - p;
            self.block_edit.focus = end - p;
        } else {
            let mut new = text;
            new.replace_range(end..end, suffix);
            new.replace_range(start..start, prefix);
            self.block_edit.text = new;
            self.block_edit.anchor = start + p;
            self.block_edit.focus = end + p;
        }
        true
    }

    /// Insert `[label](https://)` inside the active block and select the URL.
    pub(crate) fn insert_block_link(&mut self) -> bool {
        let Range { start, end } = self.block_selection_range();
        let text = self.block_edit.text.clone();
        let selected = text[start..end].to_string();
        let label = if selected.is_empty() {
            String::new()
        } else {
            selected
        };
        let url = "https://";
        let replacement = format!("[{label}]({url})");
        let url_start = start + 1 + label.len() + 2;
        self.block_edit.text.replace_range(start..end, &replacement);
        if label.is_empty() {
            self.block_edit.anchor = start + 1;
            self.block_edit.focus = start + 1;
        } else {
            self.block_edit.anchor = url_start;
            self.block_edit.focus = url_start + url.len();
        }
        true
    }

    // Both source and block editors use the same source-preserving Setext
    // conversion; switching to ATX removes the entire underline.
    fn convert_setext(edit: &mut TextEdit, level: u8) -> bool {
        let pos = edit.focus.min(edit.text.len());
        let Some(range) = markdown_blocks(&edit.text).into_iter().find(|r| r.start <= pos && pos <= r.end) else { return false; };
        let Some((current, body)) = crate::markdown::blocks::setext_heading(&edit.text[range.clone()]) else { return false; };
        let body = &edit.text[range.start + body.start..range.start + body.end];
        // Multiline Setext bodies become one heading line, preserving words.
        let title = body.lines().collect::<Vec<_>>().join(" ");
        let prefix = if level == 0 || current == level { String::new() } else { format!("{} ", "#".repeat(level as usize)) };
        let caret = range.start + prefix.len() + (pos - range.start).min(title.len());
        let replacement = format!("{prefix}{title}");
        edit.text.replace_range(range, &replacement);
        let mut caret = caret.min(edit.text.len());
        while !edit.text.is_char_boundary(caret) { caret -= 1; }
        edit.set_selection(caret, caret);
        true
    }

    /// Change the heading prefix of the caret's line inside the active block.
    pub(crate) fn apply_block_heading(&mut self, level: u8) -> bool {
        if Self::convert_setext(&mut self.block_edit, level) { return true; }
        let text = self.block_edit.text.clone();
        let pos = self.block_edit.focus.min(text.len());
        let line_start = text[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line_end = text[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(text.len());
        let line = &text[line_start..line_end];
        let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
        let trimmed = &line[indent_len..];
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        let existing = if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            Some(hashes)
        } else {
            None
        };
        let body = if let Some(h) = existing {
            &trimmed[h + 1..]
        } else {
            trimmed
        };
        if level == 0 && existing.is_none() {
            return false;
        }
        let new_prefix = if level == 0 || existing == Some(level as usize) {
            String::new()
        } else {
            format!("{} ", "#".repeat(level as usize))
        };
        let old_prefix_len = existing.map_or(0, |h| h + 1);
        let new_line = format!("{}{}{}", &line[..indent_len], new_prefix, body);
        let old_caret_in_line = pos.saturating_sub(line_start);
        let caret_in_body = old_caret_in_line
            .saturating_sub(indent_len + old_prefix_len)
            .min(body.len());
        let new_caret = line_start + indent_len + new_prefix.len() + caret_in_body;
        let mut new_text = String::with_capacity(text.len() + new_line.len());
        new_text.push_str(&text[..line_start]);
        new_text.push_str(&new_line);
        new_text.push_str(&text[line_end..]);
        self.block_edit.text = new_text;
        self.block_edit.anchor = new_caret;
        self.block_edit.focus = new_caret;
        true
    }

    /// Recognize the existing Markdown list marker before converting list
    /// types. A checked or unchecked task is a task list, not a bullet list.
    fn list_prefix(line: &str) -> Option<(&'static str, &str)> {
        for marker in ["- ", "* ", "+ "] {
            if let Some(body) = line.strip_prefix(marker) {
                for task in ["[ ] ", "[x] ", "[X] "] {
                    if let Some(rest) = body.strip_prefix(task) {
                        return Some(("- [ ] ", rest));
                    }
                }
                return Some(("- ", body));
            }
        }
        let digits = line.bytes().take_while(u8::is_ascii_digit).count();
        if (1..=9).contains(&digits) {
            for delimiter in [". ", ") "] {
                if let Some(body) = line[digits..].strip_prefix(delimiter) {
                    return Some(("1. ", body));
                }
            }
        }
        None
    }

    /// Toggle a line prefix (quote/list/task) over the active block editor's
    /// selected lines, without touching the document until commit.
    pub(crate) fn toggle_block_line_prefix(&mut self, prefix: &str) -> bool {
        let Range { start, end } = self.block_selection_range();
        let text = self.block_edit.text.clone();
        let first = start.min(text.len());
        let line_start = text[..first].rfind('\n').map(|i| i + 1).unwrap_or(0);
        // A half-open selection ending after a multibyte character must
        // start the final-line search at that character's first UTF-8 byte.
        let last_pos = if end > start {
            text[..end.min(text.len())].char_indices().next_back()
                .map_or(start, |(offset, _)| offset.max(start))
        } else {
            start.min(text.len())
        };
        let line_end = text[last_pos..]
            .find('\n')
            .map(|i| last_pos + i)
            .unwrap_or(text.len());
        let block = &text[line_start..line_end];
        let lines: Vec<&str> = block.split('\n').collect();
        let nonempty: Vec<&&str> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
        let list = matches!(prefix, "- " | "1. " | "- [ ] ");
        let all_prefixed = !nonempty.is_empty() && nonempty.iter().all(|l| {
            let trimmed = l.trim_start();
            if list {
                Self::list_prefix(trimmed).is_some_and(|(kind, _)| kind == prefix)
            } else {
                trimmed.starts_with(prefix)
            }
        });
        let mut rebuilt: Vec<String> = Vec::with_capacity(lines.len());
        for line in &lines {
            let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
            let trimmed = &line[indent..];
            let body = if list {
                Self::list_prefix(trimmed).map_or(trimmed, |(_, rest)| rest)
            } else {
                trimmed.strip_prefix(prefix).unwrap_or(trimmed)
            };
            if all_prefixed {
                rebuilt.push(format!("{}{}", &line[..indent], body));
            } else if line.trim().is_empty() {
                rebuilt.push((*line).to_string());
            } else if list {
                rebuilt.push(format!("{}{}{}", &line[..indent], prefix, body));
            } else {
                rebuilt.push(format!("{}{}{}", &line[..indent], prefix, trimmed));
            }
        }
        let new_block = rebuilt.join("\n");
        let new_caret = line_start + new_block.len();
        let mut new_text = String::with_capacity(text.len() + new_block.len());
        new_text.push_str(&text[..line_start]);
        new_text.push_str(&new_block);
        new_text.push_str(&text[line_end..]);
        self.block_edit.text = new_text;
        self.block_edit.anchor = new_caret;
        self.block_edit.focus = new_caret;
        true
    }

    pub(crate) fn wrap_selection(
        &mut self,
        prefix: &str,
        suffix: &str,
        _placeholder: &str,
        allow_unwrap: bool,
    ) -> bool {
        if self.doc().text.text.get(self.selection_range()).is_none() {
            return false;
        }
        let existing = self.inline_span_at_caret(prefix, suffix);
        let Range { start, end } = existing
            .as_ref()
            .map(|span| span.content.clone())
            .unwrap_or_else(|| self.format_selection_range());
        let text = self.doc().text.text.clone();
        let p = prefix.len();
        let s = suffix.len();
        if start == end {
            // A second toggle while the caret is inside an empty span removes
            // that span instead of stacking another pair of markers.
            if start >= p
                && let Some(span_end) = start.checked_add(s)
                && span_end <= text.len()
                && text.is_char_boundary(start - p)
                && text.is_char_boundary(span_end)
                && text[start - p..start] == *prefix
                && text[start..span_end] == *suffix
            {
                let mut new = String::with_capacity(text.len() - p - s);
                new.push_str(&text[..start - p]);
                new.push_str(&text[span_end..]);
                let doc = self.doc_mut();
                doc.text.text = new;
                doc.text.anchor = start - p;
                doc.text.focus = start - p;
                doc.dirty = true;
                return true;
            }
            let replacement = format!("{prefix}{suffix}");
            let doc = self.doc_mut();
            doc.text.text.replace_range(start..end, &replacement);
            doc.text.anchor = start + p;
            doc.text.focus = start + p;
            doc.dirty = true;
            return true;
        }
        let wrapped = existing.is_some()
            || (allow_unwrap
                && start >= p
                && end + s <= text.len()
                && text.is_char_boundary(start - p)
                && text.is_char_boundary(end + s)
                && text[start - p..start] == *prefix
                && text[end..end + s] == *suffix);
        if wrapped {
            let mut new = String::with_capacity(text.len() - p - s);
            new.push_str(&text[..start - p]);
            new.push_str(&text[start..end]);
            new.push_str(&text[end + s..]);
            let doc = self.doc_mut();
            doc.text.text = new;
            doc.text.anchor = start - p;
            doc.text.focus = end - p;
            doc.dirty = true;
        } else {
            let mut new = text;
            new.replace_range(end..end, suffix);
            new.replace_range(start..start, prefix);
            let doc = self.doc_mut();
            doc.text.text = new;
            doc.text.anchor = start + p;
            doc.text.focus = end + p;
            doc.dirty = true;
        }
        true
    }

    pub(crate) fn insert_link(&mut self) -> bool {
        let Range { start, end } = self.selection_range();
        let text = self.doc().text.text.clone();
        let selected = text[start..end].to_string();
        let label = if selected.is_empty() {
            String::new()
        } else {
            selected
        };
        let url = "https://";
        let replacement = format!("[{label}]({url})");
        let url_start = start + 1 + label.len() + 2;
        let doc = self.doc_mut();
        doc.text.text.replace_range(start..end, &replacement);
        if label.is_empty() {
            doc.text.anchor = start + 1;
            doc.text.focus = start + 1;
        } else {
            doc.text.anchor = url_start;
            doc.text.focus = url_start + url.len();
        }
        doc.dirty = true;
        true
    }

    /// Set the heading level of the caret's line, toggling back to a paragraph
    /// when the line already has that level.
    pub(crate) fn apply_heading(&mut self, level: u8) -> bool {
        if Self::convert_setext(&mut self.doc_mut().text, level) { self.doc_mut().dirty = true; return true; }
        let text = self.doc().text.text.clone();
        let pos = self.doc().text.focus.min(text.len());
        let line_start = text[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line_end = text[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(text.len());
        let line = &text[line_start..line_end];
        let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
        let trimmed = &line[indent_len..];
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        let existing = if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            Some(hashes)
        } else {
            None
        };
        let body = if let Some(h) = existing {
            &trimmed[h + 1..]
        } else {
            trimmed
        };
        if level == 0 && existing.is_none() {
            return false;
        }
        let new_prefix = if level == 0 || existing == Some(level as usize) {
            String::new()
        } else {
            format!("{} ", "#".repeat(level as usize))
        };
        let old_prefix_len = existing.map_or(0, |h| h + 1);
        let new_line = format!("{}{}{}", &line[..indent_len], new_prefix, body);
        let old_caret_in_line = pos.saturating_sub(line_start);
        let caret_in_body = old_caret_in_line
            .saturating_sub(indent_len + old_prefix_len)
            .min(body.len());
        let new_caret = line_start + indent_len + new_prefix.len() + caret_in_body;
        let mut new_text = String::with_capacity(text.len() + new_line.len());
        new_text.push_str(&text[..line_start]);
        new_text.push_str(&new_line);
        new_text.push_str(&text[line_end..]);
        let doc = self.doc_mut();
        doc.text.text = new_text;
        doc.text.anchor = new_caret;
        doc.text.focus = new_caret;
        doc.dirty = true;
        true
    }

    /// Toggle a Markdown line prefix (`> `, `- `, `1. `, `- [ ] `) over every
    /// line touched by the selection.
    pub(crate) fn toggle_line_prefix(&mut self, prefix: &str) -> bool {
        let Range { start, end } = self.selection_range();
        let text = self.doc().text.text.clone();
        let first = start.min(text.len());
        let line_start = text[..first].rfind('\n').map(|i| i + 1).unwrap_or(0);
        // A half-open selection ending after a multibyte character must
        // start the final-line search at that character's first UTF-8 byte.
        let last_pos = if end > start {
            text[..end.min(text.len())].char_indices().next_back()
                .map_or(start, |(offset, _)| offset.max(start))
        } else {
            start.min(text.len())
        };
        let line_end = text[last_pos..]
            .find('\n')
            .map(|i| last_pos + i)
            .unwrap_or(text.len());
        let block = &text[line_start..line_end];
        let lines: Vec<&str> = block.split('\n').collect();
        let nonempty: Vec<&&str> = lines.iter().filter(|l| !l.trim().is_empty()).collect();
        let list = matches!(prefix, "- " | "1. " | "- [ ] ");
        let all_prefixed = !nonempty.is_empty() && nonempty.iter().all(|l| {
            let trimmed = l.trim_start();
            if list {
                Self::list_prefix(trimmed).is_some_and(|(kind, _)| kind == prefix)
            } else {
                trimmed.starts_with(prefix)
            }
        });
        let mut rebuilt: Vec<String> = Vec::with_capacity(lines.len());
        for line in &lines {
            let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
            let trimmed = &line[indent..];
            let body = if list {
                Self::list_prefix(trimmed).map_or(trimmed, |(_, rest)| rest)
            } else {
                trimmed.strip_prefix(prefix).unwrap_or(trimmed)
            };
            if all_prefixed {
                rebuilt.push(format!("{}{}", &line[..indent], body));
            } else if line.trim().is_empty() {
                rebuilt.push((*line).to_string());
            } else if list {
                rebuilt.push(format!("{}{}{}", &line[..indent], prefix, body));
            } else {
                rebuilt.push(format!("{}{}{}", &line[..indent], prefix, trimmed));
            }
        }
        let new_block = rebuilt.join("\n");
        let new_caret = line_start + new_block.len();
        let mut new_text = String::with_capacity(text.len() + new_block.len());
        new_text.push_str(&text[..line_start]);
        new_text.push_str(&new_block);
        new_text.push_str(&text[line_end..]);
        let doc = self.doc_mut();
        doc.text.text = new_text;
        doc.text.anchor = new_caret;
        doc.text.focus = new_caret;
        doc.dirty = true;
        true
    }

    pub(crate) fn insert_math_block(&mut self) -> bool {
        let Range { start, end } = self.selection_range();
        let text = &self.doc().text.text;
        let Some(body) = text.get(start..end) else { return false; };
        let body = body.to_owned();
        let lead = if start > 0 && !text[..start].ends_with("\n\n") {
            if text[..start].ends_with('\n') { "\n" } else { "\n\n" }
        } else { "" };
        let tail = if end < text.len() && !text[end..].starts_with("\n\n") {
            if text[end..].starts_with('\n') { "\n" } else { "\n\n" }
        } else { "" };
        let replacement = format!("{}$$\n{}\n{}{}", lead, body, "$$", tail);
        let body_start = start + lead.len() + 3;
        let doc = self.doc_mut();
        doc.text.text.replace_range(start..end, &replacement);
        doc.text.anchor = body_start;
        doc.text.focus = body_start + body.len();
        doc.dirty = true;
        true
    }

    pub(crate) fn insert_code_block(&mut self) -> bool {
        let Range { start, end } = self.selection_range();
        let text = self.doc().text.text.clone();
        let selected = &text[start..end];
        let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
        // The selected source may itself be a Markdown code example. Choose
        // a fence longer than any contained backtick run so it stays literal.
        let run = selected.split(|ch| ch != '`').map(str::len).max().unwrap_or(0);
        let fence = "`".repeat((run + 1).max(3));
        let lead = if start > 0 && !text[..start].ends_with('\n') { newline } else { "" };
        let tail = if end < text.len() && !text[end..].starts_with(newline) { newline } else { "" };
        let language = self.default_code_language.text.trim();
        // A language is a single fence info token, never arbitrary Markdown.
        let language = if language.len() <= 48 && language.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'+' | b'#' | b'.')) { language } else { "" };
        let replacement = format!("{lead}{fence}{language}{newline}{selected}{newline}{fence}{tail}");
        let body_start = start + lead.len() + fence.len() + language.len() + newline.len();
        let doc = self.doc_mut();
        doc.text.text.replace_range(start..end, &replacement);
        doc.text.anchor = body_start;
        doc.text.focus = body_start + selected.len();
        doc.dirty = true;
        true
    }

    pub(crate) fn adjust_heading_level(&mut self, increase: bool) -> bool {
        let pos = self.doc().text.focus;
        let setext = markdown_blocks(&self.doc().text.text).into_iter()
            .find(|r| r.start <= pos && pos <= r.end)
            .and_then(|r| crate::markdown::blocks::setext_heading(&self.doc().text.text[r]).map(|(level, _)| level));
        if let Some(level) = setext { return self.apply_heading(if increase { level + 1 } else { level - 1 }); }
        let text = self.doc().text.text.clone();
        let pos = self.doc().text.focus.min(text.len());
        let line_start = text[..pos].rfind('\n').map(|i| i + 1).unwrap_or(0);
        let line_end = text[pos..]
            .find('\n')
            .map(|i| pos + i)
            .unwrap_or(text.len());
        let line = &text[line_start..line_end];
        let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
        let trimmed = &line[indent_len..];
        let hashes = trimmed.chars().take_while(|c| *c == '#').count();
        let existing = if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
            Some(hashes)
        } else {
            None
        };
        if increase {
            let next = match existing {
                None => 1,
                Some(h) if h < 6 => h + 1,
                Some(_) => {
                    self.status = "已是最高标题级别（H6）".into();
                    return false;
                }
            };
            return self.apply_heading(next as u8);
        }
        let Some(h) = existing else {
            self.status = "当前行不是标题，无法降低级别".into();
            return false;
        };
        if h > 1 {
            return self.apply_heading((h - 1) as u8);
        }
        // H1 decreased one step becomes a normal paragraph: strip "# ".
        let body = &trimmed[2..];
        let new_line = format!("{}{}", &line[..indent_len], body);
        let old_caret = pos.saturating_sub(line_start);
        let caret_body = old_caret.saturating_sub(indent_len + 2).min(body.len());
        let new_caret = line_start + indent_len + caret_body;
        let mut new_text = String::with_capacity(text.len());
        new_text.push_str(&text[..line_start]);
        new_text.push_str(&new_line);
        new_text.push_str(&text[line_end..]);
        let doc = self.doc_mut();
        doc.text.text = new_text;
        doc.text.anchor = new_caret;
        doc.text.focus = new_caret;
        doc.dirty = true;
        true
    }

    /// Select the current logical source line, preserving the active editor.
    #[cfg(test)]
    pub fn select_current_line(&mut self) {
        let edit = if self.active_block_is_rich() { &mut self.block_visual }
            else if self.editing_block.is_some() { &mut self.block_edit }
            else { &mut self.doc_mut().text };
        let range = edit.line_range(edit.line_of_byte(edit.focus));
        edit.set_selection(range.start, range.end);
    }

    /// Delete the selection or the character after the caret, with UTF-8
    /// boundaries and undo handled by the normal editor mutation path.
    pub fn delete_at_caret(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let can_delete = {
            let edit = if self.active_block_is_rich() { &self.block_visual }
                else if self.editing_block.is_some() { &self.block_edit }
                else { &self.doc().text };
            let (a, b) = edit.range();
            a != b || b < edit.text.len()
        };
        if !can_delete { return false; }
        self.push_undo_checkpoint();
        let block = self.editing_block.is_some();
        let edit = if self.active_block_is_rich() { &mut self.block_visual }
            else if block { &mut self.block_edit }
            else { &mut self.doc_mut().text };
        // Rune implements the same grapheme-aware deletion as the typing
        // path, including combining marks and joined emoji.
        edit.key(&rune::KeyEvent { key: rune::Key::Delete, mods: rune::Mods::default() }, None);
        if !block { self.doc_mut().dirty = true; self.sync_title(tx); }
        self.observe_history();
        self.autosave_active_draft();
        tx.set_document_edited(true);
        true
    }

    fn styled_scope(edit: &TextEdit, rich: bool) -> Option<Range<usize>> {
        let caret = edit.focus;
        if rich {
            return edit.marks().iter().filter(|m| m.start <= caret && caret <= m.end)
                .min_by_key(|m| m.end - m.start).map(|m| m.start..m.end);
        }
        use rune_markdown::{Event, Parser, Tag};
        Parser::new_ext(&edit.text, crate::markdown::document_options()).into_offset_iter().filter_map(|(event, range)| {
            if range.start <= caret && caret <= range.end && matches!(event,
                Event::Start(Tag::Strong | Tag::Emphasis | Tag::Strikethrough | Tag::Link { .. }) | Event::Code(_)) {
                Some(range)
            } else { None }
        }).min_by_key(|range| range.len())
    }

    pub fn has_styled_scope(&self) -> bool {
        let rich = self.active_block_is_rich();
        let edit = if rich { &self.block_visual } else if self.editing_block.is_some() { &self.block_edit } else { &self.doc().text };
        Self::styled_scope(edit, rich).is_some()
    }

    pub fn select_styled_scope(&mut self) -> bool {
        let rich = self.active_block_is_rich();
        let edit = if rich { &mut self.block_visual } else if self.editing_block.is_some() { &mut self.block_edit } else { &mut self.doc_mut().text };
        let Some(range) = Self::styled_scope(edit, rich) else { return false; };
        edit.set_selection(range.start, range.end);
        true
    }

    fn delete_paragraph_range(&mut self, tx: &mut Tx) -> bool {
        let Some((source, caret)) = self.structural_source() else { return false; };
        // Lists contain independent paragraph-level items. Delete the deepest
        // matching item and its descendants, never the enclosing sibling list.
        use rune_markdown::{Event, Parser, Tag};
        let item = Parser::new_ext(&source, crate::markdown::document_options()).into_offset_iter().filter_map(|(event, range)| {
            if matches!(event, Event::Start(Tag::Item)) && range.start <= caret && caret < range.end { Some(range) } else { None }
        }).min_by_key(|range| range.len());
        if let Some(item) = item {
            let start = source[..item.start].rfind('\n').map_or(0, |at| at + 1);
            let range = start..item.end;
            self.apply_structural_edit(range, "", start, "已删除列表项", tx);
            return true;
        }
        let blocks = markdown_blocks(&source);
        let Some(index) = blocks.iter().position(|r| r.start <= caret && caret <= r.end) else { return false; };
        let block = &blocks[index];
        let range = if let Some(next) = blocks.get(index + 1) { block.start..next.start }
            else if index > 0 { blocks[index - 1].end..block.end }
            else { block.clone() };
        let at = range.start;
        self.apply_structural_edit(range, "", at, "已删除段落", tx);
        true
    }

    /// Unicode sentence boundaries for prose, including trailing whitespace.
    fn sentence_range(text: &str, caret: usize) -> Range<usize> {
        use unicode_segmentation::UnicodeSegmentation;
        let caret = caret.min(text.len());
        let mut last = caret..caret;
        for (start, sentence) in text.split_sentence_bound_indices() {
            let range = start..start + sentence.len();
            if range.contains(&caret) { return range; }
            last = range;
        }
        last
    }

    pub fn select_line_or_sentence(&mut self, tx: &mut Tx) -> bool {
        if self.has_table_at_caret() { return self.select_table_range(true, tx); }
        let rich = self.active_block_is_rich();
        let prose = self.view_mode == ViewMode::Live && (rich || self.writing_doc == Some(self.doc().id));
        let edit = if rich { &mut self.block_visual } else if self.editing_block.is_some() { &mut self.block_edit } else { &mut self.doc_mut().text };
        let range = if prose { Self::sentence_range(&edit.text, edit.focus) } else { edit.line_range(edit.line_of_byte(edit.focus)) };
        if range.is_empty() { return false; }
        edit.set_selection(range.start, range.end);
        true
    }

    /// Delete one selected range of source/visible text using the same
    /// editor model and history as the normal Delete command.
    pub fn delete_range(&mut self, kind: &'static str, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        if kind == "paragraph" { return self.delete_paragraph_range(tx); }
        if kind == "sentence" && self.has_table_at_caret() { return self.edit_table(crate::app::TableAction::DeleteRow, tx); }
        let prose = self.view_mode == ViewMode::Live && (self.active_block_is_rich() || self.writing_doc == Some(self.doc().id));
        let range = {
            let edit = if self.active_block_is_rich() { &self.block_visual }
                else if self.editing_block.is_some() { &self.block_edit }
                else { &self.doc().text };
            let (start, end) = edit.range();
            if start != end {
                start..end
            } else {
                let line = edit.line_range(edit.line_of_byte(edit.focus));
                match kind {
                    "line-start" => line.start..edit.focus,
                    "line-end" => edit.focus..line.end,
                    "line" => line,
                    "sentence" if prose => Self::sentence_range(&edit.text, edit.focus),
                    "sentence" => line,
                    "word" => Self::word_range(&edit.text, start..end),
                    "styled" => match Self::styled_scope(edit, self.active_block_is_rich()) { Some(range) => range, None => return false },
                    _ => return false,
                }
            }
        };
        if range.is_empty() { return false; }
        self.push_undo_checkpoint();
        let block = self.editing_block.is_some();
        let edit = if self.active_block_is_rich() { &mut self.block_visual }
            else if block { &mut self.block_edit }
            else { &mut self.doc_mut().text };
        edit.set_selection(range.start, range.end);
        edit.insert("");
        if !block { self.doc_mut().dirty = true; self.sync_title(tx); }
        self.observe_history();
        self.autosave_active_draft();
        tx.set_document_edited(true);
        true
    }

    /// Move the current line or selected complete lines one line in the
    /// document. Preserve both endpoints and the original LF/CRLF separator.
    pub fn move_selected_lines(&mut self, down: bool, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        self.commit_block();
        let edit = &self.doc().text;
        let a = edit.anchor.min(edit.text.len());
        let f = edit.focus.min(edit.text.len());
        let (lo, hi) = (a.min(f), a.max(f));
        let Some(before) = edit.text.get(..lo) else { return false; };
        let Some(selected) = edit.text.get(lo..hi) else { return false; };
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let final_pos = if selected.ends_with('\n') { hi - 1 } else { hi };
        let end = edit.text[final_pos..].find('\n').map_or(edit.text.len(), |i| final_pos + i);
        let end = if end > start && edit.text.as_bytes()[end - 1] == b'\r' { end - 1 } else { end };
        let (span, replacement, new_start) = if down {
            if end == edit.text.len() { return false; }
            let next_start = end + if edit.text[end..].starts_with("\r\n") { 2 } else { 1 };
            let next_end = edit.text[next_start..].find('\n').map_or(edit.text.len(), |i| next_start + i);
            let next_end = if next_end > next_start && edit.text.as_bytes()[next_end - 1] == b'\r' { next_end - 1 } else { next_end };
            let separator = &edit.text[end..next_start];
            (start..next_end, format!("{}{}{}", &edit.text[next_start..next_end], separator, &edit.text[start..end]),
                start + next_end - next_start + separator.len())
        } else {
            if start == 0 { return false; }
            let previous_end = if edit.text[..start].ends_with("\r\n") { start - 2 } else { start - 1 };
            let previous_start = edit.text[..previous_end].rfind('\n').map_or(0, |i| i + 1);
            let separator = &edit.text[previous_end..start];
            (previous_start..end, format!("{}{}{}", &edit.text[start..end], separator, &edit.text[previous_start..previous_end]),
                previous_start)
        };
        let selected_len = end - start;
        let anchor = new_start + a.saturating_sub(start).min(selected_len);
        let focus = new_start + f.saturating_sub(start).min(selected_len);
        self.push_undo_checkpoint();
        let doc = self.doc_mut();
        doc.text.text.replace_range(span, &replacement);
        doc.text.set_selection(anchor, focus);
        doc.dirty = true;
        self.status = if down { "已下移该行" } else { "已上移该行" }.into();
        self.observe_history();
        self.sync_title(tx);
        tx.set_document_edited(true);
        self.autosave_active_draft();
        if self.view_mode == ViewMode::Source { tx.focus_when_shown("source-editor", false); }
        true
    }

    /// Use the same Markdown parser as Rune's renderer to find the checkbox
    /// on the current source line. Bracket-like text and code are not tasks.
    fn task_marker_at(text: &str, caret: usize) -> Option<usize> {
        use rune_markdown::{Event, Options, Parser};
        let before = text.get(..caret)?;
        let start = before.rfind('\n').map_or(0, |i| i + 1);
        let end = text[caret..].find('\n').map_or(text.len(), |i| caret + i);
        Parser::new_ext(text, Options::ENABLE_TASKLISTS | crate::markdown::table_options())
            .into_offset_iter()
            .find_map(|(event, range)| {
                if matches!(event, Event::TaskListMarker(_))
                    && range.start >= start
                    && range.end <= end
                {
                    Some(range.start + 1)
                } else {
                    None
                }
            })
    }

    /// Match task-state availability to the document/active editor caret.
    pub fn task_at_caret(&self) -> bool {
        if self.read_only { return false; }
        if self.editing_block.is_some() {
            if self.active_block_is_rich() { return false; }
            // A raw block can be part of a larger container. Parse its updated
            // text in document context, exactly as the eventual commit will.
            let Some(range) = self.block_range.clone() else { return false; };
            let mut text = self.doc().text.text.clone();
            let caret = range.start + self.block_edit.focus.min(self.block_edit.text.len());
            text.replace_range(range, &self.block_edit.text);
            Self::task_marker_at(&text, caret).is_some()
        } else {
            let text = &self.doc().text;
            Self::task_marker_at(&text.text, text.focus.min(text.text.len())).is_some()
        }
    }

    pub(crate) fn set_task_at_caret(&mut self, complete: bool) -> bool {
        let text = &self.doc().text.text;
        let pos = self.doc().text.focus.min(text.len());
        let Some(at) = Self::task_marker_at(text, pos) else {
            self.status = "当前行不是任务列表项".into();
            return false;
        };
        let checked = matches!(text.as_bytes()[at], b'x' | b'X');
        if checked == complete {
            self.status = if complete {
                "任务已是完成状态"
            } else {
                "任务已是未完成状态"
            }
            .into();
            return false;
        }
        let doc = self.doc_mut();
        doc.text.text.replace_range(at..at + 1, if complete { "x" } else { " " });
        // The replacement is one byte; preserve the caret and selection.
        doc.dirty = true;
        true
    }

    pub(crate) fn insert_horizontal_rule(&mut self) -> bool {
        let Range { start, end } = self.selection_range();
        let text = self.doc().text.text.clone();
        let before = &text[..start.min(text.len())];
        let after = &text[end.min(text.len())..];
        let lead = if before.is_empty() || before.ends_with("\n\n") {
            ""
        } else if before.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let tail = if after.is_empty() || after.starts_with("\n\n") {
            ""
        } else if after.starts_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let replacement = format!("{lead}---{tail}");
        let caret = start + replacement.len();
        let doc = self.doc_mut();
        doc.text.text.replace_range(start..end, &replacement);
        doc.text.anchor = caret.min(doc.text.text.len());
        doc.text.focus = doc.text.anchor;
        doc.dirty = true;
        true
    }

    pub(crate) fn clear_format_selection(&mut self) -> bool {
        let Range { start, end } = self.selection_range();
        let text = self.doc().text.text.clone();
        if start == end || end > text.len() {
            self.status = "请先选择要清除格式的文字".into();
            return false;
        }
        let selected = &text[start..end];
        let mut plain = plain_outline_title(selected);
        for marker in ["==", "$"] {
            plain = plain.replace(marker, "");
        }
        plain = strip_inline_html_tags(&plain);
        let caret_end = start + plain.len();
        let doc = self.doc_mut();
        doc.text.text.replace_range(start..end, &plain);
        doc.text.anchor = start;
        doc.text.focus = caret_end.min(doc.text.text.len());
        doc.dirty = true;
        true
    }

    pub(crate) fn insert_table(&mut self) -> bool {
        let Range { start, end } = self.selection_range();
        let text = self.doc().text.text.clone();
        let lead = if start > 0 && !text[..start].ends_with('\n') {
            "\n"
        } else {
            ""
        };
        let tail = if end < text.len() && !text[end..].starts_with('\n') {
            "\n"
        } else {
            ""
        };
        let table = "| 列 1 | 列 2 | 列 3 |\n| --- | --- | --- |\n| 内容 | 内容 | 内容 |";
        let replacement = format!("{lead}{table}{tail}");
        let first_cell = start + lead.len() + 2;
        let doc = self.doc_mut();
        doc.text.text.replace_range(start..end, &replacement);
        doc.text.anchor = first_cell;
        doc.text.focus = first_cell + "列 1".len();
        doc.dirty = true;
        true
    }
}

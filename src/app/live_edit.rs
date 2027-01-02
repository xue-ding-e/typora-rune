//! Coordinate the continuous writing field and the rich editor for one Markdown block.
use super::*;
use rune_markdown::{Event, Parser, Tag, TagEnd};
use unicode_segmentation::UnicodeSegmentation;

/// A Markdown renderer normally discards blank paragraphs. Keep an editable
/// line for each authored break when the document contains only prose; do not
/// turn an image, code fence or other structured block into plain text.
pub(crate) fn has_extra_rows(text: &str) -> bool {
    if !text.contains('\n') {
        return false;
    }
    let mut previous_empty = false;
    for (n, line) in text.split('\n').enumerate() {
        let empty = line.trim().is_empty();
        if empty && (n == 0 || previous_empty) {
            return true;
        }
        previous_empty = empty;
    }
    false
}

fn line_preserving_prose(text: &str) -> bool {
    if !text.contains('\n') {
        return false;
    }
    let mut lines = text.lines();
    let mut prev = lines.next().is_some_and(|l| !l.trim().is_empty());
    let joined = lines.any(|line| {
        let current = !line.trim().is_empty();
        let adjacent = prev && current;
        prev = current;
        adjacent
    });
    (has_extra_rows(text) || joined) && is_prose(text)
}

fn is_prose(text: &str) -> bool {
    Parser::new_ext(text, crate::markdown::document_options()).all(|event| {
        matches!(
            event,
            Event::Text(_)
                | Event::SoftBreak
                | Event::HardBreak
                | Event::Start(Tag::Paragraph | Tag::Strong | Tag::Emphasis)
                | Event::End(TagEnd::Paragraph | TagEnd::Strong | TagEnd::Emphasis)
        )
    })
}

/// Only modify text nodes. Markdown prefixes, whitespace, CRLF, link URLs,
/// fenced and inline code, and image destinations remain byte-for-byte intact.
fn format_lines(raw: &str, selection: Range<usize>, marker: &str) -> Option<String> {
    let mut protected = 0usize;
    let mut marked = Vec::new();
    let mut plain = Vec::new();
    let mut inside = 0usize;
    let bold = marker == "**";
    for (event, r) in Parser::new_ext(raw, crate::markdown::document_options()).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::HtmlBlock | Tag::Image { .. }) => protected += 1,
            Event::End(TagEnd::CodeBlock | TagEnd::HtmlBlock | TagEnd::Image) => protected -= 1,
            _ if protected != 0 => {}
            Event::Start(Tag::Strong) if bold => {
                if selection.start <= r.start && r.end <= selection.end && inside == 0 {
                    marked.push(r);
                }
                inside += 1;
            }
            Event::Start(Tag::Emphasis) if !bold => {
                if selection.start <= r.start && r.end <= selection.end && inside == 0 {
                    marked.push(r);
                }
                inside += 1;
            }
            Event::End(TagEnd::Strong) if bold => inside -= 1,
            Event::End(TagEnd::Emphasis) if !bold => inside -= 1,
            Event::Text(_) if inside == 0 => {
                let lo = r.start.max(selection.start);
                let hi = r.end.min(selection.end);
                if lo >= hi {
                    continue;
                }
                let slice = &raw[lo..hi];
                if !slice.trim().is_empty() {
                    let start = lo + slice.len() - slice.trim_start().len();
                    plain.push(start..lo + slice.trim_end().len());
                }
            }
            _ => {}
        }
    }
    let remove = plain.is_empty();
    let ranges = if remove { marked } else { plain };
    if ranges.is_empty() {
        return None;
    }
    let mut text = String::new();
    let mut from = selection.start;
    for r in ranges {
        text.push_str(raw.get(from..r.start)?);
        if remove {
            text.push_str(raw.get(r.start + marker.len()..r.end.checked_sub(marker.len())?)?);
        } else {
            text.push_str(marker);
            text.push_str(raw.get(r.clone())?);
            text.push_str(marker);
        }
        from = r.end;
    }
    text.push_str(raw.get(from..selection.end)?);
    Some(text)
}

impl State {
    pub(super) fn visible_closing_markers(&self) -> usize {
        let edit = &self.block_visual;
        if !self.active_block_is_rich() || edit.anchor != edit.focus {
            return 0;
        }
        edit.marks()
            .iter()
            .filter(|m| m.end == edit.focus)
            .map(|m| match m.mark {
                rune::Mark::Italic => 1,
                rune::Mark::Bold => 2,
                _ => 0,
            })
            .sum()
    }

    pub(super) fn visible_copy_text(&self, source: &str) -> String {
        if source.contains('\n') && is_prose(source) && !self.markdown_highlight {
            // Joining rendered blocks would erase the blank rows between them.
            let mut markers: Vec<_> = crate::markdown::emphasis_ranges(source)
                .flat_map(|(r, n)| [r.start..r.start + n, r.end - n..r.end])
                .collect();
            markers.sort_unstable_by_key(|r| r.start);
            let mut output = String::with_capacity(source.len());
            let mut from = 0;
            for range in markers {
                if range.start < from {
                    continue;
                }
                output.push_str(&source[from..range.start]);
                from = range.end;
            }
            output.push_str(&source[from..]);
            return output;
        }
        let transform =
            crate::markdown::extensions::transform_with_highlight(source, true, self.markdown_highlight);
        let rendered =
            rune_kit::markdown::Rendered::new_with_transform(source, self.markdown_dialect(), &transform);
        rendered.texts().collect::<Vec<_>>().join("\n")
    }

    pub(crate) fn uses_writing_field(&self) -> bool {
        self.view_mode == ViewMode::Live
            && !self.read_only
            && self.editing_block.is_none()
            // The sidebar search owns focus but must not replace the active
            // writer with Markdown preview. Preview collapses authored soft
            // breaks and creates the screenshot regression.
            && (!self.find_bar_open || self.find_open)
            && (self.doc().text.text.is_empty()
                || self.writing_doc == Some(self.doc().id)
                || (!self.markdown_highlight && line_preserving_prose(&self.doc().text.text)))
    }

    pub(super) fn focus_page(&mut self, anchor: usize, focus: usize, tx: &mut Tx) {
        self.clear_preview_selection();
        self.writing_doc = Some(self.doc().id);
        self.doc_mut().text.set_selection(anchor, focus);
        tx.focus_when_shown("writing-editor", false);
        self.observe_history();
    }

    pub fn needs_block_layout(&self) -> bool {
        self.editing_block.is_some()
            || (!self.find_bar_open && !self.read_only && has_extra_rows(&self.doc().text.text))
    }

    pub fn edit_blank_line(&mut self, mut at: usize, tx: &mut Tx) {
        if self.read_only || self.has_blocking_overlay() || self.view_mode != ViewMode::Live {
            return;
        }
        let before = self.doc().text.text.len();
        if at > before {
            return;
        }
        let after_block = self.block_range.as_ref().is_some_and(|r| r.end <= at);
        self.commit_block();
        if after_block {
            at = self.doc().text.text.len().saturating_sub(before - at);
        }
        let source = &self.doc().text.text;
        if !source.is_char_boundary(at) {
            return;
        }
        let start = source[..at].rfind('\n').map_or(0, |i| i + 1);
        let end = source[at..].find('\n').map_or(source.len(), |i| at + i);
        if !source[start..end].trim().is_empty() {
            return;
        }
        self.clear_preview_selection();
        self.doc_mut().text.set_selection(at, at);
        self.activate_empty_paragraph(at, tx);
        self.observe_history();
    }

    pub(crate) fn select_live_document(&mut self, tx: &mut Tx) {
        if self.read_only || self.view_mode != ViewMode::Live {
            return;
        }
        if self
            .block_range
            .as_ref()
            .is_some_and(|r| r.start == 0 && r.end == self.doc().text.text.len())
        {
            self.edit_select_all();
            tx.focus_when_shown("block-editor", false);
        } else {
            self.commit_block();
            self.close_find();
            self.focus_page(0, self.doc().text.text.len(), tx);
        }
        self.status.clear();
    }

    /// Clicking the gutters or pressing Esc commits once, without discarding
    /// a composition or turning a press outside the page into a text hit.
    pub(crate) fn leave_writing(&mut self, tx: &mut Tx) -> bool {
        if self.has_blocking_overlay() || self.view_mode != ViewMode::Live {
            return false;
        }
        let edit = if self.active_block_is_rich() {
            &self.block_visual
        } else if self.editing_block.is_some() {
            &self.block_edit
        } else {
            &self.doc().text
        };
        if edit.preedit().is_some() {
            return false;
        }
        self.finish_block(tx);
        self.writing_doc = None;
        self.clear_preview_selection();
        let at = self.doc().text.focus;
        self.doc_mut().text.set_selection(at, at);
        self.status.clear();
        self.observe_history();
        tx.blur();
        true
    }

    /// Extend a collapsed caret only for the duration of a format command.
    /// Multi-line selections keep empty lines and each original line ending.
    pub(super) fn toggle_page_emphasis(&mut self, action: FormatAction, tx: &mut Tx) -> bool {
        let marker = if matches!(action, FormatAction::Bold) {
            "**"
        } else {
            "*"
        };
        let edit = &self.doc().text;
        if edit.preedit().is_some() {
            return false;
        }
        let (start, end) = edit.range();
        let backwards = edit.anchor > edit.focus;
        let original = &edit.text;
        if original.get(start..end).is_none() {
            return false;
        }
        let plan = if original[start..end].contains('\n') {
            let Some(next) = format_lines(original, start..end, marker) else {
                return false;
            };
            let last = start + next.len();
            (start..end, next, start, last)
        } else {
            let implicit = start == end;
            // Match parsed pairs, not the preceding '*' and the next '*':
            // they may close and open two unrelated paragraphs.
            let existing = crate::markdown::emphasis_ranges(original)
                .find_map(|(r, n)| (n == marker.len() && r.start <= start && end <= r.end).then_some(r));
            if let Some(range) = existing {
                let body = range.start + marker.len()..range.end - marker.len();
                let at = start.clamp(body.start, body.end) - marker.len();
                let selected = if implicit {
                    at..at
                } else {
                    range.start..range.start + body.len()
                };
                (range, original[body].to_owned(), selected.start, selected.end)
            } else if implicit && original[..start].ends_with(marker) && original[start..].starts_with(marker)
            {
                let at = start - marker.len();
                (at..end + marker.len(), String::new(), at, at)
            } else {
                let word = Self::word_range(original, start..end);
                let next = format!("{marker}{}{marker}", &original[word.clone()]);
                let left = word.start + marker.len();
                let right = word.end + marker.len();
                if implicit {
                    let at = if start == word.end && !word.is_empty() {
                        right + marker.len()
                    } else {
                        start + marker.len()
                    };
                    (word, next, at, at)
                } else {
                    (word, next, left, right)
                }
            }
        };
        let (range, next, left, right) = plan;
        self.push_undo_checkpoint();
        let edit = &mut self.doc_mut().text;
        edit.text.replace_range(range, &next);
        if backwards {
            edit.set_selection(right, left);
        } else {
            edit.set_selection(left, right);
        }
        self.doc_mut().dirty = true;
        self.observe_history();
        self.autosave_active_draft();
        self.sync_title(tx);
        tx.set_document_edited(true);
        true
    }

    /// The field handles wraps, IME and arrow keys within a block. At its
    /// visual edge, transfer the caret to the neighbouring source row.
    pub(crate) fn move_across_blocks(&mut self, down: bool, extend: bool, tx: &mut Tx) -> bool {
        if self.editing_block.is_none() || tx.input_at_visual_edge("block-editor", !down) != Some(true) {
            return false;
        }
        let edit = if self.active_block_is_rich() {
            &self.block_visual
        } else {
            &self.block_edit
        };
        if edit.preedit().is_some() {
            return false;
        }
        let Some((source, caret)) = self.structural_source() else {
            return false;
        };
        let line = source[..caret].rfind('\n').map_or(0, |i| i + 1);
        let target = if down {
            let Some(offset) = source[caret..].find('\n') else {
                return false;
            };
            caret + offset + 1
        } else {
            if line == 0 {
                return false;
            }
            source[..line - 1].rfind('\n').map_or(0, |i| i + 1)
        };
        let column = if edit.text.is_empty() {
            self.blank_column
        } else {
            edit.text[..edit.focus]
                .rsplit('\n')
                .next()
                .unwrap_or("")
                .graphemes(true)
                .count()
        };
        let row = source[target..]
            .split('\n')
            .next()
            .unwrap_or("")
            .trim_end_matches('\r');
        let byte = target
            + row
                .grapheme_indices(true)
                .nth(column)
                .map_or(row.len(), |(i, _)| i);
        self.commit_block();
        let anchor = self.doc().text.anchor;
        if extend || line_preserving_prose(&source) {
            self.focus_page(if extend { anchor } else { byte }, byte, tx);
        } else {
            self.doc_mut().text.set_selection(byte, byte);
            if row.trim().is_empty() {
                self.activate_empty_paragraph(byte, tx);
                self.blank_column = column;
            } else {
                self.resume_live_selection(tx);
            }
            self.observe_history();
        }
        true
    }
}

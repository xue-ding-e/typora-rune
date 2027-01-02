//! List operations are scoped to parser-recognized items, including descendants.
use super::*;
use rune_markdown::{Event, Options, Parser, Tag, TagEnd};

struct Item {
    range: Range<usize>,
    parent: Option<usize>,
    previous: Option<usize>,
}

/// Get the marker's original indentation and content column. A tab or
/// embedded blockquote needs a different column calculation; do not rewrite it.
fn marker_columns(line: &str) -> Option<(usize, usize)> {
    let indent = line.bytes().take_while(|b| *b == b' ').count();
    let marker = &line[indent..];
    let marker_len = if marker.starts_with(['-', '+', '*']) {
        1
    } else {
        let digits = marker.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 || !marker[digits..].starts_with(['.', ')']) { return None; }
        digits + 1
    };
    let spaces = marker[marker_len..].bytes().take_while(|b| *b == b' ').count();
    if spaces == 0 { return None; }
    Some((indent, indent + marker_len + spaces))
}

fn plan_indent(text: &str, caret: usize, increase: bool) -> Option<(Range<usize>, String, usize)> {
    let mut items: Vec<Item> = Vec::new();
    let mut lists: Vec<Option<usize>> = Vec::new();
    let mut enclosing: Vec<usize> = Vec::new();
    let mut quotes = 0;
    let mut target = None;
    for (event, range) in Parser::new_ext(text, Options::ENABLE_TASKLISTS | crate::markdown::table_options()).into_offset_iter() {
        match event {
            Event::Start(Tag::BlockQuote(_)) => quotes += 1,
            Event::End(TagEnd::BlockQuote(_)) => quotes -= 1,
            Event::Start(Tag::List(_)) => lists.push(None),
            Event::End(TagEnd::List(_)) => { lists.pop(); }
            Event::Start(Tag::Item) => {
                let index = items.len();
                let line_start = text[..range.start].rfind('\n').map_or(0, |i| i + 1);
                let first_end = text[range.start..].find('\n').map_or(text.len(), |i| range.start + i);
                if quotes == 0 && line_start <= caret && caret <= first_end {
                    target = Some(index);
                }
                let previous = lists.last().copied().flatten();
                items.push(Item { range: line_start..range.end, parent: enclosing.last().copied(), previous });
                if let Some(last) = lists.last_mut() { *last = Some(index); }
                enclosing.push(index);
            }
            Event::End(TagEnd::Item) => { enclosing.pop(); }
            _ => {}
        }
    }
    let item = &items[target?];
    let raw = text.get(item.range.clone())?;
    let (indent, _) = marker_columns(raw.lines().next()?)?;
    let destination = if increase {
        let sibling = &items[item.previous?];
        let (_, column) = marker_columns(text[sibling.range.clone()].lines().next()?)?;
        column
    } else {
        let parent = &items[item.parent?];
        marker_columns(text[parent.range.clone()].lines().next()?)?.0
    };
    if (increase && destination <= indent) || (!increase && destination >= indent) { return None; }
    let count = indent.abs_diff(destination);
    let delta = if increase { count as isize } else { -(count as isize) };
    let mut replacement = String::new();
    // Preserve each original line ending; never change a blank separator.
    for line in raw.split_inclusive('\n') {
        if line.trim().is_empty() {
            replacement.push_str(line);
        } else if increase {
            replacement.push_str(&" ".repeat(count));
            replacement.push_str(line);
        } else {
            // Lazy continuation lines cannot be safely outdented mechanically.
            if !line.as_bytes().get(..count)?.iter().all(|b| *b == b' ') { return None; }
            replacement.push_str(&line[count..]);
        }
    }
    let new_caret = caret.saturating_add_signed(delta).max(item.range.start);
    Some((item.range.clone(), replacement, new_caret))
}

impl State {
    pub fn can_indent_list(&self, increase: bool) -> bool {
        !self.read_only && self.structural_source().is_some_and(|(text, caret)| plan_indent(&text, caret, increase).is_some())
    }

    pub fn indent_list(&mut self, increase: bool, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((text, caret)) = self.structural_source() else { return false; };
        let Some((range, replacement, caret)) = plan_indent(&text, caret, increase) else { return false; };
        self.apply_structural_edit(range, &replacement, caret, if increase { "已增加列表缩进" } else { "已减少列表缩进" }, tx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(text: &str, caret: usize, increase: bool) -> Option<String> {
        let (range, replacement, caret) = plan_indent(text, caret, increase)?;
        let mut output = text.to_owned();
        output.replace_range(range, &replacement);
        assert!(output.is_char_boundary(caret));
        Some(output)
    }

    #[test]
    fn indent_and_outdent_entire_item_with_descendants() {
        let source = "- parent\r\n- 中文\r\n  - child\r\n- next";
        let nested = "- parent\r\n  - 中文\r\n    - child\r\n- next";
        assert_eq!(apply(source, source.find("中文").unwrap(), true).as_deref(), Some(nested));
        assert_eq!(apply(nested, nested.find("中文").unwrap(), false).as_deref(), Some(source));
    }

    #[test]
    fn list_indentation_rejects_non_items_fences_and_illegal_first_indent() {
        assert!(apply("- first\n- second", 3, true).is_none());
        assert!(apply("- first\n- second", 3, false).is_none());
        assert!(apply("```\n- parent\n- child\n```", 14, true).is_none());
        assert!(apply("> - parent\n> - child", 17, true).is_none());
    }

    #[test]
    fn ordered_parent_uses_its_actual_marker_width() {
        let text = "10. first\n11. next";
        assert_eq!(apply(text, text.find("next").unwrap(), true).as_deref(), Some("10. first\n    11. next"));
    }
}

impl State {
    /// Convert file line endings without trimming or changing any content.
    /// Map the caret through the normalized prefix, not raw byte arithmetic.
    pub fn convert_line_endings(&mut self, crlf: bool, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((text, caret)) = self.structural_source() else { return false; };
        let convert = |s: &str| {
            let lf = s.replace("\r\n", "\n");
            if crlf { lf.replace('\n', "\r\n") } else { lf }
        };
        let replacement = convert(&text);
        if replacement == text { return false; }
        let new_caret = convert(&text[..caret]).len();
        self.apply_structural_edit(0..text.len(), &replacement, new_caret, "已转换换行符", tx);
        true
    }
}

impl State {
    /// Remove incidental trailing whitespace while preserving two-space
    /// Markdown hard breaks and the contents of code fences.
    pub fn trim_line_trailing_spaces(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let protected: Vec<_> = Parser::new_ext(&source, crate::markdown::document_options()).into_offset_iter()
            .filter_map(|(event, range)| matches!(event, Event::Start(Tag::CodeBlock(_))).then_some(range))
            .collect();
        let mut output = String::new();
        let mut offset = 0;
        let mut mapped = caret;
        for line in source.split_inclusive('\n') {
            let body = line.trim_end_matches('\n').trim_end_matches('\r');
            let newline = &line[body.len()..];
            let trimmed = if protected.iter().any(|r| r.start <= offset && offset < r.end) {
                body
            } else {
                let end = body.trim_end_matches([' ', '\t']).len();
                // A run of two or more spaces is meaningful before a newline.
                if !newline.is_empty() && body[end..].starts_with("  ") && end > 0 {
                    &body[..end + 2]
                } else { &body[..end] }
            };
            if caret > offset + trimmed.len() {
                mapped -= (caret - (offset + trimmed.len())).min(body.len() - trimmed.len());
            }
            output.push_str(trimmed);
            output.push_str(newline);
            offset += line.len();
        }
        if output == source { return false; }
        self.apply_structural_edit(0..source.len(), &output, mapped, "已清理行尾空格", tx);
        true
    }

    pub fn ensure_final_newline(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        if source.ends_with('\n') { return false; }
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
        self.apply_structural_edit(source.len()..source.len(), newline, caret, "已添加文件末尾换行", tx);
        true
    }
}

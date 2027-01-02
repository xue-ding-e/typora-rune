//! Markdown extensions with source offsets preserved for editing.
//! The original Markdown remains unchanged for edits, copy-source and save.
use std::ops::Range;
use rune_kit::{InputEdit, InputTransform};
use rune_markdown::{Event, Options, Parser, Tag};

pub fn front_matter_range(source: &str) -> Option<Range<usize>> {
    let mut lines = source.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim() != "---" { return None; }
    let mut end = first.len();
    let mut has_field = false;
    for line in lines {
        end += line.len();
        if matches!(line.trim(), "---" | "...") {
            return has_field.then_some(0..end);
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || line.starts_with([' ', '\t']) { continue; }
        if let Some((key, _)) = trimmed.split_once(':') {
            if !key.trim().is_empty() { has_field = true; continue; }
        }
        return None;
    }
    None
}

/// Generate a visual table of contents from parsed headings. The original
/// source and offsets stay stable, including all content after the token.
pub fn parsed_headings(source: &str) -> Vec<(u8, String, usize)> {
    let mut headings = Vec::new();
    let mut current: Option<(u8, String, usize)> = None;
    let front_end = front_matter_range(source).map_or(0, |r| r.end);
    let mut containers = 0usize;
    for (event, range) in Parser::new_ext(&source[front_end..], super::document_options()).into_offset_iter() {
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::Item) => containers += 1,
            Event::End(rune_markdown::TagEnd::BlockQuote(_) | rune_markdown::TagEnd::List(_) | rune_markdown::TagEnd::Item) => containers = containers.saturating_sub(1),
            Event::Start(Tag::Heading { level, .. }) if containers == 0 => current = Some((level as u8, String::new(), front_end + range.start)),
            Event::Text(text) | Event::Code(text) if current.is_some() => current.as_mut().unwrap().1.push_str(&text),
            Event::InlineHtml(tag) if super::is_html_break(&tag) => {
                if let Some((_, title, _)) = &mut current { title.push(' '); }
            }
            Event::End(rune_markdown::TagEnd::Heading(_)) => {
                if let Some(heading) = current.take().filter(|h| !h.1.is_empty()) { headings.push(heading); }
            }
            _ => {}
        }
    }
    headings
}

/// Stable authored heading anchors, including duplicate headings.
pub fn heading_anchors<'a>(titles: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut used = std::collections::HashSet::new();
    titles.into_iter().map(|title| {
        let base: String = title.to_lowercase().chars().filter_map(|ch| {
            if ch.is_whitespace() { Some('-') } else if ch.is_alphanumeric() || ch == '-' || ch == '_' { Some(ch) } else { None }
        }).collect();
        let base = if base.is_empty() { "heading".to_owned() } else if base.starts_with("rune-toc-") || base.starts_with("rune-footnote-") { format!("heading-{base}") } else { base };
        let mut anchor = base.clone();
        let mut index = 1;
        while !used.insert(anchor.clone()) { anchor = format!("{base}-{index}"); index += 1; }
        anchor
    }).collect()
}

pub fn toc_markdown(source: &str) -> String {
    let headings = parsed_headings(source);
    let min = headings.iter().map(|h| h.0).min().unwrap_or(1);
    headings.iter().enumerate().map(|(i, (level, title, _))| {
        let label = title.replace('\\', "\\\\").replace('[', "\\[").replace(']', "\\]");
        format!("{}- [{}](#rune-toc-{i})\n", "  ".repeat(level.saturating_sub(min) as usize), label)
    }).collect()
}

pub(crate) fn footnote_numbers(source: &str) -> std::collections::BTreeMap<String, usize> {
    let mut numbers = std::collections::BTreeMap::new();
    for event in Parser::new_ext(source, Options::ENABLE_FOOTNOTES) {
        if let Event::FootnoteReference(label) = event {
            let next = numbers.len() + 1;
            numbers.entry(label.to_string()).or_insert(next);
        }
    }
    numbers
}

#[cfg(test)]
pub fn footnote_edits(source: &str) -> Vec<InputEdit> {
    footnote_edits_with_numbers(source, &footnote_numbers(source))
}

fn footnote_edits_with_numbers(source: &str, numbers: &std::collections::BTreeMap<String, usize>) -> Vec<InputEdit> {
    let mut edits = Vec::new();
    let events = Parser::new_ext(source, Options::ENABLE_FOOTNOTES | super::table_options()).into_offset_iter();
    for (event, range) in events {
        match event {
            Event::FootnoteReference(label) => {
                if let Some(number) = numbers.get(label.as_ref()) {
                    edits.push(InputEdit::new(range.clone(), format!("[{number}](#rune-footnote-{number})")));
                }
            }
            Event::Start(Tag::FootnoteDefinition(label)) => {
                let raw = &source[range.clone()];
                if let Some(end) = raw.find("]:") {
                    let index = numbers.get(label.as_ref()).copied();
                    let title = index.map_or_else(|| label.to_string(), |i| i.to_string());
                    edits.push(InputEdit::new(range.start..range.start + end + 2, format!("**[{title}]** ")));
                }
            }
            _ => {}
        }
    }
    edits
}

#[cfg(test)]
pub fn input_edits(source: &str, toc: &str) -> Vec<InputEdit> {
    input_edits_with_numbers(source, toc, &footnote_numbers(source))
}

fn input_edits_with_numbers(source: &str, toc: &str, numbers: &std::collections::BTreeMap<String, usize>) -> Vec<InputEdit> {
    let front = front_matter_range(source);
    let mut edits = footnote_edits_with_numbers(source, numbers);
    for (event, range) in Parser::new_ext(source, Options::ENABLE_GFM).into_offset_iter() {
        if let Event::Start(Tag::BlockQuote(Some(kind))) = event {
            let raw = &source[range.clone()];
            let first_end = raw.find('\n').unwrap_or(raw.len());
            let first = &raw[..first_end];
            if let Some(start) = first.find("[!").filter(|_| first.trim_start().starts_with('>')) {
                if let Some(end) = first[start..].find(']') {
                    let label = match kind {
                        rune_markdown::BlockQuoteKind::Note => "NOTE",
                        rune_markdown::BlockQuoteKind::Tip => "TIP",
                        rune_markdown::BlockQuoteKind::Important => "IMPORTANT",
                        rune_markdown::BlockQuoteKind::Warning => "WARNING",
                        rune_markdown::BlockQuoteKind::Caution => "CAUTION",
                    };
                    edits.push(InputEdit::new(range.start + start..range.start + start + end + 1, format!("**{label}**  ")));
                }
            }
        }
    }
    if let Some(range) = front.clone() {
        edits.retain(|edit| edit.range.start >= range.end);
        let first_end = source.find('\n').map_or(range.end, |i| i + 1);
        let raw = source[first_end..range.end].trim_end_matches(['\r','\n']);
        let closing = raw.rfind('\n').map_or(0, |i| i + 1);
        let yaml = &raw[..closing];
        let tick = char::from(96);
        let fence = tick.to_string().repeat(yaml.split(|ch| ch != tick).map(str::len).max().unwrap_or(0).max(2) + 1);
        edits.push(InputEdit::new(range, format!("{fence}yaml\n{yaml}{fence}\n\n")));
    }
    let front_end = front.as_ref().map_or(0, |f| f.end);
    let mut containers = 0usize;
    for (event, range) in Parser::new_ext(&source[front_end..], super::document_options()).into_offset_iter() {
        let range = range.start + front_end..range.end + front_end;
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::Item) => containers += 1,
            Event::End(rune_markdown::TagEnd::BlockQuote(_) | rune_markdown::TagEnd::List(_) | rune_markdown::TagEnd::Item) => containers = containers.saturating_sub(1),
            _ => {}
        }
        if containers == 0 && matches!(event, Event::Start(Tag::Paragraph)) && source[range.clone()].trim().eq_ignore_ascii_case("[toc]") {
            edits.push(InputEdit::new(range, if toc.is_empty() { "目录（无标题）\n\n".to_string() } else { format!("{toc}\n") }));
        }
    }
    edits
}

#[cfg(test)]
pub fn transform(document: &str) -> InputTransform {
    transform_block(document, true)
}

#[cfg(test)]
pub fn transform_block(document: &str, allow_front_matter: bool) -> InputTransform {
    transform_with_highlight(document, allow_front_matter, false)
}

pub fn transform_with_highlight(document: &str, allow_front_matter: bool, highlight: bool) -> InputTransform {
    let toc = toc_markdown(document);
    let numbers = footnote_numbers(document);
    let key = (toc.clone(), numbers.clone());
    InputTransform::new(move |source| {
        let mut edits = input_edits_with_numbers(source, &toc, &numbers);
        if !allow_front_matter {
            if let Some(front) = front_matter_range(source) { edits.retain(|edit| edit.range != front); }
        }
        if highlight {
            let front_end = if allow_front_matter { front_matter_range(source).map_or(0, |r| r.end) } else { 0 };
            for span in super::highlight::spans(&source[front_end..]) {
                for range in [span.open, span.close] {
                    edits.push(InputEdit::delete(range.start + front_end..range.end + front_end));
                }
            }
        }
        edits
    }).key((key, allow_front_matter, highlight))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toc_ignores_fences_and_yaml_and_preserves_unicode() {
        let source = "---\n# not a heading\ntitle: hello\n---\n\n[TOC]\n\n# 你好\n\n~~~\n# no\n[TOC]\n~~~\n\n## Child";
        let toc = toc_markdown(source);
        assert_eq!(toc, "- [你好](#rune-toc-0)\n  - [Child](#rune-toc-1)\n");
        let edits = input_edits(source, &toc);
        assert_eq!(edits.len(), 2);
        assert!(edits[0].replacement.contains("yaml"));
        assert!(edits[1].replacement.contains("#rune-toc-1"));
    }
}

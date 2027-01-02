//! Source-aware `==text==` extension. Delimiters appear only in parser text events,
//! never on code, math, raw HTML, image alt text or URL destinations.
use std::ops::Range;
use rune_markdown::{Event, Parser, Tag, TagEnd};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HighlightSpan {
    pub open: Range<usize>,
    pub body: Range<usize>,
    pub close: Range<usize>,
}

/// Identify only syntactically literal delimiters in a parser text event.
fn delimiters(source: &str, range: Range<usize>) -> impl Iterator<Item = (usize, bool, bool)> + '_ {
    let raw = source.get(range.clone()).unwrap_or("");
    raw.match_indices("==").filter_map(move |(at, _)| {
        let start = range.start + at;
        let end = start + 2;
        let before = source[..start].chars().next_back();
        let after = source[end..].chars().next();
        if before == Some('=') || after == Some('=') { return None; }
        if source[..start].bytes().rev().take_while(|b| *b == b'\\').count() % 2 == 1 { return None; }
        Some((start, after.is_some_and(|c| !c.is_whitespace()), before.is_some_and(|c| !c.is_whitespace())))
    })
}

/// Pair delimiters at the same inline nesting level; a highlight may wrap
/// complete bold, italic or link spans but cannot cross their closing tags.
/// Paragraph, heading, list item and table cell boundaries reset candidates.
pub fn spans(source: &str) -> Vec<HighlightSpan> {
    let mut protected = 0usize;
    let mut inline = 0usize;
    let mut opens: Vec<usize> = Vec::new();
    let mut result = Vec::new();
    for (event, range) in Parser::new_ext(source, super::document_options()).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(_) | Tag::Image { .. } | Tag::HtmlBlock) => { protected += 1; opens.clear(); }
            Event::End(TagEnd::CodeBlock | TagEnd::Image | TagEnd::HtmlBlock) => protected = protected.saturating_sub(1),
            Event::Start(Tag::Strong | Tag::Emphasis | Tag::Strikethrough | Tag::Link { .. }) => { inline += 1; }
            Event::End(TagEnd::Strong | TagEnd::Emphasis | TagEnd::Strikethrough | TagEnd::Link) => {
                opens.truncate(inline);
                inline = inline.saturating_sub(1);
            }
            Event::Start(_) | Event::End(_) | Event::SoftBreak | Event::HardBreak | Event::InlineHtml(_) | Event::Html(_) => { opens.clear(); }
            Event::Text(value) if protected == 0 && source.get(range.clone()) == Some(value.as_ref()) => {
                for (at, can_open, can_close) in delimiters(source, range) {
                    if opens.len() > inline && opens[inline] != usize::MAX && can_close && at > opens[inline]+2 {
                        let start = opens[inline];
                        result.push(HighlightSpan{open:start..start+2,body:start+2..at,close:at..at+2});
                        opens[inline] = usize::MAX;
                    } else if can_open {
                        opens.resize(inline+1, usize::MAX);
                        opens[inline] = at;
                    }
                }
            }
            _ => {}
        }
    }
    result.sort_by_key(|span| span.open.start);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn nested_highlight_preserves_complete_emphasis_and_links() {
        let source = "==**bold** and *italic*==, **before ==inside== after**. ==a [link](https://a)==";
        assert_eq!(spans(source).iter().map(|s| &source[s.body.clone()]).collect::<Vec<_>>(), vec!["**bold** and *italic*", "inside", "a [link](https://a)"]);
        assert!(spans("**a ==b** c==").is_empty());
    }
    #[test]
    fn literal_highlight_is_unicode_safe_and_does_not_touch_protected_syntax() {
        let source = "==中文== and ==hello==\n\n`==code==` \\==escaped== [==label==](https://a/==url==) ![==alt==](image.png)\n\n```text\n==fenced==\n```\n\n== no == ===no=== ==unclosed";
        let found = spans(source);
        assert_eq!(found.iter().map(|span| &source[span.body.clone()]).collect::<Vec<_>>(), vec!["中文", "hello", "label"]);
        for s in found { assert_eq!(&source[s.open], "=="); assert_eq!(&source[s.close], "=="); }
    }
}

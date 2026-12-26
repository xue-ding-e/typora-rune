use std::ops::Range;

use rune::{Mark, MarkRange, TextEdit};

/// Human-readable heading label for the outline: strips emphasis/strike/code
/// markers and reduces links/images to their visible text.
/// Remove inline HTML/XML-like tags while retaining their text content.
pub fn strip_inline_html_tags(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let after = &rest[start..];
        if let Some(end) = after.find('>') {
            let tag = &after[1..end];
            if tag.starts_with('/')
                || tag.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                || tag.starts_with('!')
            {
                rest = &after[end + 1..];
                continue;
            }
        }
        out.push('<');
        rest = &after[1..];
    }
    out.push_str(rest);
    out
}

pub fn plain_outline_title(raw: &str) -> String {
    let mut out = String::new();
    let chars: Vec<char> = raw.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        if ch == '\\' && i + 1 < chars.len() {
            out.push(chars[i + 1]);
            i += 2;
            continue;
        }
        if ch == '`' {
            let run = chars[i..].iter().take_while(|c| **c == '`').count();
            i += run;
            continue;
        }
        let is_image = ch == '!' && i + 1 < chars.len() && chars[i + 1] == '[';
        if is_image || ch == '[' {
            let label_start = if is_image { i + 2 } else { i + 1 };
            if let Some(close) = chars[label_start..]
                .iter()
                .position(|c| *c == ']')
                .map(|p| label_start + p)
            {
                let after = close + 1;
                if after < chars.len() && chars[after] == '(' {
                    if let Some(paren) = chars[after..]
                        .iter()
                        .position(|c| *c == ')')
                        .map(|p| after + p)
                    {
                        let label: String = chars[label_start..close].iter().collect();
                        out.push_str(&plain_outline_title(&label));
                        i = paren + 1;
                        continue;
                    }
                }
            }
        }
        if ch == '*' || ch == '~' {
            i += 1;
            continue;
        }
        if ch == '_' {
            let prev_alnum = out.chars().next_back().is_some_and(char::is_alphanumeric);
            let next_alnum = chars.get(i + 1).is_some_and(|c| c.is_alphanumeric());
            if prev_alnum && next_alnum {
                out.push('_');
            }
            i += 1;
            continue;
        }
        out.push(ch);
        i += 1;
    }
    out.trim().to_string()
}

// ─────────────────────── top-level Markdown blocks ───────────────────────

pub fn leading_space_columns(line: &str) -> usize {
    line.chars()
        .take_while(|c| *c == ' ' || *c == '\t')
        .map(|c| if c == '\t' { 4 } else { 1 })
        .sum()
}

fn fence_marker(line: &str) -> Option<(char, usize)> {
    if leading_space_columns(line) > 3 {
        return None;
    }
    let trimmed = line.trim_start_matches([' ', '\t']);
    let first = trimmed.chars().next()?;
    if first != '`' && first != '~' {
        return None;
    }
    let run = trimmed.chars().take_while(|c| *c == first).count();
    // Backtick-fence info strings must not contain another backtick.
    (run >= 3 && (first != '`' || !trimmed[run..].contains('`'))).then_some((first, run))
}

pub fn heading_level(line: &str) -> Option<u8> {
    if leading_space_columns(line) > 3 {
        return None;
    }
    let trimmed = line.trim_start_matches([' ', '\t']);
    let hashes = trimmed.chars().take_while(|c| *c == '#').count();
    if (1..=6).contains(&hashes) && trimmed[hashes..].starts_with(' ') {
        Some(hashes as u8)
    } else {
        None
    }
}

pub fn is_rule(line: &str) -> bool {
    let trimmed = line.trim();
    let Some(first) = trimmed.chars().next() else {
        return false;
    };
    if !matches!(first, '-' | '*' | '_') {
        return false;
    }
    let mut count = 0usize;
    for ch in trimmed.chars() {
        if ch == first {
            count += 1;
        } else if !ch.is_whitespace() {
            return false;
        }
    }
    count >= 3
}

pub fn is_setext_underline(line: &str) -> bool {
    let trimmed = line.trim();
    let Some(first) = trimmed.chars().next() else {
        return false;
    };
    (first == '=' || first == '-') && trimmed.chars().all(|c| c == first)
}

pub fn has_list_marker(line: &str) -> bool {
    let trimmed = line.trim_start_matches([' ', '\t']);
    if trimmed.starts_with("- ") || trimmed.starts_with("* ") || trimmed.starts_with("+ ") {
        return true;
    }
    let digits = trimmed.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits > 0 {
        let rest = &trimmed[digits..];
        if rest.starts_with(". ") || rest.starts_with(") ") {
            return true;
        }
    }
    false
}

pub fn starts_block(line: &str) -> bool {
    if fence_marker(line).is_some()
        || heading_level(line).is_some()
        || is_rule(line)
        || has_list_marker(line)
    {
        return true;
    }
    let trimmed = line.trim_start();
    trimmed.starts_with('>') || trimmed.starts_with('|')
}

/// Use Rune's parser for containers whose boundaries cannot be inferred from
/// prefixes alone (loose lists, lazy quote continuations and indented code).
/// Keep the source indentation and trailing spaces, excluding blank separators.
fn parsed_container_ranges(text: &str, offset: usize) -> Vec<Range<usize>> {
    use rune_markdown::{Event, Options, Parser, Tag};
    let mut depth = 0usize;
    let mut result = Vec::new();
    for (event, range) in Parser::new_ext(&text[offset..], Options::all()).into_offset_iter() {
        match event {
            Event::Start(tag) => {
                if depth == 0 && matches!(tag, Tag::List(_) | Tag::BlockQuote(_) | Tag::CodeBlock(_) | Tag::Table(_)) {
                    let start = offset + range.start;
                    let line_start = text[..start].rfind('\n').map_or(0, |at| at + 1);
                    let start = if text[line_start..start].chars().all(|ch| matches!(ch, ' ' | '\t')) { line_start } else { start };
                    let end = offset + range.end;
                    let source = &text[start..end];
                    let end = source.trim_end_matches(['\r', '\n']).len() + start;
                    if start < end { result.push(start..end); }
                }
                depth += 1;
            }
            Event::End(_) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    result
}

/// Split Markdown into top-level blocks, returning byte ranges in `text`.
/// Code fences, headings, quotes, tables, lists and rules are kept whole;
/// blank lines between blocks stay outside every range so committing an
/// edited block preserves the document's spacing exactly.
pub fn markdown_blocks(text: &str) -> Vec<Range<usize>> {
    let mut lines: Vec<(usize, usize)> = Vec::new();
    let mut pos = 0usize;
    for raw in text.split_inclusive('\n') {
        let mut end = pos + raw.len();
        if raw.ends_with('\n') {
            end -= 1;
        }
        if end > pos && text.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
        lines.push((pos, end));
        pos += raw.len();
    }
    let mut blocks: Vec<Range<usize>> = Vec::new();
    let mut i = 0usize;
    if let Some(front) = super::extensions::front_matter_range(text) {
        let end = text[..front.end].trim_end_matches(['\r', '\n']).len();
        blocks.push(0..end);
        i = lines.iter().take_while(|(start, _)| *start < front.end).count();
    }
    let containers = parsed_container_ranges(text, lines.get(i).map_or(text.len(), |(start, _)| *start));
    let mut containers = containers.into_iter().peekable();
    while i < lines.len() {
        let (start, end) = lines[i];
        let line = &text[start..end];
        if line.trim().is_empty() {
            i += 1;
            continue;
        }
        while containers.peek().is_some_and(|range| range.start < start) { containers.next(); }
        if containers.peek().is_some_and(|range| range.start == start) {
            let range = containers.next().unwrap();
            // The parser may include a final empty line; preserve explicit
            // trailing spaces on the last nonblank line, not the blank line.
            let last = lines.iter().skip(i).take_while(|(ls, _)| *ls < range.end)
                .filter(|(ls, le)| !text[*ls..*le].trim().is_empty()).last().map(|(_, le)| *le).unwrap_or(range.end);
            blocks.push(start..last);
            while i < lines.len() && lines[i].0 < range.end { i += 1; }
            continue;
        }
        if let Some((marker, opening_run)) = fence_marker(line) {
            let mut j = i + 1;
            while j < lines.len() {
                let (ls, le) = lines[j];
                let candidate = &text[ls..le];
                let trimmed = candidate.trim_start_matches([' ', '\t']);
                let run = trimmed.chars().take_while(|c| *c == marker).count();
                j += 1;
                if leading_space_columns(candidate) <= 3
                    && run >= opening_run
                    && trimmed[run..].trim().is_empty()
                {
                    break;
                }
            }
            blocks.push(start..lines[j - 1].1);
            i = j;
            continue;
        }
        if heading_level(line).is_some() || is_rule(line) {
            blocks.push(start..end);
            i += 1;
            continue;
        }
        if line.trim_start().starts_with('>') {
            let mut j = i + 1;
            while j < lines.len() {
                let candidate = &text[lines[j].0..lines[j].1];
                if candidate.trim().is_empty() || !candidate.trim_start().starts_with('>') {
                    break;
                }
                j += 1;
            }
            blocks.push(start..lines[j - 1].1);
            i = j;
            continue;
        }
        if line.trim_start().starts_with('|') {
            let mut j = i + 1;
            while j < lines.len() {
                let candidate = &text[lines[j].0..lines[j].1];
                if !candidate.trim_start().starts_with('|') {
                    break;
                }
                j += 1;
            }
            blocks.push(start..lines[j - 1].1);
            i = j;
            continue;
        }
        if has_list_marker(line) {
            let mut j = i + 1;
            while j < lines.len() {
                let candidate = &text[lines[j].0..lines[j].1];
                if candidate.trim().is_empty() {
                    break;
                }
                if !(has_list_marker(candidate) || leading_space_columns(candidate) >= 2) {
                    break;
                }
                j += 1;
            }
            blocks.push(start..lines[j - 1].1);
            i = j;
            continue;
        }
        let mut j = i + 1;
        while j < lines.len() {
            let candidate = &text[lines[j].0..lines[j].1];
            if candidate.trim().is_empty() {
                break;
            }
            if is_setext_underline(candidate) {
                j += 1;
                break;
            }
            if starts_block(candidate) || containers.peek().is_some_and(|range| range.start == lines[j].0) {
                break;
            }
            j += 1;
        }
        blocks.push(start..lines[j - 1].1);
        i = j;
    }
    blocks
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading(u8),
    Fence,
    List,
    Quote,
    Table,
    Rule,
}

/// Recognize a Setext heading using the actual Markdown parser, returning
/// the level and body range without the underline or newline separator.
pub(crate) fn setext_heading(source: &str) -> Option<(u8, Range<usize>)> {
    let (body, underline) = source.rsplit_once('\n')?;
    if !is_setext_underline(underline) { return None; }
    let level = match rune_markdown::Parser::new_ext(source, rune_markdown::Options::empty()).next()? {
        rune_markdown::Event::Start(rune_markdown::Tag::Heading { level, .. }) => level as u8,
        _ => return None,
    };
    Some((level, 0..body.trim_end_matches('\r').len()))
}

/// Classify a top-level block by its first line.
pub fn block_kind(source: &str) -> BlockKind {
    let first = source.lines().next().unwrap_or("");
    if fence_marker(first).is_some() || leading_space_columns(first) >= 4 {
        BlockKind::Fence
    } else if let Some(level) = heading_level(first) {
        BlockKind::Heading(level)
    } else if let Some((level, _)) = setext_heading(source) {
        BlockKind::Heading(level)
    } else if is_rule(first) {
        BlockKind::Rule
    } else if first.trim_start().starts_with('>') {
        BlockKind::Quote
    } else if first.trim_start().starts_with('|') || (first.contains('|') && matches!(
        rune_markdown::Parser::new_ext(source, rune_markdown::Options::ENABLE_TABLES).next(),
        Some(rune_markdown::Event::Start(rune_markdown::Tag::Table(_)))
    )) {
        BlockKind::Table
    } else if has_list_marker(first) {
        BlockKind::List
    } else {
        BlockKind::Paragraph
    }
}

/// Parse supported inline syntax with Rune's Markdown parser. Only exactly
/// reversible forms enter rich editing; source-only metadata stays untouched.
fn parse_rich_inline(source: &str) -> Option<TextEdit> {
    use rune_markdown::{Event, LinkType, Options, Parser, Tag, TagEnd};
    let mut visible = String::new();
    let mut marks = Vec::new();
    let mut stack: Vec<(Mark, usize)> = Vec::new();
    let close = |expected: &Mark, at: usize, stack: &mut Vec<(Mark, usize)>| -> Option<MarkRange> {
        let (mark, from) = stack.pop()?;
        if !mark.same_kind(expected) || from == at { return None; }
        Some(MarkRange::new(from..at, mark))
    };
    for (event, range) in Parser::new_inline(source, Options::ENABLE_STRIKETHROUGH | Options::ENABLE_MATH).into_offset_iter() {
        let start = visible.len();
        match event {
            Event::Start(Tag::Link { link_type: LinkType::Inline, dest_url, title, .. }) if title.is_empty() && valid_rich_link(&dest_url) => stack.push((Mark::Link(dest_url.into_owned()), start)),
            Event::Start(Tag::Strong) => stack.push((Mark::Bold, start)),
            Event::Start(Tag::Emphasis) => stack.push((Mark::Italic, start)),
            Event::Start(Tag::Strikethrough) => stack.push((Mark::Strike, start)),
            Event::End(TagEnd::Link) => marks.push(close(&Mark::Link(String::new()), start, &mut stack)?),
            Event::End(TagEnd::Strong) => marks.push(close(&Mark::Bold, start, &mut stack)?),
            Event::End(TagEnd::Emphasis) => marks.push(close(&Mark::Italic, start, &mut stack)?),
            Event::End(TagEnd::Strikethrough) => marks.push(close(&Mark::Strike, start, &mut stack)?),
            Event::InlineHtml(value) if value.as_ref() == "<u>" => stack.push((Mark::Underline, start)),
            Event::InlineHtml(value) if value.as_ref() == "</u>" => marks.push(close(&Mark::Underline, start, &mut stack)?),
            Event::Text(value) => visible.push_str(&value),
            Event::Code(value) => { visible.push_str(&value); marks.push(MarkRange::new(start..visible.len(), Mark::Code)); }
            Event::SoftBreak | Event::HardBreak => visible.push_str(&source[range]),
            _ => return None,
        }
    }
    stack.is_empty().then(|| TextEdit::from_parts(visible, marks, Vec::new()).rich())
}

pub(crate) fn valid_rich_link(destination: &str) -> bool {
    if destination.is_empty() || destination.chars().any(|ch| ch.is_whitespace() || ch.is_control() || matches!(ch, '<' | '>' | '\\' | '"')) { return false; }
    // CommonMark permits balanced parentheses in an unbracketed destination.
    let mut depth = 0usize;
    for ch in destination.chars() {
        match ch {
            '(' => { depth += 1; if depth > 32 { return false; } }
            ')' => { if depth == 0 { return false; } depth -= 1; }
            _ => {}
        }
    }
    if depth != 0 { return false; }
    let scheme = destination.split(['/', '?', '#']).next().unwrap_or("");
    match scheme.split_once(':') {
        None => true,
        Some((name, _)) => matches!(name.to_ascii_lowercase().as_str(), "http" | "https" | "mailto" | "tel" | "ftp" | "file"),
    }
}

pub fn markdown_to_rich_edit(source: &str) -> TextEdit {
    parse_rich_inline(source).unwrap_or_else(|| TextEdit::new(source).rich())
}

/// Rich editing must neither hide unsupported markup nor normalize a source
/// form that cannot be serialized without changing its original bytes.
pub fn can_edit_as_rich(source: &str) -> bool {
    super::extensions::front_matter_range(source).is_none()
        && parse_rich_inline(source).is_some_and(|edit| markdown_from_rich_edit(&edit) == source)
}

pub fn markdown_from_rich_edit(edit: &TextEdit) -> String {
    markdown_from_rich_edit_with_selection(edit).0
}

/// Serialize marks and translate the visible selection to source byte offsets.
/// At a mark boundary the caret stays inside the marker pair.
pub fn markdown_from_rich_edit_with_selection(edit: &TextEdit) -> (String, usize, usize) {
    struct MarkerEvent {
        opening: bool,
        marker: String,
        span_len: usize,
        link: bool,
        rank: u8,
    }
    let mut events: std::collections::BTreeMap<usize, Vec<MarkerEvent>> =
        std::collections::BTreeMap::new();
    // Markdown delimiters require properly nested intervals. Split a crossing
    // emphasis span at the enclosing span's end; use an alternate delimiter on
    // its continuation so adjacent asterisks cannot merge into one run.
    let mut spans: Vec<(MarkRange, bool)> = Vec::new();
    for mark in edit.marks() {
        let mut cuts: Vec<usize> = edit.marks().iter()
            .filter(|outer| outer.start < mark.start && mark.start < outer.end && outer.end < mark.end)
            .map(|outer| outer.end).collect();
        cuts.sort_unstable(); cuts.dedup(); cuts.push(mark.end);
        let mut start = mark.start;
        for (index, end) in cuts.into_iter().enumerate() {
            if start < end { spans.push((MarkRange::new(start..end, mark.mark.clone()), index % 2 == 1)); }
            start = end;
        }
    }
    for (mark, alternate) in &spans {
        let (open, close) = match &mark.mark {
            Mark::Bold => if *alternate { ("__".into(), "__".into()) } else { ("**".into(), "**".into()) },
            Mark::Italic => if *alternate { ("_".into(), "_".into()) } else { ("*".into(), "*".into()) },
            Mark::Underline => ("<u>".into(), "</u>".into()),
            Mark::Strike => ("~~".into(), "~~".into()),
            Mark::Code => {
                let Some(code) = edit.text.get(mark.start..mark.end) else { continue; };
                let run = code.split(|ch| ch != '`').map(str::len).max().unwrap_or(0);
                let fence = "`".repeat(run + 1);
                // CommonMark strips exactly one space from both ends when
                // the span begins and ends with spaces and is not all spaces.
                let pad = code.starts_with('`') || code.ends_with('`')
                    || (code.starts_with(' ') && code.ends_with(' ') && !code.chars().all(|ch| ch == ' '));
                if pad { (format!("{fence} "), format!(" {fence}")) } else { (fence.clone(), fence) }
            },
            Mark::Link(url) if valid_rich_link(url) => ("[".into(), format!("]({url})")),
            _ => continue,
        };
        let link = matches!(mark.mark, Mark::Link(_));
        let rank = match mark.mark { Mark::Underline => 5, Mark::Strike => 4, Mark::Bold => 3, Mark::Italic => 2, Mark::Code => 1, _ => 0 };
        if mark.start < mark.end && mark.end <= edit.text.len() {
            let span_len = mark.end - mark.start;
            events.entry(mark.start).or_default().push(MarkerEvent {
                opening: true,
                marker: open,
                span_len,
                link,
                rank,
            });
            events.entry(mark.end).or_default().push(MarkerEvent {
                opening: false,
                marker: close,
                span_len,
                link,
                rank,
            });
        }
    }
    let mut output = String::with_capacity(edit.text.len() + events.len() * 4);
    let mut cursor = 0usize;
    let mut selection = [None, None];
    let targets = [edit.anchor, edit.focus].map(|mut offset| {
        offset = offset.min(edit.text.len());
        while !edit.text.is_char_boundary(offset) { offset -= 1; }
        offset
    });
    // Escape literal label punctuation, but not inside code spans. Map the
    // visible caret as each source byte sequence is emitted, including escapes.
    let append_text = |output: &mut String, selection: &mut [Option<usize>; 2], from: usize, to: usize| {
        for (local, ch) in edit.text[from..to].char_indices() {
            let at = from + local;
            for (idx, target) in targets.iter().enumerate() {
                if selection[idx].is_none() && *target == at { selection[idx] = Some(output.len()); }
            }
            if matches!(ch, '[' | ']' | '\\') {
                let within = |m: &MarkRange| m.start <= at && at < m.end;
                if edit.marks().iter().any(|m| within(m) && matches!(m.mark, Mark::Link(_)))
                    && !edit.marks().iter().any(|m| within(m) && m.mark == Mark::Code)
                { output.push('\\'); }
            }
            output.push(ch);
        }
    };
    for (position, mut markers) in events {
        if position >= cursor && position <= edit.text.len() {
            append_text(&mut output, &mut selection, cursor, position);
            // Close inner spans first and open outer spans first at a shared
            // byte, preserving nested Markdown instead of crossing marks.
            markers.sort_by(|a, b| match (a.opening, b.opening) {
                (false, true) => std::cmp::Ordering::Less,
                (true, false) => std::cmp::Ordering::Greater,
                (true, true) => b
                    .span_len
                    .cmp(&a.span_len)
                    .then_with(|| b.link.cmp(&a.link))
                    .then_with(|| b.rank.cmp(&a.rank)),
                (false, false) => a
                    .span_len
                    .cmp(&b.span_len)
                    .then_with(|| a.link.cmp(&b.link))
                    .then_with(|| a.rank.cmp(&b.rank)),
            });
            let boundary = output.len();
            let has_closing = markers.iter().any(|event| !event.opening);
            for event in markers {
                output.push_str(&event.marker);
            }
            for (idx, target) in targets.iter().enumerate() {
                if selection[idx].is_none() && *target == position {
                    // A selection beginning here should exclude opening markers;
                    // a selection ending here should exclude closing markers.
                    selection[idx] = Some(if targets[0] == targets[1] {
                        if has_closing { boundary } else { output.len() }
                    } else if *target == targets[0].min(targets[1]) {
                        output.len()
                    } else {
                        boundary
                    });
                }
            }
            cursor = position;
        }
    }
    append_text(&mut output, &mut selection, cursor, edit.text.len());
    for selected in &mut selection { if selected.is_none() { *selected = Some(output.len()); } }
    (output, selection[0].unwrap_or(0), selection[1].unwrap_or(0))
}

/// Vertical spacing for top-level blocks, in logical pixels.
/// Used to reconstruct collapsed margins between separately rendered blocks.
pub fn block_margins(kind: BlockKind) -> (f32, f32) {
    match kind {
        BlockKind::Paragraph => (0.0, 24.0),
        BlockKind::Heading(1) => (0.0, 24.0),
        BlockKind::Heading(2) => (34.0, 24.0),
        BlockKind::Heading(3) => (30.0, 24.0),
        BlockKind::Heading(4) | BlockKind::Heading(5) => (24.0, 24.0),
        BlockKind::Heading(_) => (24.0, 12.0),
        BlockKind::Fence => (16.0, 20.0),
        BlockKind::Table => (12.0, 16.0),
        BlockKind::List => (8.0, 12.0),
        BlockKind::Quote => (16.0, 16.0),
        BlockKind::Rule => (32.0, 32.0),
    }
}

/// Count words the way a bilingual editor needs: every CJK ideograph is one
/// word, and runs of Latin letters/digits count as one word each.
pub fn word_count(text: &str) -> usize {
    let mut count = 0usize;
    let mut in_word = false;
    for ch in text.chars() {
        let cjk = matches!(
            ch as u32,
            0x3400..=0x4DBF
                | 0x4E00..=0x9FFF
                | 0xF900..=0xFAFF
                | 0x20000..=0x2FA1F
        );
        if cjk {
            count += 1;
            in_word = false;
        } else if ch.is_alphanumeric() || ch == '_' {
            if !in_word {
                count += 1;
                in_word = true;
            }
        } else {
            in_word = false;
        }
    }
    count
}

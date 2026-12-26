//! Standalone, dependency-free HTML export for Typora Rune documents.
//! Covers the Markdown subset the editor renders: headings, paragraphs,
//! emphasis, links, code, lists/tasks, quotes, GFM tables, rules, local images
//! (embedded as data URIs) and TeX math kept as readable source.

pub mod html;
pub mod pdf;
pub mod highlight;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};


fn escape_html(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(ch),
        }
    }
    out
}

fn escape_attr(text: &str) -> String {
    escape_html(text).replace('\n', " ")
}

fn base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((n >> 6) & 63) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(n & 63) as usize] as char
        } else {
            '='
        });
    }
    out
}

fn image_src(dest: &str, base_dir: Option<&Path>) -> String {
    if dest.starts_with("data:")
        || dest.starts_with("http://")
        || dest.starts_with("https://")
        || dest.starts_with("//")
    {
        return dest.to_string();
    }
    let candidate = Path::new(dest);
    let path = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        base_dir.unwrap_or_else(|| Path::new(".")).join(candidate)
    };
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("svg") => "image/svg+xml",
        Some("bmp") => "image/bmp",
        _ => return dest.to_string(),
    };
    let Ok(bytes) = std::fs::read(&path) else { return dest.to_string(); };
    format!("data:{mime};base64,{}", base64(&bytes))
}

/// Only permit inert navigation targets. The parser has already decoded
/// entities and escapes, so check the actual destination and normalize ASCII
/// control characters browsers ignore in scheme names.
fn safe_link(destination: &str) -> bool {
    let normalized: String = destination.trim().chars().filter(|c| !c.is_ascii_control()).collect();
    let scheme = normalized.split(['/', '?', '#']).next().unwrap_or("");
    match scheme.split_once(':') {
        None => true,
        Some((name, _)) => matches!(name.to_ascii_lowercase().as_str(), "http" | "https" | "mailto" | "tel" | "ftp" | "file"),
    }
}

/// Render one Markdown document using the same parser as the editor, including
/// reference definitions, nested blocks, source-aware TOC and footnotes. The
/// inline entry point uses the same event writer for unit tests.
struct HtmlContext<'a> {
    base: Option<&'a Path>,
    source: &'a str,
    headings: Vec<(u8, String, usize)>,
    numbers: std::collections::BTreeMap<String, usize>,
    has_toc: bool,
    anchors: Vec<String>,
    hard_breaks: bool,
    auto_links: bool,
    markdown_highlight: bool,
    dark: bool,
}

/// MathML is rendered by modern browsers without JavaScript or remote assets.
/// The converter has a bounded expansion policy; unsupported input stays as
/// escaped TeX rather than disappearing from the exported document.
fn math_html(tex: &str, display: bool) -> String {
    use math_core::{LatexToMathML, MathCoreConfig, MathDisplay, MaxExpansions};
    let class = if display { "math-display" } else { "math-inline" };
    let fallback = || format!("<span class=\"{class}\">{}{}{}</span>", if display { "$$" } else { "$" }, escape_html(tex), if display { "$$" } else { "$" });
    if tex.len() > 16 * 1024 { return fallback(); }
    // Bound explicit nesting before invoking the external parser.
    let mut depth = 0usize;
    for ch in tex.chars() {
        if ch == '{' { depth += 1; if depth > 64 { return fallback(); } }
        else if ch == '}' { depth = depth.saturating_sub(1); }
    }
    let config = MathCoreConfig { annotation: true, max_expansions: MaxExpansions(256), ..Default::default() };
    let Ok(converter) = LatexToMathML::new(config, vec![]) else { return fallback(); };
    let Ok(result) = converter.convert_with_local_state(tex, if display { MathDisplay::Block } else { MathDisplay::Inline }) else { return fallback(); };
    format!("<span class=\"{class}\">{}</span>", result.mathml)
}

fn render_events<'a>(events: impl Iterator<Item = (rune_markdown::Event<'a>, std::ops::Range<usize>)>, ctx: &HtmlContext<'_>) -> String {
    use rune_markdown::{Alignment, BlockQuoteKind, CodeBlockKind, Event, Tag, TagEnd};
    let mut out = String::new();
    let mut links = Vec::new();
    let mut image: Option<(String, String, String, usize)> = None;
    let mut code: Option<(String, String)> = None;
    let mut tables: Vec<(Vec<Alignment>, bool, usize)> = Vec::new();
    let mut depth = 0usize;
    let mut events = events.peekable();
    let mut highlights = std::collections::BTreeMap::new();
    if ctx.markdown_highlight {
        for span in crate::markdown::highlight::spans(ctx.source) {
            highlights.insert(span.open.start, "<mark>");
            highlights.insert(span.close.start, "</mark>");
        }
    }
    while let Some((event, span)) = events.next() {
        if let Some((lang, body)) = code.as_mut() {
            match event {
                Event::End(TagEnd::CodeBlock) => {
                    // The same pinned native Mermaid engine used by the live
                    // editor emits a static SVG. Embed as an image to prevent
                    // SVG content from becoming active HTML in exported files.
                    let diagram = if lang.eq_ignore_ascii_case("mermaid") {
                        rune_mermaid::render_svg_bare(body, &rune_mermaid::DiagramStyle::neutral(ctx.dark))
                    } else { None };
                    if let Some(svg) = diagram {
                        let _ = write!(out, "<figure class=\"mermaid-diagram\"><img alt=\"Mermaid diagram\" src=\"data:image/svg+xml;base64,{}\"></figure>", base64(svg.as_bytes()));
                    } else {
                        let class = if lang.is_empty() { String::new() } else { format!(" class=\"language-{}\"", escape_attr(lang)) };
                        let _ = write!(out, "<pre><code{class}>{}</code></pre>", highlight_code(body.trim_end_matches('\n'), lang));
                    }
                    code = None;
                    depth = depth.saturating_sub(1);
                    if depth == 0 { out.push('\n'); }
                }
                Event::Text(value) => body.push_str(&value),
                _ => {}
            }
            continue;
        }
        if let Some((dest, title, alt, image_depth)) = image.as_mut() {
            match event {
                Event::Start(Tag::Image { .. }) => *image_depth += 1,
                Event::End(TagEnd::Image) if *image_depth > 0 => *image_depth -= 1,
                Event::End(TagEnd::Image) => {
                    let src = image_src(dest, ctx.base);
                    if safe_link(&src) || src.starts_with("data:image/") {
                        let _ = write!(out, "<img src=\"{}\" alt=\"{}\"", escape_attr(&src), escape_attr(alt));
                        if !title.is_empty() { let _ = write!(out, " title=\"{}\"", escape_attr(title)); }
                        out.push('>');
                    } else { out.push_str(&escape_html(alt)); }
                    image = None;
                }
                Event::Text(value) | Event::Code(value) => alt.push_str(&value),
                Event::SoftBreak | Event::HardBreak => alt.push(' '),
                _ => {}
            }
            continue;
        }
        match event {
            Event::Start(Tag::Paragraph) if depth == 0 && ctx.source.get(span.clone()).is_some_and(|raw| raw.trim().eq_ignore_ascii_case("[toc]")) => {
                let toc = crate::markdown::extensions::toc_markdown(ctx.source);
                out.push_str("<nav class=\"table-of-contents\">");
                out.push_str(&render_document(&toc, ctx.base, ctx.hard_breaks, ctx.dark, ctx.auto_links, ctx.markdown_highlight));
                out.push_str("</nav>\n");
                // A standalone [TOC] is a single parsed paragraph.
                for (event, _) in events.by_ref() { if matches!(event, Event::End(TagEnd::Paragraph)) { break; } }
            }
            Event::Start(Tag::Paragraph) => { out.push_str("<p>"); depth += 1; }
            Event::End(TagEnd::Paragraph) => { out.push_str("</p>"); depth = depth.saturating_sub(1); if depth == 0 { out.push('\n'); } }
            Event::Start(Tag::Heading { level, .. }) => {
                let heading = if depth == 0 { ctx.headings.iter().enumerate().find(|(_, h)| h.2 == span.start) } else { None };
                if let Some((index, _)) = heading {
                    if ctx.has_toc { let _ = write!(out, "<span id=\"rune-toc-{index}\"></span>"); }
                }
                let _ = write!(out, "<h{}", level as u8);
                if let Some((index, _)) = heading { let _ = write!(out, " id=\"{}\"", escape_attr(&ctx.anchors[index])); }
                out.push('>'); depth += 1;
            }
            Event::End(TagEnd::Heading(level)) => { let _ = write!(out, "</h{}>", level as u8); depth = depth.saturating_sub(1); if depth == 0 { out.push('\n'); } }
            Event::Start(Tag::BlockQuote(kind)) => {
                if let Some(kind) = kind {
                    let label = match kind { BlockQuoteKind::Note => "NOTE", BlockQuoteKind::Tip => "TIP", BlockQuoteKind::Important => "IMPORTANT", BlockQuoteKind::Warning => "WARNING", BlockQuoteKind::Caution => "CAUTION" };
                    let _ = write!(out, "<aside class=\"alert alert-{}\"><strong>{label}</strong>", label.to_ascii_lowercase());
                } else { out.push_str("<blockquote>"); }
                depth += 1;
            }
            Event::End(TagEnd::BlockQuote(kind)) => { out.push_str(if kind.is_some() { "</aside>" } else { "</blockquote>" }); depth = depth.saturating_sub(1); if depth == 0 { out.push('\n'); } }
            Event::Start(Tag::List(start)) => {
                match start { Some(1) => out.push_str("<ol>"), Some(n) => { let _ = write!(out, "<ol start=\"{n}\">"); }, None => out.push_str("<ul>") }
                depth += 1;
            }
            Event::End(TagEnd::List(ordered)) => { out.push_str(if ordered { "</ol>" } else { "</ul>" }); depth = depth.saturating_sub(1); if depth == 0 { out.push('\n'); } }
            Event::Start(Tag::Item) => {
                if let Some((Event::TaskListMarker(checked), _)) = events.peek() {
                    let _ = write!(out, "<li class=\"task-item\"><input type=\"checkbox\" disabled{}> ", if *checked { " checked" } else { "" });
                    events.next();
                } else { out.push_str("<li>"); }
                depth += 1;
            }
            Event::End(TagEnd::Item) => { out.push_str("</li>"); depth = depth.saturating_sub(1); }
            Event::TaskListMarker(checked) => { let _ = write!(out, "<input type=\"checkbox\" disabled{}> ", if checked { " checked" } else { "" }); }
            Event::Start(Tag::Table(aligns)) => { out.push_str("<table>"); tables.push((aligns, true, 0)); depth += 1; }
            Event::Start(Tag::TableHead) => { out.push_str("<thead><tr>"); if let Some(table) = tables.last_mut() { table.1 = true; table.2 = 0; } }
            Event::End(TagEnd::TableHead) => { out.push_str("</tr></thead><tbody>"); if let Some(table) = tables.last_mut() { table.1 = false; } }
            Event::Start(Tag::TableRow) => { out.push_str("<tr>"); if let Some(table) = tables.last_mut() { table.2 = 0; } }
            Event::End(TagEnd::TableRow) => out.push_str("</tr>"),
            Event::Start(Tag::TableCell) => {
                if let Some((aligns, header, column)) = tables.last_mut() {
                    let align = match aligns.get(*column) { Some(Alignment::Right) => "right", Some(Alignment::Center) => "center", _ => "left" };
                    let _ = write!(out, "<{} style=\"text-align:{align}\">", if *header { "th" } else { "td" });
                    *column += 1;
                }
            }
            Event::End(TagEnd::TableCell) => { out.push_str(if tables.last().is_some_and(|t| t.1) { "</th>" } else { "</td>" }); }
            Event::End(TagEnd::Table) => { out.push_str("</tbody></table>"); tables.pop(); depth = depth.saturating_sub(1); if depth == 0 { out.push('\n'); } }
            Event::Start(Tag::CodeBlock(kind)) => {
                let lang = match kind { CodeBlockKind::Fenced(info) => info.split_whitespace().next().unwrap_or("").to_string(), CodeBlockKind::Indented => String::new() };
                code = Some((lang, String::new())); depth += 1;
            }
            Event::Start(Tag::FootnoteDefinition(label)) => {
                if let Some(number) = ctx.numbers.get(label.as_ref()) { let _ = write!(out, "<div class=\"footnote\" id=\"rune-footnote-{number}\"><sup>{number}</sup> "); }
                else { let _ = write!(out, "<div class=\"footnote\">{} ", escape_html(&label)); }
                depth += 1;
            }
            Event::End(TagEnd::FootnoteDefinition) => { out.push_str("</div>"); depth = depth.saturating_sub(1); if depth == 0 { out.push('\n'); } }
            Event::FootnoteReference(label) => {
                if let Some(number) = ctx.numbers.get(label.as_ref()) { let _ = write!(out, "<sup><a href=\"#rune-footnote-{number}\">{number}</a></sup>"); }
                else { let _ = write!(out, "[^{}]", escape_html(&label)); }
            }
            Event::Rule => { out.push_str("<hr>"); if depth == 0 { out.push('\n'); } }
            Event::Start(Tag::Emphasis) => out.push_str("<em>"),
            Event::End(TagEnd::Emphasis) => out.push_str("</em>"),
            Event::Start(Tag::Strong) => out.push_str("<strong>"),
            Event::End(TagEnd::Strong) => out.push_str("</strong>"),
            Event::Start(Tag::Strikethrough) => out.push_str("<del>"),
            Event::End(TagEnd::Strikethrough) => out.push_str("</del>"),
            Event::Start(Tag::Link { dest_url, title, link_type, .. }) => {
                let explicit = link_type != rune_markdown::LinkType::Autolink || ctx.source.get(span.clone()).is_some_and(|raw| raw.starts_with('<'));
                let safe = safe_link(&dest_url) && (ctx.auto_links || explicit);
                links.push(safe);
                if safe {
                    let _ = write!(out, "<a href=\"{}\"", escape_attr(&dest_url));
                    if !title.is_empty() { let _ = write!(out, " title=\"{}\"", escape_attr(&title)); }
                    out.push('>');
                }
            }
            Event::End(TagEnd::Link) => { if links.pop() == Some(true) { out.push_str("</a>"); } }
            Event::Start(Tag::Image { dest_url, title, .. }) => { image = Some((dest_url.into_owned(), title.into_owned(), String::new(), 0)); }
            Event::Text(value) => {
                if ctx.markdown_highlight && ctx.source.get(span.clone()) == Some(value.as_ref()) {
                    let mut at = span.start;
                    for (&marker, tag) in highlights.range(span.start..span.end) {
                        if marker + 2 > span.end { continue; }
                        out.push_str(&escape_html(&ctx.source[at..marker]));
                        out.push_str(tag);
                        at = marker + 2;
                    }
                    out.push_str(&escape_html(&ctx.source[at..span.end]));
                } else { out.push_str(&escape_html(&value)); }
            },
            Event::Code(value) => { let _ = write!(out, "<code>{}</code>", escape_html(&value)); }
            Event::InlineMath(value) => out.push_str(&math_html(&value, false)),
            Event::DisplayMath(value) => out.push_str(&math_html(&value, true)),
            Event::SoftBreak if ctx.hard_breaks => out.push_str("<br>\n"),
            Event::SoftBreak => out.push(' '),
            Event::HardBreak => out.push_str("<br>\n"),
            Event::InlineHtml(value) | Event::Html(value) => {
                // Never interpret arbitrary user HTML; permit exact formatting tags only.
                if matches!(value.as_ref(), "<u>" | "</u>" | "<mark>" | "</mark>" | "<sub>" | "</sub>" | "<sup>" | "</sup>" | "<br>" | "<br/>") { out.push_str(&value); }
                else if !value.starts_with("<!--") { out.push_str(&escape_html(&value)); }
            }
            _ => {}
        }
    }
    out
}

fn parser_options() -> rune_markdown::Options {
    use rune_markdown::Options;
    Options::all() - Options::ENABLE_SMART_PUNCTUATION - Options::ENABLE_HEADING_ATTRIBUTES
}

fn render_document(source: &str, base: Option<&Path>, hard_breaks: bool, dark: bool, auto_links: bool, markdown_highlight: bool) -> String {
    use rune_markdown::{Event, Parser, Tag, TagEnd};
    let source = &source[crate::markdown::extensions::front_matter_range(source).map_or(0, |range| range.end)..];
    let mut depth = 0usize;
    let mut has_toc = false;
    let parsed: Vec<_> = Parser::new_ext(source, parser_options()).into_offset_iter().collect();
    for (event, range) in &parsed {
        match event {
            Event::Start(Tag::Paragraph) if depth == 0 && source.get(range.clone()).is_some_and(|raw| raw.trim().eq_ignore_ascii_case("[toc]")) => has_toc = true,
            Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::Item | Tag::FootnoteDefinition(_)) => depth += 1,
            Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item | TagEnd::FootnoteDefinition) => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    let headings = crate::markdown::extensions::parsed_headings(source);
    let anchors = crate::markdown::extensions::heading_anchors(headings.iter().map(|(_, title, _)| title.as_str()));
    let ctx = HtmlContext { base, source, headings, anchors, numbers: crate::markdown::extensions::footnote_numbers(source), has_toc, hard_breaks, auto_links, markdown_highlight, dark };
    render_events(parsed.into_iter(), &ctx)
}

#[cfg(test)]
fn render_inline(text: &str, base: Option<&Path>) -> String {
    let ctx = HtmlContext { base, source: text, headings: Vec::new(), anchors: Vec::new(), numbers: Default::default(), has_toc: false, hard_breaks: false, auto_links: true, markdown_highlight: false, dark: false };
    render_events(rune_markdown::Parser::new_inline(text, parser_options()).into_offset_iter(), &ctx)
}

/// Lightweight dependency-free syntax colouring for exported/printed code
/// blocks. Unknown languages stay fully escaped plain text.
fn highlight_code(code: &str, lang: &str) -> String {
    let lang = lang.to_ascii_lowercase();
    let (keywords, types, line_comment, hash_comment): (&[&str], &[&str], bool, bool) = match lang.as_str() {
        "rust" | "rs" => (
            &["fn", "let", "mut", "pub", "impl", "struct", "enum", "trait", "use", "mod", "crate", "super", "self", "Self", "if", "else", "match", "for", "while", "loop", "in", "return", "break", "continue", "as", "where", "const", "static", "type", "async", "await", "move", "ref", "dyn", "unsafe", "extern", "true", "false"],
            &["i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "usize", "isize", "f32", "f64", "bool", "str", "String", "Vec", "Option", "Result", "Box", "Rc", "Arc", "HashMap", "Path", "PathBuf"],
            true, false,
        ),
        "js" | "javascript" | "jsx" | "ts" | "typescript" | "tsx" => (
            &["function", "const", "let", "var", "return", "if", "else", "for", "while", "do", "switch", "case", "break", "continue", "class", "extends", "new", "this", "super", "import", "export", "from", "default", "async", "await", "try", "catch", "finally", "throw", "typeof", "instanceof", "in", "of", "yield", "interface", "type", "enum", "implements", "public", "private", "readonly", "static", "void", "true", "false", "null", "undefined"],
            &["string", "number", "boolean", "any", "unknown", "never", "Promise", "Array", "Map", "Set", "Object", "Record", "Partial"],
            true, false,
        ),
        "python" | "py" => (
            &["def", "class", "return", "if", "elif", "else", "for", "while", "in", "not", "and", "or", "is", "import", "from", "as", "with", "try", "except", "finally", "raise", "pass", "break", "continue", "lambda", "yield", "async", "await", "global", "nonlocal", "del", "assert", "True", "False", "None"],
            &["int", "float", "str", "bool", "list", "dict", "set", "tuple", "bytes", "object", "Any", "Optional", "self"],
            false, true,
        ),
        "json" | "jsonc" => (
            &["true", "false", "null"],
            &[],
            false, false,
        ),
        "bash" | "sh" | "shell" | "zsh" => (
            &["if", "then", "else", "elif", "fi", "for", "while", "do", "done", "case", "esac", "in", "function", "return", "exit", "export", "local", "readonly", "set", "unset", "echo", "cd", "source"],
            &[],
            false, true,
        ),
        "ps1" | "powershell" => (
            &["function", "param", "if", "else", "elseif", "foreach", "for", "while", "switch", "return", "throw", "try", "catch", "finally", "begin", "process", "end", "class", "enum", "using", "filter", "true", "false", "null"],
            &[],
            false, true,
        ),
        "css" | "scss" => (
            &["important", "media", "import", "keyframes", "font-face", "supports", "root", "from", "to"],
            &[],
            false, false,
        ),
        _ => return escape_html(code),
    };
    let bytes = code.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(code.len() + code.len() / 3);
    let mut i = 0usize;
    let push_span = |out: &mut String, class: &str, text: &str| {
        out.push_str("<span class=\"");
        out.push_str(class);
        out.push_str("\">");
        out.push_str(&escape_html(text));
        out.push_str("</span>");
    };
    while i < len {
        let b = bytes[i];
        // Line comments.
        if (line_comment && b == b'/' && bytes.get(i + 1) == Some(&b'/'))
            || (hash_comment && b == b'#')
            || (lang.as_str() == "jsonc" && b == b'/' && bytes.get(i + 1) == Some(&b'/'))
        {
            let start = i;
            while i < len && bytes[i] != b'\n' { i += 1; }
            push_span(&mut out, "tok-com", &code[start..i]);
            continue;
        }
        // Block comments.
        if (line_comment || lang == "css" || lang == "scss") && b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let start = i;
            i += 2;
            while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') { i += 1; }
            i = (i + 2).min(len);
            push_span(&mut out, "tok-com", &code[start..i]);
            continue;
        }
        // Strings.
        if matches!(b, b'"' | b'\'' | b'`') {
            let start = i;
            let quote = b;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' { i = (i + 2).min(len); continue; }
                if bytes[i] == quote { i += 1; break; }
                i += 1;
            }
            let text = &code[start..i];
            let mut j = i;
            while j < len && bytes[j].is_ascii_whitespace() { j += 1; }
            let is_key = (lang == "json" || lang == "jsonc" || lang == "css") && bytes.get(j) == Some(&b':');
            push_span(&mut out, if is_key { "tok-key" } else { "tok-str" }, text);
            continue;
        }
        // Numbers.
        if b.is_ascii_digit() {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'.' | b'_' | b'x' | b'X')) { i += 1; }
            push_span(&mut out, "tok-num", &code[start..i]);
            continue;
        }
        // Identifiers / keywords / function calls.
        if b.is_ascii_alphabetic() || b == b'_' || b == b'$' || b >= 0x80 {
            let start = i;
            while i < len && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'$') || bytes[i] >= 0x80) { i += 1; }
            let word = &code[start..i];
            let mut j = i;
            while j < len && bytes[j].is_ascii_whitespace() { j += 1; }
            let class = if keywords.contains(&word) {
                "tok-kw"
            } else if types.contains(&word) {
                "tok-type"
            } else if matches!(bytes.get(j), Some(b'(') | Some(b'!') | Some(b':')) && lang != "json" && lang != "jsonc" {
                "tok-fn"
            } else {
                out.push_str(&escape_html(word));
                continue;
            };
            push_span(&mut out, class, word);
            continue;
        }
        // Everything else is emitted escaped, one UTF-8 scalar at a time.
        let ch = code[i..].chars().next().unwrap_or(' ');
        out.push_str(&escape_html(&ch.to_string()));
        i += ch.len_utf8();
    }
    out
}

fn theme_css(dark: bool) -> &'static str {
    if dark {
        r#"
:root{color-scheme:dark}
html{background:#2D343B}
body{margin:0;background:#2D343B;color:#CCD7DC;font:400 16px/1.65 "Segoe UI","Microsoft YaHei UI","Helvetica Neue",Arial,sans-serif;-webkit-font-smoothing:antialiased}
article{max-width:1000px;margin:0 auto;padding:44px 40px 96px}
h1,h2,h3,h4,h5,h6{color:#EDF3F3;line-height:1.25;margin:1.2em 0 .6em}
h1{font-size:40px;font-weight:400;line-height:44px;letter-spacing:-1.5px;margin-top:0}
h2{font-size:26px;font-weight:700;line-height:30px;letter-spacing:-1px;margin-top:34px}
h3{font-size:18.7px;font-weight:700;line-height:24px;letter-spacing:-1px;margin-top:30px}
h4{font-size:17.9px;font-weight:400;line-height:22px;margin-top:24px}
h5{font-size:15.5px;font-weight:700;line-height:20px}
h6{font-size:14.9px;font-weight:400;line-height:16px;color:#9DACB3}
p{margin:0 0 24px}
a{color:#8BDBCC;text-decoration:underline;text-decoration-color:rgba(224,224,224,.45);text-underline-offset:3px}
strong{font-weight:700;color:#EDF3F3}
em{font-style:italic}
del{text-decoration:line-through;color:#9DACB3}
code{font:400 .875em Consolas,"Cascadia Mono",monospace;background:#232B31;color:#D4E1E6;padding:1px 5px;border-radius:3px}
pre{background:#232B31;border:1px solid #41515A;color:#D4E1E6;padding:16px 26px;margin:16px 0 20px;overflow:auto;font:400 14px/22px Consolas,"Cascadia Mono",monospace}
pre code{background:none;padding:0;font:inherit;color:inherit}
blockquote{margin:16px 0;padding:2px 0 2px 30px;border-left:2px solid #4A5A62;color:#ACBBC2}
blockquote p{margin:0}
.alert{border-left:3px solid;padding:10px 16px;margin:16px 0}.alert p{margin:8px 0 0}.alert-note{border-color:#0969DA}.alert-tip{border-color:#1A7F37}.alert-important{border-color:#8250DF}.alert-warning{border-color:#9A6700}.alert-caution{border-color:#CF222E}.footnote{margin:12px 0}
hr{border:0;border-top:1px solid #4A5A62;margin:32px 0}
ul,ol{padding-left:30px;margin:8px 0 16px}
li{margin:4px 0}
li.task-item{list-style:none;margin-left:-24px}
li.task-item input{margin-right:8px;accent-color:#237871;vertical-align:middle}
table{border-collapse:collapse;width:100%;margin:12px 0 16px;font-size:16px}
th,td{border:1px solid #4A5A62;padding:10px 5px;text-align:left;vertical-align:top}
th{font-weight:700;color:#EDF3F3}
img{display:block;max-width:100%;height:auto;border-radius:4px;margin:24px 0}
.mermaid-diagram{margin:16px 0;text-align:center}.mermaid-diagram img{max-width:100%;height:auto}
.math-inline,.math-display{font-family:Consolas,"Cambria Math",monospace;color:#D9C7FF;background:rgba(141,141,240,.08);border-radius:3px;padding:1px 5px}
.math-display{display:block;text-align:center;padding:18px 12px;margin:16px 0;font-size:15px;white-space:pre-wrap}
footer{max-width:1000px;margin:0 auto;padding:0 40px 36px;color:#7F8790;font-size:12px}
.tok-kw{color:#C792EA}.tok-str{color:#C3E88D}.tok-num{color:#F78C6C}.tok-com{color:#7F848E;font-style:italic}.tok-fn{color:#82AAFF}.tok-type{color:#FFCB6B}.tok-key{color:#82AAFF}
@page{size:A4;margin:15mm 13mm}
@media print{html,body{-webkit-print-color-adjust:exact;print-color-adjust:exact}article{padding-top:18px;padding-bottom:12px}footer{display:none}}
"#
    } else {
        r#"
:root{color-scheme:light}
html{background:#fff}
body{margin:0;background:#fff;color:#273B44;font:400 16px/1.6 "Segoe UI","Microsoft YaHei UI","Helvetica Neue",Arial,sans-serif;-webkit-font-smoothing:antialiased}
article{max-width:1000px;margin:0 auto;padding:44px 40px 96px}
h1,h2,h3,h4,h5,h6{color:#273B44;line-height:1.25;margin:1.2em 0 .6em}
h1{font-size:36px;font-weight:700;line-height:1.25;border-bottom:1px solid #EEEEEE;padding-bottom:10px;margin-top:0}
h2{font-size:28px;font-weight:700;line-height:1.25;border-bottom:1px solid #EEEEEE;padding-bottom:8px;margin-top:32px}
h3{font-size:24px;font-weight:700;line-height:1.25}
h4{font-size:20px;font-weight:400;line-height:1.25}
h5{font-size:16px;font-weight:700}
h6{font-size:14px;font-weight:400;color:#5D7079}
p{margin:0 0 24px}
a{color:#146F73;text-decoration:none}
a:hover{text-decoration:underline}
strong{font-weight:700;color:#273B44}
em{font-style:italic}
del{text-decoration:line-through;color:#999}
code{font:400 .875em Consolas,"Cascadia Mono",monospace;background:#F1F5F6;color:#273B44;padding:1px 5px;border-radius:3px}
pre{background:#F1F5F6;border:1px solid #DFE6E8;color:#273B44;padding:16px 20px;margin:16px 0 20px;overflow:auto;border-radius:3px;font:400 14px/22px Consolas,"Cascadia Mono",monospace}
pre code{background:none;padding:0;font:inherit;color:inherit}
blockquote{margin:16px 0;padding:2px 0 2px 15px;border-left:4px solid #D4DFE1;color:#5D7079}
blockquote p{margin:0}
.alert{border-left:3px solid;padding:10px 16px;margin:16px 0}.alert p{margin:8px 0 0}.alert-note{border-color:#0969DA}.alert-tip{border-color:#1A7F37}.alert-important{border-color:#8250DF}.alert-warning{border-color:#9A6700}.alert-caution{border-color:#CF222E}.footnote{margin:12px 0}
hr{border:0;border-top:1px solid #DFE6E8;margin:32px 0}
ul,ol{padding-left:30px;margin:8px 0 16px}
li{margin:4px 0}
li.task-item{list-style:none;margin-left:-24px}
li.task-item input{margin-right:8px;accent-color:#146F73;vertical-align:middle}
table{border-collapse:collapse;width:100%;margin:12px 0 16px;font-size:16px}
th,td{border:1px solid #D4DFE1;padding:10px 5px;text-align:left;vertical-align:top}
th{font-weight:700;color:#273B44;background:#F1F5F6}
tr:nth-child(2n){background:#F1F5F6}
img{display:block;max-width:100%;height:auto;border-radius:4px;margin:24px 0}
.mermaid-diagram{margin:16px 0;text-align:center}.mermaid-diagram img{max-width:100%;height:auto}
.math-inline,.math-display{font-family:Consolas,"Cambria Math",monospace;color:#5A3E9E;background:#F6F3FF;border-radius:3px;padding:1px 5px}
.math-display{display:block;text-align:center;padding:18px 12px;margin:16px 0;font-size:15px;white-space:pre-wrap}
footer{max-width:1000px;margin:0 auto;padding:0 40px 36px;color:#999;font-size:12px}
.tok-kw{color:#CF222E}.tok-str{color:#0A3069}.tok-num{color:#0550AE}.tok-com{color:#6E7781;font-style:italic}.tok-fn{color:#8250DF}.tok-type{color:#953800}.tok-key{color:#0550AE}
@page{size:A4;margin:15mm 13mm}
@media print{html,body{-webkit-print-color-adjust:exact;print-color-adjust:exact}article{padding-top:18px;padding-bottom:12px}footer{display:none}}
"#
    }
}

/// Match the exported page to the selected reading palette.
pub fn apply_named_theme(html: String, name: crate::theme::ThemeName) -> String {
    use crate::theme::ThemeName;
    let css = match name {
        ThemeName::Parchment => "html,body{background:#FCF5E8;color:#493928;font-family:Georgia,Times New Roman,Liberation Serif,serif}h1,h2,h3,h4,h5,h6{color:#38281C}a{color:#91512C}blockquote{border-color:#CBAC7B;color:#735638}pre,code{background:#F1E5D1}",
        ThemeName::Reed => "html,body{background:#EFF7F2;color:#254438;font-family:Georgia,Cambria,Liberation Serif,serif}h1,h2,h3,h4,h5,h6{color:#143C33}a{color:#146B59}blockquote{border-color:#82AA96;color:#476358}",
        ThemeName::Sky => "html,body{background:#F1F6FC;color:#263E59;font-family:Georgia,Times New Roman,Liberation Serif,serif}h1,h2,h3,h4,h5,h6{color:#1F3450}a{color:#305E97}blockquote{color:#51657E;border-color:#9AAFC7}pre,code{background:#E6EDF7}",
        _ => return html,
    };
    html.replacen("</style>", &format!("{css}\n</style>"), 1)
        .replacen("Exported from Typora Rune · 素白", &format!("Exported from Typora Rune · {}", name.label()), 1)
}

/// Convert Markdown source to a complete standalone HTML document.
pub fn markdown_to_html(markdown: &str, base_dir: Option<&Path>, dark: bool, title_hint: Option<&str>) -> String {
    markdown_to_html_with_breaks(markdown, base_dir, dark, title_hint, false)
}

pub fn markdown_to_html_with_breaks(markdown: &str, base_dir: Option<&Path>, dark: bool, title_hint: Option<&str>, hard_breaks: bool) -> String {
    markdown_to_html_with_options(markdown, base_dir, dark, title_hint, hard_breaks, true, false)
}

pub fn markdown_to_html_with_options(markdown: &str, base_dir: Option<&Path>, dark: bool, title_hint: Option<&str>, hard_breaks: bool, auto_links: bool, markdown_highlight: bool) -> String {
    let normalized = markdown.replace("\r\n", "\n").replace('\r', "\n");
    let body = render_document(&normalized, base_dir, hard_breaks, dark, auto_links, markdown_highlight);
    let title = crate::markdown::extensions::parsed_headings(&normalized).into_iter().find(|(level, _, _)| *level == 1).map(|(_, title, _)| title)
        .or_else(|| title_hint.map(str::to_string))
        .unwrap_or_else(|| "Typora Rune Export".into());
    format!(
        "<!doctype html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<meta name=\"generator\" content=\"Typora Rune\">\n<title>{}</title>\n<style>{}\n</style>\n</head>\n<body>\n<article class=\"markdown-body\">\n{}</article>\n<footer>Exported from Typora Rune · {}</footer>\n</body>\n</html>\n",
        escape_html(&title),
        theme_css(dark),
        body,
        if dark { crate::theme::ThemeName::Ink } else { crate::theme::ThemeName::Pearl }.label()
    )
}

// ───────────────────────────── PDF printing ─────────────────────────────

/// Render Markdown to an HTML fragment (no document shell or styles) for
/// "Copy as HTML Code". Local images are embedded as data URIs.
#[cfg(test)]
pub fn markdown_to_html_fragment(markdown: &str, base_dir: Option<&Path>) -> String {
    markdown_to_html_fragment_with_breaks(markdown, base_dir, false)
}

#[cfg(test)]
pub fn markdown_to_html_fragment_with_breaks(markdown: &str, base_dir: Option<&Path>, hard_breaks: bool) -> String {
    markdown_to_html_fragment_with_options(markdown, base_dir, hard_breaks, true, false)
}

pub fn markdown_to_html_fragment_with_options(markdown: &str, base_dir: Option<&Path>, hard_breaks: bool, auto_links: bool, markdown_highlight: bool) -> String {
    let normalized = markdown.replace("\r\n", "\n").replace('\r', "\n");
    render_document(&normalized, base_dir, hard_breaks, false, auto_links, markdown_highlight)
}

/// Locate the installed Edge or Chrome engine for printing.
/// `TYPORA_RUNE_BROWSER` may point at a specific executable.
pub fn browser_path() -> Option<PathBuf> {
    if let Some(custom) = std::env::var_os("TYPORA_RUNE_BROWSER") {
        let path = PathBuf::from(custom);
        if path.is_file() {
            return Some(path);
        }
        return None;
    }
    let mut candidates = Vec::new();
    #[cfg(target_os = "windows")]
    {
        for key in ["PROGRAMFILES(X86)", "PROGRAMFILES", "LOCALAPPDATA"] {
            if let Some(base) = std::env::var_os(key) {
                let base = PathBuf::from(base);
                candidates.push(base.join("Microsoft/Edge/Application/msedge.exe"));
                candidates.push(base.join("Google/Chrome/Application/chrome.exe"));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"));
        candidates.push(PathBuf::from("/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge"));
        candidates.push(PathBuf::from("/Applications/Chromium.app/Contents/MacOS/Chromium"));
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        for name in ["google-chrome", "chromium", "chromium-browser", "microsoft-edge"] {
            if let Ok(output) = Command::new("which").arg(name).output() {
                if output.status.success() {
                    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    if !path.is_empty() {
                        candidates.push(PathBuf::from(path));
                    }
                }
            }
        }
    }
    candidates.into_iter().find(|p| p.is_file())
}

/// Convert an absolute file path into a percent-encoded `file:///` URL that
/// Chromium accepts on Windows (including non-ASCII project folders).
fn file_url(path: &Path) -> String {
    let absolute = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let text = absolute.to_string_lossy().replace('\\', "/");
    let text = text.strip_prefix("//?/").unwrap_or(&text);
    let mut url = String::from(if text.starts_with('/') { "file://" } else { "file:///" });
    for &byte in text.as_bytes().as_ref() {
        let keep = byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if keep {
            url.push(byte as char);
        } else {
            let _ = write!(url, "%{byte:02X}");
        }
    }
    url
}

/// Print a standalone HTML document to PDF using installed Edge/Chrome headless.
/// Synchronous: returns after the browser has written the PDF. A private profile
/// directory and temporary HTML file are cleaned up afterwards.
pub fn print_html_to_pdf(html: &str, output: &Path) -> Result<(), String> {
    let browser = browser_path().ok_or_else(|| {
        "未找到 Chrome/Edge；请安装其中之一，或设置 TYPORA_RUNE_BROWSER 指向浏览器可执行文件".to_string()
    })?;
    print_html_with_browser(&browser, html, output)
}

/// Own a unique temporary directory so every exit path cleans up its HTML,
/// browser profile and incomplete output. Stage next to the destination.
struct PrintTemp(PathBuf);
impl Drop for PrintTemp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

fn print_html_with_browser(browser: &Path, html: &str, output: &Path) -> Result<(), String> {
    let absolute_out = if output.is_absolute() { output.to_path_buf() }
        else { std::env::current_dir().map_err(|err| err.to_string())?.join(output) };
    let parent = absolute_out.parent().ok_or("PDF 目标缺少父目录")?;
    std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let unique = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = parent.join(format!(".typora-rune-print-{}-{nonce}-{unique}", std::process::id()));
    std::fs::create_dir(&dir).map_err(|err| err.to_string())?;
    let temp = PrintTemp(dir);
    let html_path = temp.0.join("input.html");
    let profile_dir = temp.0.join("profile");
    let staged = temp.0.join("output.pdf");
    let log_path = temp.0.join("stderr.log");
    std::fs::write(&html_path, html).map_err(|err| format!("无法写入打印临时文件：{err}"))?;
    let log = std::fs::File::create(&log_path).map_err(|err| err.to_string())?;
    // Do not disable Chromium's security sandbox for arbitrary documents.
    let mut child = Command::new(browser)
        .arg("--headless=new").arg("--disable-gpu").arg("--disable-extensions")
        .arg("--disable-background-networking").arg("--no-pdf-header-footer")
        .arg(format!("--user-data-dir={}", profile_dir.display()))
        .arg(format!("--print-to-pdf={}", staged.display()))
        .arg(file_url(&html_path))
        .stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::from(log))
        .spawn().map_err(|err| format!("无法启动打印引擎 {}：{err}", browser.display()))?;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if std::time::Instant::now() < deadline => std::thread::sleep(std::time::Duration::from_millis(50)),
            _ => { let _ = child.kill(); let _ = child.wait(); return Err("打印引擎超时或无法等待进程".into()); }
        }
    };
    if !status.success() {
        use std::io::Read;
        let mut log = String::new();
        if let Ok(file) = std::fs::File::open(&log_path) { let _ = file.take(4096).read_to_string(&mut log); }
        return Err(format!("打印引擎退出状态 {status}：{}", log.trim()));
    }
    // Do not replace a previous export until the new PDF has a valid header.
    use std::io::Read;
    let mut header = [0u8; 5];
    let valid = std::fs::File::open(&staged).and_then(|mut file| file.read_exact(&mut header)).is_ok() && &header == b"%PDF-";
    if !valid { return Err("打印引擎未生成有效 PDF 文件".into()); }
    std::fs::rename(&staged, &absolute_out).map_err(|err| format!("无法保存 PDF：{err}"))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn failed_pdf_export_preserves_existing_file_and_cleans_temporary_data() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("typora-rune-print-test-{}-{}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&root).unwrap();
        let browser = root.join("fake-browser.sh");
        let output = root.join("document.pdf");
        std::fs::write(&output, b"%PDF-previous").unwrap();
        std::fs::write(&browser, r#"#!/bin/sh
for arg in "$@"; do case "$arg" in --print-to-pdf=*) printf broken > "${arg#*=}";; esac; done
echo intentional-failure >&2
exit 2
"#).unwrap();
        std::fs::set_permissions(&browser, std::fs::Permissions::from_mode(0o700)).unwrap();
        let error = print_html_with_browser(&browser, "<p>test</p>", &output).unwrap_err();
        assert!(error.contains("intentional-failure"), "{error}");
        assert_eq!(std::fs::read(&output).unwrap(), b"%PDF-previous");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
        std::fs::write(&browser, r#"#!/bin/sh
for arg in "$@"; do case "$arg" in --print-to-pdf=*) printf '%%PDF-new' > "${arg#*=}";; esac; done
"#).unwrap();
        print_html_with_browser(&browser, "<p>test</p>", &output).unwrap();
        assert_eq!(std::fs::read(&output).unwrap(), b"%PDF-new");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 2);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn inline_export_uses_parser_for_balanced_urls_nested_marks_and_breaks() {
        let html = markdown_to_html_fragment("[**中文**](https://example.org/a_(b) \"标题\") ![a](<a (b).png> \"图片\")  \n下一行 <!--隐藏--> <u>下划线</u>\n\n[a](jav&#x61;script:alert(1)) [b](<java&#x09;script:alert(0)>) <script>alert(0)</script>", None);
        assert!(html.contains("href=\"https://example.org/a_(b)\" title=\"标题\"><strong>中文</strong></a>"), "{html}");
        assert!(html.contains("src=\"a (b).png\" alt=\"a\" title=\"图片\""), "{html}");
        assert!(html.contains("<br>\n下一行"), "{html}");
        assert!(html.contains("<u>下划线</u>"));
        assert!(!html.contains("隐藏"));
        assert!(!html.to_ascii_lowercase().contains("href=\"javascript:"));
        assert!(!html.contains("href=\"java\t"));
        assert!(!html.contains("<script>"));
        assert!(html.contains("&lt;script&gt;"));
        assert_eq!(render_inline("*outer **inner** end*", None), "<em>outer <strong>inner</strong> end</em>");
    }

    #[test]
    fn export_preserves_nested_structures_reference_images_and_setext_headings() {
        let md = "Title\n=====\n\n5. parent\n   - child **formatted**\n   - [x] done\n\n   continued paragraph\n\n> [!NOTE]\n> - nested\n> - content\n\n| A | B |\n|---|---|\n| a\\|b | [link][ref] |\n\n![image][pic]\n\n[ref]: https://example.org\n[pic]: image.png \"title\"\n";
        let html = markdown_to_html_fragment(md, None);
        assert!(html.contains("<h1 id=\"title\">Title</h1>"), "{html}");
        assert!(html.contains("<ol start=\"5\">"));
        assert!(html.contains("child <strong>formatted</strong>"));
        assert!(html.contains("continued paragraph"));
        assert!(html.contains("type=\"checkbox\" disabled checked"));
        assert!(html.contains("<aside class=\"alert alert-note\"><strong>NOTE</strong><ul>"), "{html}");
        assert!(html.contains("a|b"));
        assert!(html.contains("<a href=\"https://example.org\">link</a>"));
        assert!(html.contains("<img src=\"image.png\" alt=\"image\" title=\"title\">"));
        assert!(!html.contains("[pic]:"));
    }

    #[test]
    fn html_export_renders_core_markdown_and_escapes_source() {
        let md = "# Hello **World**\n\nText with *em*, `code <x>`, ~~gone~~ and [link](https://example.com/?a=1&b=2).\n\n- [x] done\n- [ ] todo\n\n```rust\nfn main() { println!(\"<hi>\"); }\n```\n\n| A | B |\n| :-- | --: |\n| 1 | <2> |\n\n> quote\n\n---\n";
        let html = markdown_to_html(md, None, true, None);
        assert!(html.contains("<title>Hello World</title>"));
        assert!(html.contains("<h1 id=\"hello-world\">Hello <strong>World</strong></h1>"));
        assert!(html.contains("Text with <em>em</em>, <code>code &lt;x&gt;</code>, <del>gone</del>"));
        assert!(html.contains("<a href=\"https://example.com/?a=1&amp;b=2\">link</a>"));
        assert!(html.contains("<li class=\"task-item\"><input type=\"checkbox\" disabled checked> done</li>"));
        assert!(html.contains("<li class=\"task-item\"><input type=\"checkbox\" disabled> todo</li>"));
        assert!(html.contains("<pre><code class=\"language-rust\">"));
        assert!(html.contains("<span class=\"tok-kw\">fn</span>"));
        assert!(html.contains("<span class=\"tok-str\">&quot;&lt;hi&gt;&quot;</span>"));
        assert!(html.contains(".tok-kw{color:#C792EA}"));
        assert!(html.contains("<th style=\"text-align:left\">A</th>"));
        assert!(html.contains("<th style=\"text-align:right\">B</th>"));
        assert!(html.contains("<td style=\"text-align:left\">1</td>"));
        assert!(html.contains("<td style=\"text-align:right\">&lt;2&gt;</td>"));
        assert!(html.contains("<blockquote><p>quote</p></blockquote>"));
        assert!(html.contains("<hr>"));
        assert!(!html.contains("<script"));
        assert!(html.contains("color-scheme:dark"));
    }

    #[test]
    fn html_export_embeds_local_images_and_keeps_math_visible() {
        let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
        let source = std::fs::read_to_string(base.join("diagrams-and-math.md")).unwrap();
        let html = markdown_to_html(&source, Some(&base), false, None);
        assert!(html.contains("<title>图表与数学公式</title>"));
        assert!(html.contains("<img src=\"data:image/png;base64,"));
        assert!(html.contains("alt=\"晨光下的河流与帆船\""));
        assert!(!html.contains("src=\"assets/river-at-dawn.png\""));
        assert!(html.contains("class=\"math-inline\""));
        assert!(html.contains("class=\"math-display\""));
        assert!(html.contains("class=\"mermaid-diagram\""));
        assert!(html.contains("data:image/svg+xml;base64,"));
        assert!(html.contains("color-scheme:light"));
    }

    #[test]
    fn math_export_creates_native_mathml_with_safe_fallback() {
        let inline = math_html(r"\frac{1}{2}", false);
        assert!(inline.contains("<math"));
        assert!(inline.contains("<mfrac>"));
        let display = math_html(r"\sqrt{x}", true);
        assert!(display.contains("display=\"block\""));
        assert!(display.contains("<msqrt>"));
        let invalid = math_html(r"\not_a_supported_command{<script>}", false);
        assert!(!invalid.contains("<script>"));
        let unsafe_url = math_html(r"\text{\href{javascript:alert(1)}{click}}", false);
        assert!(!unsafe_url.contains("href=\"javascript:"));
        assert!(invalid.contains("&lt;script&gt;") || invalid.contains("<math"));
    }

    #[test]
    fn mermaid_export_embeds_static_svg_and_preserves_unsupported_source() {
        let valid = "```mermaid\nflowchart TD\nA[Start] --> B[End]\n```";
        let html = markdown_to_html(valid, None, true, None);
        assert!(html.contains("data:image/svg+xml;base64,"));
        assert!(!html.contains("<pre><code class=\"language-mermaid\">"));
        let unknown = "```mermaid\nunknownDiagram <script>alert(1)</script>\n```";
        let html = markdown_to_html(unknown, None, false, None);
        assert!(html.contains("language-mermaid"));
        assert!(html.contains("&lt;script&gt;"));
        assert!(!html.contains("<script>"));
    }

    #[test]
    fn syntax_highlight_covers_keywords_strings_comments_numbers_and_unknown_languages() {
        let rust = highlight_code("fn main() {\n    // greet\n    let n: u32 = 42;\n    println!(\"<hi>\");\n}", "rust");
        assert!(rust.contains("<span class=\"tok-kw\">fn</span>"));
        assert!(rust.contains("<span class=\"tok-fn\">main</span>"));
        assert!(rust.contains("<span class=\"tok-com\">// greet</span>"));
        assert!(rust.contains("<span class=\"tok-kw\">let</span>"));
        assert!(rust.contains("<span class=\"tok-type\">u32</span>"));
        assert!(rust.contains("<span class=\"tok-num\">42</span>"));
        assert!(rust.contains("<span class=\"tok-str\">&quot;&lt;hi&gt;&quot;</span>"));
        let json = highlight_code("{\"name\": \"rune\", \"ok\": true, \"n\": 3}", "json");
        assert!(json.contains("<span class=\"tok-key\">&quot;name&quot;</span>"));
        assert!(json.contains("<span class=\"tok-str\">&quot;rune&quot;</span>"));
        assert!(json.contains("<span class=\"tok-kw\">true</span>"));
        let python = highlight_code("def greet(name):\n    # hi\n    return f\"Hello {name}\"", "python");
        assert!(python.contains("<span class=\"tok-kw\">def</span>"));
        assert!(python.contains("<span class=\"tok-com\"># hi</span>"));
        let plain = highlight_code("fn <script> & stuff", "unknown-lang");
        assert_eq!(plain, escape_html("fn <script> & stuff"));
        assert!(!plain.contains("<span"));
    }

    #[test]
    fn pdf_file_urls_encode_unicode_spaces_and_windows_drive_letters() {
        let dir = std::env::temp_dir().join("typora rune 测试");
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("a b.html");
        let _ = std::fs::write(&file, "<!doctype html>");
        let url = file_url(&file);
        assert!(url.starts_with("file:///"), "{url}");
        assert!(!url.contains(' '), "spaces must be percent-encoded: {url}");
        assert!(url.contains("%20"), "{url}");
        assert!(url.ends_with("/a%20b.html"), "{url}");
        assert!(url.contains("%E6%B5%8B%E8%AF%95"), "UTF-8 path bytes encoded: {url}");
        #[cfg(target_os = "windows")]
        assert!(url.starts_with("file:///") && url.as_bytes()[8].is_ascii_alphabetic(), "{url}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

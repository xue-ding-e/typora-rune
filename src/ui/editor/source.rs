//! Literal Markdown input with a shared scroll surface for the gutter, text and current line.
use super::*;
use rune::{Span, text::RichLayoutOptions};

/// Keep delimiters in the document and in the layout. Paint only semantic
/// emphasis, leaving escaped markers and stars inside code alone.
pub(super) fn emphasis_spans(source: &str) -> Vec<Span> {
    if !source.contains(['*', '_']) {
        return Vec::new();
    }
    crate::markdown::emphasis_ranges(source)
        .map(|(range, width)| {
            let span = Span::new(range.start, range.end);
            if width == 1 {
                span.italic()
            } else {
                span.weight(700.0)
            }
        })
        .collect()
}

pub(super) fn source_view(s: &State, t: &Theme, width: f32, window: f32) -> El {
    let edit = &s.doc().text;
    let size = s.editor_font_size;
    let font_size = if t.name == theme::ThemeName::Night {
        size * 0.9
    } else {
        size
    };
    let style = TextStyle::new(font_size, 400.0)
        .lh(size * 1.46 * s.editor_line_spacing)
        .family(t.body_font.family(t.name));
    let line_h = style.line_px();
    let count = edit.text.bytes().filter(|&b| b == b'\n').count() + 1;
    let active = edit.text.as_bytes()[..edit.focus.min(edit.text.len())]
        .iter()
        .filter(|&&b| b == b'\n')
        .count()
        + 1;
    let gutter = 28.0 + 6.0 * (count.ilog10().saturating_sub(2)) as f32;
    let text_w = (width - gutter).max(1.0);
    let left = (window - width) * 0.5;
    let top = 49.0;
    let spans = emphasis_spans(&edit.text);
    // A soft wrap consumes a visual row but must not advance the source
    // number. Use the same font, shaping overrides and wrap width as the field.
    let metrics = rune::text::measure_line_metrics_styled(
        &edit.text,
        &spans,
        style,
        Some(text_w),
        RichLayoutOptions::new().wrap_anywhere(),
    );
    let mut rows = metrics.iter().peekable();
    let mut y = 0.0_f32;
    let mut total_h = 0.0_f32;
    let mut sheet = col().key("source-sheet").w_full().pt(top).pb(96.0);
    let starts = std::iter::once(0).chain(edit.text.match_indices('\n').map(|(i, _)| i + 1));
    let mut starts = starts.peekable();
    let mut line = 0;
    while let Some(start) = starts.next() {
        line += 1;
        let limit = starts.peek().copied().unwrap_or(usize::MAX);
        let first = rows
            .peek()
            .filter(|r| r.range.start >= start && r.range.start < limit);
        let row_y = first.map_or(y, |r| r.block_min);
        y = row_y + line_h;
        while let Some(row) = rows.next_if(|r| r.range.start < limit) {
            y = y.max(row.block_max);
        }
        total_h = total_h.max(y);
        if line == active {
            sheet = sheet.child(
                el().key("source-active-line")
                    .absolute(0.0, top + row_y)
                    .w_full()
                    .h(y - row_y)
                    .fill(if t.dark { t.code_bg } else { t.sidebar_bg })
                    .motion(rune::Spring::NONE)
                    .inert(),
            );
        }
        if line == 1 || line == count || line == active || line % 10 == 0 {
            sheet = sheet.child(
                row()
                    .key(format!("source-number-{line}"))
                    .absolute(left - 18.0, top + row_y)
                    .w(gutter - 6.0)
                    .h(line_h)
                    .items_center()
                    .justify_end()
                    .inert()
                    .child(
                        text(line.to_string())
                            .font(TextStyle::new(10.0, 400.0).mono())
                            .color(t.text.alpha(if line == active { 0.84 } else { 0.5 })),
                    ),
            );
        }
    }
    let field = text_input(edit, style)
        .key("source-editor")
        .read_only(s.read_only)
        .label("Markdown 源码")
        .return_inserts_newline(true)
        .wrap_greedy()
        .wrap_anywhere()
        .line_home_end(true)
        .reveal_caret_on_focus(true)
        .w(text_w)
        .min_h(total_h.max(line_h))
        .color(t.text)
        .caret(t.text, t.selection)
        .spans(spans)
        .on_edit(|s: &mut State| &mut s.doc_mut().text)
        .on_input_key(crate::commands::editor_key)
        .on_input_selection(State::source_cursor_changed)
        .on_input_change(|s: &mut State, tx: &mut Tx| {
            s.source_cursor_changed(tx);
            s.record_history_change();
            s.doc_mut().dirty = true;
            s.sync_title(tx);
            tx.set_document_edited(true);
            s.autosave_active_draft();
        });
    sheet = sheet.child(row().w_full().pl(left + gutter).child(field));
    col()
        .key("source-scroll")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .child(sheet)
}

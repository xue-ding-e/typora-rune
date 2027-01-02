//! Source-preserving table operations using the same GFM parser as the preview.
use super::*;
use rune_markdown::{Event, Options, Parser, Tag, TagEnd};

struct TableRow {
    range: Range<usize>,
    cells: Vec<Range<usize>>,
    header: bool,
}

struct TableTarget {
    rows: Vec<TableRow>,
    columns: usize,
    row: usize,
    column: usize,
}

fn table_target(text: &str, caret: usize) -> Option<TableTarget> {
    let mut table = None;
    let mut row = None;
    let mut containers = 0usize;
    for (event, range) in Parser::new_ext(text, crate::markdown::table_options() | Options::NO_TABLE_CELL_PADDING).into_offset_iter() {
        match event {
            Event::Start(Tag::BlockQuote(_) | Tag::List(_) | Tag::Item) => containers += 1,
            Event::End(TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item) => containers = containers.saturating_sub(1),
            Event::Start(Tag::Table(alignments)) if containers == 0 && range.start <= caret && caret <= range.end => {
                table = Some((alignments.len(), Vec::new()));
            }
            Event::Start(Tag::TableHead | Tag::TableRow) if table.is_some() => {
                row = Some(TableRow { range, cells: Vec::new(), header: matches!(event, Event::Start(Tag::TableHead)) });
            }
            Event::Start(Tag::TableCell) if row.is_some() => {
                row.as_mut().unwrap().cells.push(range);
            }
            Event::End(TagEnd::TableHead | TagEnd::TableRow) if table.is_some() => {
                if let Some(row) = row.take() { table.as_mut().unwrap().1.push(row); }
            }
            Event::End(TagEnd::Table) => {
                if let Some((columns, rows)) = table.take() {
                    if let Some(row) = rows.iter().position(|r| r.range.start <= caret && caret <= r.range.end) {
                        let column = rows[row].cells.iter().position(|r| r.end >= caret)
                            .unwrap_or(columns.saturating_sub(1));
                        return Some(TableTarget { rows, columns, row, column });
                    }
                }
            }
            _ => {}
        }
    }
    None
}

#[derive(Clone, Copy)]
pub enum TableAction {
    InsertAbove,
    InsertBelow,
    DeleteRow,
    InsertLeft,
    InsertRight,
    DeleteColumn,
    AlignLeft,
    AlignCenter,
    AlignRight,
    DeleteTable,
}

/// One validated source edit; selection remains within its replacement.
struct TableEdit {
    range: Range<usize>,
    replacement: String,
    caret: usize,
}

fn line_end(text: &str, start: usize) -> usize {
    let end = text[start..].find('\n').map_or(text.len(), |i| start + i);
    if end > start && text.as_bytes()[end - 1] == b'\r' { end - 1 } else { end }
}

fn next_line(text: &str, end: usize) -> Option<usize> {
    if text[end..].starts_with("\r\n") { Some(end + 2) }
    else if text[end..].starts_with('\n') { Some(end + 1) }
    else { None }
}

/// Restrict column rewrites to rows whose parser offsets cover the entire
/// source. Ragged rows and extra cells remain untouched rather than losing data.
fn rectangular_cells<'a>(text: &'a str, row: &TableRow, columns: usize) -> Option<Vec<&'a str>> {
    if row.cells.len() != columns { return None; }
    let first = row.cells.first()?;
    let last = row.cells.last()?;
    if !matches!(text[row.range.start..first.start].trim(), "" | "|")
        || !matches!(text[last.end..row.range.end].trim(), "" | "|")
        || row.cells.windows(2).any(|pair| &text[pair[0].end..pair[1].start] != "|")
    { return None; }
    Some(row.cells.iter().map(|r| &text[r.clone()]).collect())
}

fn plan_table_edit(text: &str, caret: usize, action: TableAction) -> Option<TableEdit> {
    let target = table_target(text, caret)?;
    let row = &target.rows[target.row];
    let head = &target.rows[0];
    let delimiter_start = next_line(text, head.range.end)?;
    let delimiter_end = line_end(text, delimiter_start);
    let newline = &text[head.range.end..delimiter_start];
    let empty = format!("|{}", "  |".repeat(target.columns));
    let last = target.rows.last()?;
    let (range, replacement, new_caret) = match action {
        TableAction::InsertAbove if !row.header => {
            let at = row.range.start;
            (at..at, format!("{empty}{newline}"), at + 2 + target.column * 3)
        }
        TableAction::InsertBelow => {
            let at = if row.header { delimiter_end } else { row.range.end };
            (at..at, format!("{newline}{empty}"), at + newline.len() + 2 + target.column * 3)
        }
        TableAction::DeleteRow if !row.header => {
            let start = row.range.start;
            let end = next_line(text, row.range.end).unwrap_or(row.range.end);
            let start = if end == row.range.end {
                if text[..start].ends_with("\r\n") { start - 2 }
                else if text[..start].ends_with('\n') { start - 1 }
                else { start }
            } else { start };
            (start..end, String::new(), start)
        }
        TableAction::DeleteTable => {
            (head.range.start..last.range.end.max(delimiter_end), String::new(), head.range.start)
        }
        TableAction::AlignLeft | TableAction::AlignCenter | TableAction::AlignRight |
        TableAction::InsertLeft | TableAction::InsertRight | TableAction::DeleteColumn => {
            let delimiter = text[delimiter_start..delimiter_end].trim();
            let delimiter = delimiter.strip_prefix('|').unwrap_or(delimiter);
            let delimiter = delimiter.strip_suffix('|').unwrap_or(delimiter);
            let mut cells: Vec<&str> = delimiter.split('|').collect();
            if cells.len() != target.columns { return None; }
            let col = target.column;
            match action {
                TableAction::AlignLeft | TableAction::AlignCenter | TableAction::AlignRight => {
                    cells[col] = match action {
                        TableAction::AlignLeft => " :--- ",
                        TableAction::AlignCenter => " :---: ",
                        _ => " ---: ",
                    };
                    let replacement = format!("|{}|", cells.join("|"));
                    let delta = replacement.len() as isize - (delimiter_end - delimiter_start) as isize;
                    let new_caret = if caret >= delimiter_end { caret.saturating_add_signed(delta) } else { caret };
                    (delimiter_start..delimiter_end, replacement, new_caret)
                }
                _ => {
                    if matches!(action, TableAction::DeleteColumn) && target.columns <= 1 { return None; }
                    let mut replacement = String::new();
                    let mut new_caret = head.range.start;
                    for (index, row) in target.rows.iter().enumerate() {
                        let mut raw = rectangular_cells(text, row, target.columns)?;
                        let dest = match action {
                            TableAction::InsertLeft => { raw.insert(col, "  "); col }
                            TableAction::InsertRight => { raw.insert(col + 1, "  "); col + 1 }
                            _ => { raw.remove(col); col.min(raw.len() - 1) }
                        };
                        if index == target.row {
                            new_caret += replacement.len() + 1 + raw[..dest].iter().map(|s| s.len() + 1).sum::<usize>();
                        }
                        replacement.push('|');
                        replacement.push_str(&raw.join("|"));
                        replacement.push('|');
                        if row.header {
                            match action {
                                TableAction::InsertLeft => cells.insert(col, " --- "),
                                TableAction::InsertRight => cells.insert(col + 1, " --- "),
                                _ => { cells.remove(col); }
                            }
                            replacement.push_str(newline);
                            replacement.push('|');
                            replacement.push_str(&cells.join("|"));
                            replacement.push('|');
                        }
                        if index + 1 < target.rows.len() { replacement.push_str(newline); }
                    }
                    (head.range.start..last.range.end.max(delimiter_end), replacement, new_caret)
                }
            }
        }
        _ => return None,
    };
    if text[range.clone()] == replacement { return None; }
    Some(TableEdit { range, replacement, caret: new_caret })
}

impl State {
    pub fn has_table_at_caret(&self) -> bool {
        self.structural_source().is_some_and(|(text, caret)| table_target(&text, caret).is_some())
    }

    /// Select the actual source row/cell found by Rune, rather than splitting
    /// on pipes (which can occur inside escaped content).
    pub fn select_table_range(&mut self, row: bool, tx: &mut Tx) -> bool {
        let Some((text, caret)) = self.structural_source() else { return false; };
        let Some(target) = table_target(&text, caret) else { return false; };
        let item = &target.rows[target.row];
        let range = if row { item.range.clone() } else {
            let Some(cell) = item.cells.get(target.column) else { return false; };
            let raw = &text[cell.clone()];
            let start = cell.start + raw.len() - raw.trim_start().len();
            let end = cell.start + raw.trim_end().len();
            start..end.max(start)
        };
        if let Some(block) = self.block_range.as_ref() {
            if range.start < block.start || range.end > block.start + self.block_edit.text.len() { return false; }
            self.block_edit.set_selection(range.start - block.start, range.end - block.start);
            tx.focus_when_shown("block-editor", false);
        } else if self.view_mode == ViewMode::Live {
            let Some(index) = markdown_blocks(&text).iter().position(|r| r.start <= range.start && range.end <= r.end) else { return false; };
            if !self.begin_block(index) { return false; }
            let start = self.block_range.as_ref().unwrap().start;
            self.block_edit.set_selection(range.start - start, range.end - start);
            tx.focus_when_shown("block-editor", false);
        } else {
            self.doc_mut().text.set_selection(range.start, range.end);
            tx.focus_when_shown("source-editor", false);
        }
        true
    }

    pub fn can_edit_table(&self, action: TableAction) -> bool {
        !self.read_only && self.structural_source().is_some_and(|(text, caret)| plan_table_edit(&text, caret, action).is_some())
    }

    pub fn edit_table(&mut self, action: TableAction, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((text, caret)) = self.structural_source() else { return false; };
        let Some(edit) = plan_table_edit(&text, caret, action) else { return false; };
        self.apply_structural_edit(edit.range, &edit.replacement, edit.caret, "已更新表格", tx);
        true
    }


}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(text: &str, caret: usize, action: TableAction) -> Option<String> {
        let edit = plan_table_edit(text, caret, action)?;
        let mut output = text.to_owned();
        output.replace_range(edit.range, &edit.replacement);
        assert!(output.is_char_boundary(edit.caret));
        Some(output)
    }

    #[test]
    fn table_header_only_and_eof_preserve_line_endings() {
        for newline in ["\n", "\r\n"] {
            let table = format!("| A | B |{newline}| --- | --- |");
            let body = format!("{table}{newline}|  |  |");
            assert_eq!(apply(&table, 2, TableAction::InsertBelow), Some(body.clone()));
            assert_eq!(apply(&body, body.len(), TableAction::DeleteRow), Some(table.clone()));
            assert_eq!(apply(&table, 2, TableAction::DeleteRow), None);
            assert_eq!(apply(&table, 2, TableAction::InsertAbove), None);
        }
    }

    #[test]
    fn column_operations_preserve_escaped_pipes_unicode_and_other_blocks() {
        let table = "| A | B |\n| --- | --- |\n| x\\|y | 中文 |\n\n尾部";
        let caret = table.find("中文").unwrap();
        let added = apply(table, caret, TableAction::InsertLeft).unwrap();
        assert_eq!(added, "| A |  | B |\n| --- | --- | --- |\n| x\\|y |  | 中文 |\n\n尾部");
        let removed = apply(&added, added.find("中文").unwrap(), TableAction::DeleteColumn).unwrap();
        assert_eq!(removed, "| A |  |\n| --- | --- |\n| x\\|y |  |\n\n尾部");
        assert_eq!(apply(table, caret, TableAction::AlignCenter).unwrap(), "| A | B |\n| --- | :---: |\n| x\\|y | 中文 |\n\n尾部");
    }

    #[test]
    fn invalid_or_nested_targets_are_never_rewritten() {
        let quote = "> | A | B |\n> | --- | --- |\n> | X | Y |";
        assert!(apply(quote, quote.find('X').unwrap(), TableAction::DeleteRow).is_none());
        let fence = "```\n| A | B |\n| --- | --- |\n```";
        assert!(apply(fence, fence.find('A').unwrap(), TableAction::InsertBelow).is_none());
        let extra = "| A | B |\n| --- | --- |\n| X | Y | Z |";
        assert!(apply(extra, extra.find('X').unwrap(), TableAction::DeleteColumn).is_none());
        let ragged = "| A | B |\n| --- | --- |\n| X |";
        assert!(apply(ragged, ragged.find('X').unwrap(), TableAction::InsertRight).is_none());
    }
}

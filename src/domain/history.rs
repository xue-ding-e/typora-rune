use std::ops::Range;

use rune::TextEdit;

use super::document::ViewMode;

#[derive(Clone, PartialEq, Debug)]
pub struct HistorySnapshot {
    pub doc_id: u32,
    pub doc_text: String,
    pub doc_anchor: usize,
    pub doc_focus: usize,
    pub writing: bool,
    pub editing_block: Option<usize>,
    pub block_range: Option<Range<usize>>,
    pub block_text: String,
    pub block_anchor: usize,
    pub block_focus: usize,
    pub block_visual: TextEdit,
    pub view_mode: ViewMode,
}

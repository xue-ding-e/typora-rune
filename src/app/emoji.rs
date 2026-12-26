//! Unicode emoji picker using versioned UTS #51 data (no remote service).
use super::*;

pub const EMOJI_GROUPS: &[&str] = &["表情", "人物", "自然", "食物", "旅行", "活动", "物品", "符号", "旗帜"];
pub const EMOJI_PAGE_SIZE: usize = 72;

pub fn emoji_entries(group: &str, query: &str) -> Vec<(&'static str, &'static str)> {
    let query = query.trim().to_lowercase();
    include_str!("../../assets/unicode/emoji-16.tsv").lines().filter(|line| !line.starts_with('#')).filter_map(|line| {
        let mut parts = line.splitn(3, '\t');
        let category = parts.next()?;
        let glyph = parts.next()?;
        let name = parts.next()?;
        if query.is_empty() && category != group { return None; }
        if !query.is_empty() && !name.to_lowercase().contains(&query) && !glyph.contains(&query) && !category.contains(&query) { return None; }
        Some((glyph, name))
    }).collect()
}

impl State {
    pub fn open_emoji_picker(&mut self, tx: &mut Tx) {
        if self.read_only { return; }
        self.emoji_open = true;
        self.emoji_query = TextEdit::new("");
        self.emoji_group = 0;
        self.emoji_page = 0;
        tx.focus_when_shown("emoji-search", false);
    }

    pub fn close_emoji_picker(&mut self, tx: &mut Tx) {
        self.emoji_open = false;
        if self.editing_block.is_some() { tx.focus_when_shown("block-editor", false); }
        else if self.view_mode == ViewMode::Source { tx.focus_when_shown("source-editor", false); }
        else { self.focus_empty_page(tx); }
    }

    pub fn insert_emoji(&mut self, glyph: &str, tx: &mut Tx) {
        if self.insert_plain_text_at_caret(glyph, tx) {
            self.status = "已插入表情与符号".into();
            tx.set_document_edited(true);
        }
        self.close_emoji_picker(tx);
    }
}

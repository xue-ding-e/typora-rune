pub mod blocks;

pub use blocks::{block_kind, block_margins, markdown_blocks, word_count, BlockKind};

pub mod extensions;

pub mod highlight;

use rune_markdown::Options;

// Rune Kit opts into both modifiers in its preview parser. Options::all()
// intentionally omits them. Keep source ranges and exported text in sync.
fn strike_options() -> Options {
    Options::ENABLE_STRIKETHROUGH | Options::STRIKETHROUGH_DOUBLE_TILDE
}

pub(crate) fn table_options() -> Options {
    Options::ENABLE_TABLES | Options::TABLES_INTERRUPT_PARAGRAPH
}

pub(crate) fn document_options() -> Options {
    Options::all() | strike_options() | table_options()
}

/// Accept only a bare break tag, never attributes or a prefix such as `<bravo>`.
pub(crate) fn is_html_break(tag: &str) -> bool {
    let Some(inner) = tag.strip_prefix('<').and_then(|s| s.strip_suffix('>')) else {
        return false;
    };
    inner.strip_suffix('/').unwrap_or(inner).trim_ascii_end().eq_ignore_ascii_case("br")
}

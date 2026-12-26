use std::path::Path;

pub fn markdown_to_html(markdown: &str, base_dir: Option<&Path>, dark: bool, title: Option<&str>) -> String {
    crate::export::markdown_to_html(markdown, base_dir, dark, title)
}

#[cfg(test)]
pub fn markdown_to_html_fragment(markdown: &str, base_dir: Option<&Path>) -> String {
    crate::export::markdown_to_html_fragment(markdown, base_dir)
}

pub fn apply_named_theme(html: String, name: crate::theme::ThemeName) -> String {
    crate::export::apply_named_theme(html, name)
}

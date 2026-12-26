use std::path::{Path, PathBuf};

#[allow(dead_code)]
pub fn sibling_assets_folder(document: &Path) -> Option<PathBuf> {
    document.parent().map(|parent| parent.join("assets"))
}

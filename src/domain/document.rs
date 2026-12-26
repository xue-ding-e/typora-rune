use std::path::PathBuf;

use rune::TextEdit;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SidebarTab {
    Files,
    Outline,
    Find,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ViewMode {
    Live,
    Source,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExitIntent {
    CloseWindow,
    QuitApp,
}

#[derive(Clone, Debug)]
pub enum PendingAction {
    CloseDocument,
    Exit(ExitIntent),
    NewDocument,
    OpenPaths(Vec<PathBuf>),
    OpenFolder(PathBuf),
    CloseFolderWorkspace,
}

pub struct Doc {
    pub id: u32,
    pub title: String,
    pub path: Option<PathBuf>,
    pub text: TextEdit,
    pub dirty: bool,
}

#[derive(Clone, Debug)]
pub struct ContextMenuState {
    /// Right-clicked file document, if any.
    pub doc_id: Option<u32>,
    /// Directory targeted by file/folder creation actions.
    pub dir: PathBuf,
    pub x: f32,
    pub y: f32,
}

pub struct RenameState {
    pub doc_id: u32,
    pub name: TextEdit,
    pub error: Option<String>,
}

pub struct WorkspaceHit {
    pub doc_index: usize,
    pub doc_title: String,
    pub line: usize,
    pub preview: String,
}

#[derive(Clone)]
pub struct QuickOpenHit {
    /// Loaded document index, or None for a recent file not yet in the working set.
    pub index: Option<usize>,
    pub title: String,
    pub detail: String,
    pub path: Option<PathBuf>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ImageInsertMode {
    CurrentFolder,
    Assets,
    FilenameAssets,
    Custom,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SettingsTab {
    General,
    Editor,
    Markdown,
    Image,
    Export,
}
impl Doc {
    pub(crate) fn new(id: u32, title: &str, path: Option<PathBuf>, body: &str) -> Self {
        Self {
            id,
            title: title.to_string(),
            path,
            text: TextEdit::new(body),
            dirty: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct OutlineEntry {
    pub level: u8,
    pub title: String,
    /// Byte offset of the heading line in the Markdown source.
    pub offset: usize,
}

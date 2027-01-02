//! Application state for the Typora Rune workspace.

use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rune::{FileDialogOptions, Image, ImageCache, TextEdit, Tx, WindowPlacement};

use crate::theme;
pub use crate::domain::{
    ContextMenuState, Doc, ExitIntent, FormatAction, HistorySnapshot, ImageInsertMode, InlineSpan,
    OutlineEntry, PendingAction,
    QuickOpenHit, RenameState, SettingsTab, SidebarTab, ViewMode, WorkspaceHit,
};

mod persistence;
mod interaction;
#[cfg(test)]
mod startup_tests;
mod formatting;
mod structural_edit;
mod table_edit;
mod list_edit;
mod inline_objects;
mod emoji;
pub use emoji::{emoji_entries, EMOJI_GROUPS, EMOJI_PAGE_SIZE};
mod code_edit;
pub use code_edit::MathTool;
pub use table_edit::TableAction;
mod block_edit;
mod live_edit;
mod confirmation;
use confirmation::CloseConfirmation;
use crate::markdown::blocks::{
    can_edit_as_rich, markdown_from_rich_edit,
    markdown_to_rich_edit, plain_outline_title, strip_inline_html_tags,
};
pub use crate::markdown::{block_kind, block_margins, markdown_blocks, word_count, BlockKind};
use persistence::{app_data_dir, clear_draft_in, load_drafts_from, load_prefs_from};
#[cfg(test)]
use persistence::{draft_paths, parse_prefs, prefs_file, save_draft_to, save_prefs_to, StoredPrefs};

pub struct RichLinkDialog {
    pub url: TextEdit,
    pub error: Option<String>,
    range: Range<usize>,
    doc_id: u32,
    block: usize,
}

/// One visible match can span disjoint pieces of Markdown. A missing
/// replacement means that rewriting the intervening syntax would be unsafe.
type FindMatch = (Vec<Range<usize>>, Option<String>);

pub struct State {
    pub docs: Vec<Doc>,
    pub active: usize,
    pub next_id: u32,
    pub sidebar_open: bool,
    /// Transient pointer/menu state, never persisted across windows.
    pub sidebar_hovered: bool,
    pub sidebar_menu_open: bool,
    pub footer_hint: Option<&'static str>,
    /// Current sidebar width in logical points.
    pub sidebar_width: f32,
    /// Width when the current resize drag started.
    pub sidebar_drag_start: f32,
    pub resizing_sidebar: bool,
    pub sidebar_tab: SidebarTab,
    pub view_mode: ViewMode,
    resume_after_source: bool,
    /// Window-local reading mode: the source and rendered tasks cannot be edited.
    pub read_only: bool,
    pub preview_selection: Option<(u32, String)>,
    preview_dragging: bool,
    /// Exact source fragment when the selected text maps to a known block.
    preview_source: Option<String>,
    pub focus_mode: bool,
    pub typewriter_mode: bool,
    pub show_toolbar: bool,
    pub always_on_top: bool,
    pub window_handle: Option<rune::WindowHandle>,
    /// Transient menus and dialogs do not end an in-progress writing session.
    pub writing_doc: Option<u32>,
    pub theme_name: theme::ThemeName,
    pub menu: Option<usize>,
    pub menu_submenu: Option<&'static str>,
    pub about_open: bool,
    pub word_count_open: bool,
    pub emoji_open: bool,
    pub emoji_query: TextEdit,
    pub emoji_group: usize,
    pub emoji_page: usize,
    pub active_heading: Option<usize>,
    /// Last observed vertical scroll offset of the live preview viewport.
    pub scroll_y: f32,
    pub editor_viewport_height: f32,
    pub typewriter_request: u64,
    /// Vertical scroll offset of the current file list or outline.
    pub sidebar_scroll_y: f32,
    /// True while the outline highlight follows direct user scrolling.
    pub spy_follow_scroll: bool,
    /// Index of the top-level Markdown block currently open for inline editing.
    pub editing_block: Option<usize>,
    /// Raw Markdown of the block being edited; committed back into `doc.text`.
    pub block_edit: TextEdit,
    /// Visible rich-text model used by the active paragraph editor. Markdown
    /// delimiters are serialized only when the block is committed.
    pub block_visual: TextEdit,
    /// Source range in `doc.text` that the active block editor replaces.
    pub block_range: Option<Range<usize>>,
    /// Desired horizontal position while traversing empty paragraph editors.
    blank_column: usize,
    pub status: String,
    pub workspace_name: String,
    /// Canonical root of an opened folder; `None` means the built-in demo workspace.
    pub workspace_dir: Option<PathBuf>,
    /// Paths relative to the workspace, including empty folders.
    pub workspace_folders: Vec<PathBuf>,
    /// Collapsed folders are keyed by their full relative path.
    pub collapsed_groups: Vec<String>,
    /// Whether the workspace root row in the file tree is collapsed.
    pub root_collapsed: bool,
    /// A visible sidebar search, including the outline's local filter.
    pub find_open: bool,
    pub search: TextEdit,
    /// In-document find bar (Ctrl+F) and optional replace row (Ctrl+H).
    pub find_bar_open: bool,
    /// Search displays rendered matches while an active block is suspended.
    pub(crate) resume_after_find: bool,
    pub replace_open: bool,
    /// Remember which field owned the caret while a popup has focus.
    pub(crate) last_find_was_replace: bool,
    pub find_query: TextEdit,
    pub replace_query: TextEdit,
    pub find_index: usize,
    pub find_started: bool,
    pub find_case_sensitive: bool,
    pub find_whole_word: bool,
    pub find_regex: bool,
    /// Right-click context menu over the sidebar file list.
    pub context_menu: Option<ContextMenuState>,
    pub rename_dialog: Option<RenameState>,
    pub link_dialog: Option<RichLinkDialog>,
    pub delete_confirm: Option<u32>,
    pub properties_doc: Option<u32>,
    /// Workspace-wide search overlay opened from the file context menu / Ctrl+Shift+F.
    pub workspace_search_open: bool,
    pub workspace_search_query: TextEdit,
    pub workspace_search_case_sensitive: bool,
    pub workspace_search_whole_word: bool,
    pub workspace_search_regex: bool,
    /// Sidebar file presentation: grouped tree (true) or flat document list (false).
    pub file_view_tree: bool,
    /// Application-level undo/redo history for edits and format commands.
    pub undo_stack: Vec<HistorySnapshot>,
    pub redo_stack: Vec<HistorySnapshot>,
    pub undo_observed: Option<HistorySnapshot>,
    pub settings_open: bool,
    pub settings_tab: SettingsTab,
    pub image_mode: ImageInsertMode,
    pub image_custom_folder: TextEdit,
    pub image_auto_create_folder: bool,
    pub image_auto_escape: bool,
    pub restore_workspace: bool,
    pub draft_autosave: bool,
    pub recent_files: Vec<PathBuf>,
    pub closed_files: Vec<PathBuf>,
    pub recent_dirs: Vec<PathBuf>,
    pub quick_open: bool,
    pub quick_query: TextEdit,
    /// The two search panels are mutually exclusive. Each starts on its first hit.
    pub result_index: usize,
    pub editor_font_size: f32,
    pub body_font: theme::BodyFont,
    pub editor_line_spacing: f32,
    pub export_follow_theme: bool,
    pub export_open_after: bool,
    pub restore_window_placement: bool,
    pub show_status_bar: bool,
    pub auto_pair: bool,
    pub auto_pair_markdown: bool,
    pub copy_markdown_by_default: bool,
    pub smart_quotes: bool,
    pub smart_dashes: bool,
    pub spellcheck: bool,
    pub wrap_code: bool,
    pub hard_breaks: bool,
    pub auto_links: bool,
    pub markdown_highlight: bool,
    pub default_code_language: TextEdit,
    pub revert_confirm: Option<u32>,
    pub close_confirm: Option<CloseConfirmation>,
    pub image_create_prompt: Option<PathBuf>,
    /// Paper size used by GUI-exported HTML/PDF print CSS: A4, Letter or A3.
    pub export_paper: String,
    /// GUI export print page margin preset: normal, narrow or wide.
    pub export_margin: String,
    pub export_default_dir: TextEdit,
    pub export_auto_create_dir: bool,
    pub recent_exports: Vec<PathBuf>,
    /// Background worker for sandboxed LaTeX math rendering (`rune-kit/math`).
    pub math: rune_kit::math::Client,
    /// Shared decoder/cache and ready handles for local `![alt](relative.png)` images.
    pub image_cache: ImageCache,
    pub images: std::collections::HashMap<String, Image>,
    /// Last native window placement reported by Rune; restored on next launch.
    pub window_placement: Option<WindowPlacement>,
}

/// The real editor never starts with a sample folder, even when launched
/// from a directory that happens to contain a fixtures/ subdirectory.
fn empty_session() -> State {
    let docs = vec![Doc::new(1, "未命名", None, "")];
    State {
        docs,
        active: 0,
        next_id: 2,
        sidebar_open: true,
        sidebar_hovered: false,
        sidebar_menu_open: false,
        footer_hint: None,
        sidebar_width: 272.0,
        sidebar_drag_start: 272.0,
        resizing_sidebar: false,
        sidebar_tab: SidebarTab::Files,
        view_mode: ViewMode::Live,
        resume_after_source: false,
        read_only: false,
        preview_selection: None,
        preview_dragging: false,
        preview_source: None,
        focus_mode: false,
        typewriter_mode: false,
        show_toolbar: false,
        always_on_top: false,
        window_handle: None,
        writing_doc: None,
        theme_name: theme::ThemeName::default(),
        menu: None,
        menu_submenu: None,
        about_open: false,
        word_count_open: false,
        emoji_open: false,
        emoji_query: TextEdit::new(""),
        emoji_group: 0,
        emoji_page: 0,
        active_heading: None,
        scroll_y: -1.0,
        editor_viewport_height: 600.0,
        typewriter_request: 0,
        sidebar_scroll_y: -1.0,
        spy_follow_scroll: false,
        editing_block: None,
        block_edit: TextEdit::default(),
        block_visual: TextEdit::new("").rich(),
        block_range: None,
        blank_column: 0,
        status: String::new(),
        workspace_name: String::new(),
        workspace_dir: None,
        workspace_folders: Vec::new(),
        collapsed_groups: Vec::new(),
        root_collapsed: false,
        find_open: false,
        search: TextEdit::new(""),
        find_bar_open: false,
        resume_after_find: false,
        replace_open: false,
        last_find_was_replace: false,
        find_query: TextEdit::new(""),
        replace_query: TextEdit::new(""),
        find_index: 0,
        find_started: false,
        find_case_sensitive: false,
        find_whole_word: false,
        find_regex: false,
        context_menu: None,
        rename_dialog: None,
        link_dialog: None,
        delete_confirm: None,
        properties_doc: None,
        workspace_search_open: false,
        workspace_search_query: TextEdit::new(""),
        workspace_search_case_sensitive: false,
        workspace_search_whole_word: false,
        workspace_search_regex: false,
        file_view_tree: false,
        undo_stack: Vec::new(),
        redo_stack: Vec::new(),
        undo_observed: None,
        settings_open: false,
        settings_tab: SettingsTab::General,
        image_mode: ImageInsertMode::Assets,
        image_custom_folder: TextEdit::new("./${filename}.assets"),
        image_auto_create_folder: true,
        image_auto_escape: true,
        restore_workspace: true,
        draft_autosave: true,
        recent_files: Vec::new(),
        closed_files: Vec::new(),
        recent_dirs: Vec::new(),
        quick_open: false,
        quick_query: TextEdit::new(""),
        result_index: 0,
        editor_font_size: 16.0,
        body_font: theme::BodyFont::Theme,
        editor_line_spacing: 1.0,
        export_follow_theme: true,
        export_open_after: false,
        restore_window_placement: true,
        show_status_bar: true,
        auto_pair: false,
        auto_pair_markdown: false,
        copy_markdown_by_default: false,
        smart_quotes: false,
        smart_dashes: false,
        spellcheck: false,
        wrap_code: false,
        hard_breaks: false,
        auto_links: true,
        markdown_highlight: false,
        default_code_language: TextEdit::new(""),
        revert_confirm: None,
        close_confirm: None,
        image_create_prompt: None,
        export_paper: "A4".into(),
        export_margin: "normal".into(),
        export_default_dir: TextEdit::new(""),
        export_auto_create_dir: false,
        recent_exports: Vec::new(),
        math: rune_kit::math::Client::default(),
        image_cache: ImageCache::new(Arc::new(|| {})),
        images: std::collections::HashMap::new(),
        window_placement: None,
    }
}

/// Sample documents are only available to unit tests and explicit debug scenes.
#[cfg(any(test, debug_assertions))]
fn example_session() -> State {
    let mut state = empty_session();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    // Replay scripts may save or rename a bundled document. Use the
    // runner's disposable copy instead of editing the checked-in fixture.
    #[cfg(not(test))]
    let fixtures = std::env::var_os("TYPORA_RUNE_FIXTURES").map(PathBuf::from).unwrap_or(fixtures);
    state.docs.clear();
    for name in ["welcome.md", "markdown-guide.md", "shortcuts.md", "diagrams-and-math.md"] {
        let path = fixtures.join(name);
        let body = std::fs::read_to_string(&path).expect("missing debug fixture");
        let id = state.docs.len() as u32 + 1;
        let doc = Doc::new(id, name, Some(path), &body);
        load_doc_images(&state.image_cache, &mut state.images, &doc);
        state.docs.push(doc);
    }
    state.next_id = state.docs.len() as u32 + 1;
    state.workspace_name = "示例工作区".into();
    state.file_view_tree = true;
    state
}

pub fn init_app() -> State {
    #[cfg(debug_assertions)]
    if rune::is_headless()
        && let Some(scene) = rune::tooling::Args::parse().scene
    {
        if scene == "blank" { return restore_session_mode(None, None, false); }
        if scene == "restored" {
            // app_data_dir() returns None in headless mode unless an isolated
            // TYPORA_RUNE_HOME was supplied by the test runner.
            return restore_session_mode(app_data_dir().as_deref(), None, false);
        }
        return example_session();
    }
    let requested = std::env::args_os()
        .nth(1)
        .filter(|arg| !arg.to_string_lossy().starts_with('-'))
        .or_else(|| std::env::var_os("TYPORA_RUNE_OPEN_PATH"))
        .map(PathBuf::from);
    restore_session_mode(app_data_dir().as_deref(), requested, std::env::var_os("TYPORA_RUNE_NEW_WINDOW").is_some())
}

#[cfg(test)]
fn restore_session(data_dir: Option<&Path>, requested: Option<PathBuf>) -> State {
    restore_session_mode(data_dir, requested, false)
}

fn restore_session_mode(data_dir: Option<&Path>, requested: Option<PathBuf>, fresh_window: bool) -> State {
    let mut state = empty_session();
    let mut tx = Tx::default();
    if let Some(dir) = data_dir {
        if let Some(mut prefs) = load_prefs_from(dir) {
            let title = prefs.active_title.take();
            let root = prefs.workspace.take();
            state.apply_prefs(prefs);
            if !fresh_window && state.restore_workspace && let Some(root) = root.filter(|p| p.is_dir()) {
                state.load_folder(root, &mut tx);
                if let Some(idx) = state.docs.iter().position(|doc| Some(&doc.title) == title.as_ref()) {
                    state.active = idx;
                }
            }
        }
        let restored = if fresh_window { 0 } else { state.restore_drafts(dir) };
        if fresh_window {
            // Separate processes may still own a clean untitled document
            // not represented by an autosave yet. Allocate a distinct range
            // instead of reusing the primary window’s low integer ids.
            let used: std::collections::HashSet<_> = load_drafts_from(dir).iter().map(|d| d.id).collect();
            let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
            let mut id = 0x4000_0000 | (((now as u64 ^ (std::process::id() as u64).wrapping_mul(0x9e37_79b9)) as u32) & 0x0fff_ffff);
            while used.contains(&id) { id += 1; }
            state.doc_mut().id = id;
            state.next_id = id + 1;
        }
        if restored > 0 {
            state.status = format!("已恢复 {restored} 份未保存草稿");
        }
    }
    if let Some(path) = requested.filter(|p| p.is_file()) {
        // Opening a file adds a tab without discarding recovered drafts.
        state.open_path_unchecked(path, &mut tx);
    }
    // Preferences or drafts can select a different document from the first
    // folder entry; resolve local image paths only for the final active one.
    state.refresh_active_images();
    state.observe_history();
    state
}

/// Placement saved by the previous session, applied before the first window
/// is created (`App::window_placement`).
pub fn initial_window_placement() -> Option<WindowPlacement> {
    app_data_dir()
        .and_then(|dir| load_prefs_from(&dir))
        .filter(|prefs| prefs.restore_window_placement)
        .and_then(|prefs| prefs.window)
}

/// Command-line export: render a Markdown file to standalone HTML.
pub fn export_file_to_html(input: &Path, output: &Path, dark: bool) -> Result<(), String> {
    let body = std::fs::read_to_string(input).map_err(|err| format!("{}: {err}", input.display()))?;
    let root = doc_image_root_dir(input, &body);
    let base = root.as_deref().or_else(|| input.parent());
    let html = crate::services::export::markdown_to_html(&body, base, dark, None);
    if let Some(parent) = output.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
    }
    std::fs::write(output, html).map_err(|err| err.to_string())
}

/// Command-line export: render a Markdown file and print it to PDF.
pub fn export_file_to_pdf(input: &Path, output: &Path, dark: bool) -> Result<(), String> {
    let body = std::fs::read_to_string(input).map_err(|err| format!("{}: {err}", input.display()))?;
    let root = doc_image_root_dir(input, &body);
    let base = root.as_deref().or_else(|| input.parent());
    let html = crate::services::export::markdown_to_html(&body, base, dark, None);
    crate::export::print_html_to_pdf(&html, output)
}

/// `dir/stem+ext`, then `dir/stem 1+ext`, `dir/stem 2+ext`, … until unused.
fn unique_child_path(dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let mut index = 0usize;
    loop {
        let name = if index == 0 {
            format!("{stem}{ext}")
        } else {
            format!("{stem} {index}{ext}")
        };
        let candidate = dir.join(name);
        if !candidate.exists() {
            return candidate;
        }
        index += 1;
    }
}

/// Lexically normalize `.` and `..` without touching the filesystem.
fn normalize_path(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// Case-insensitive path comparison key that also works after a file vanished.
/// Canonical Windows paths may carry a `\\?\` verbatim prefix; normalize it out.
fn normalized_path_key(path: &Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| {
        let Some(file_name) = path.file_name() else {
            return path.to_path_buf();
        };
        path.parent()
            .and_then(|parent| parent.canonicalize().ok())
            .map(|parent| parent.join(file_name))
            .unwrap_or_else(|| path.to_path_buf())
    });
    let slashed = resolved.to_string_lossy().replace('\\', "/");
    let trimmed = slashed.strip_prefix("//?/").unwrap_or(&slashed);
    trimmed.to_lowercase()
}

/// Relative path from directory `from` to file `to`, using `/` separators.
fn relative_path(from: &Path, to: &Path) -> String {
    let from_components: Vec<_> = from.components().collect();
    let to_components: Vec<_> = to.components().collect();
    let mut common = 0usize;
    while common < from_components.len() && common < to_components.len() {
        let a = from_components[common].as_os_str().to_string_lossy();
        let b = to_components[common].as_os_str().to_string_lossy();
        if a.eq_ignore_ascii_case(&b) {
            common += 1;
        } else {
            break;
        }
    }
    if common == 0 {
        return to.to_string_lossy().replace('\\', "/");
    }
    let mut parts: Vec<String> = Vec::new();
    for _ in common..from_components.len() {
        parts.push("..".into());
    }
    for component in &to_components[common..] {
        parts.push(component.as_os_str().to_string_lossy().into_owned());
    }
    parts.join("/")
}

/// Expand image folder placeholders: `${filename}`, `${title}`, `${date}`,
/// Read a simple scalar from leading YAML front matter (`---` fenced block).
/// Rank a Quick Open candidate: title prefix, title substring, path substring,
/// then subsequence (for example `mgd` matches `markdown-guide.md`).
fn quick_match_score(title: &str, detail: &str, query: &str) -> Option<u8> {
    if query.is_empty() || title.starts_with(query) {
        return Some(0);
    }
    if title.contains(query) {
        return Some(1);
    }
    if detail.contains(query) {
        return Some(2);
    }
    fn subsequence(haystack: &str, needle: &str) -> bool {
        let mut chars = haystack.chars();
        needle.chars().all(|wanted| chars.any(|candidate| candidate == wanted))
    }
    if subsequence(title, query) {
        Some(3)
    } else if query.contains(['/', '\\']) && subsequence(detail, query) {
        Some(4)
    } else {
        None
    }
}

fn front_matter_value(text: &str, key: &str) -> Option<String> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    for line in lines {
        let trimmed = line.trim();
        if trimmed == "---" || trimmed == "..." {
            break;
        }
        let Some((name, value)) = trimmed.split_once(':') else { continue };
        if name.trim().eq_ignore_ascii_case(key) {
            let value = value.trim().trim_matches(['"', '\'']);
            if !value.is_empty() {
                return Some(value.to_string());
            }
        }
    }
    None
}

/// Resolve the local directory named by YAML `typora-root-url` for a document.
fn doc_image_root_dir(doc_path: &Path, text: &str) -> Option<PathBuf> {
    let value = front_matter_value(text, "typora-root-url")?;
    if value.starts_with("http://") || value.starts_with("https://") || value.starts_with("data:") {
        return None;
    }
    let raw = Path::new(&value);
    if raw.is_absolute() {
        Some(normalize_path(raw))
    } else {
        let base = doc_path.parent().unwrap_or_else(|| Path::new("."));
        let trimmed = value.trim_start_matches(['/', '\\']);
        Some(normalize_path(&base.join(trimmed)))
    }
}

/// Expand image folder placeholders: `${filename}`, `${title}`, `${date}`,
/// `${year}`, `${month}`, `${day}`, `${time}`.
fn expand_path_placeholders(template: &str, doc_path: &Path) -> String {
    let seconds = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    expand_path_at(template, doc_path, seconds)
}

fn expand_path_at(template: &str, doc_path: &Path, seconds: i64) -> String {
    let stem = doc_path.file_stem().and_then(|s| s.to_str()).unwrap_or("document");
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    template
        .replace("${filename}", stem)
        .replace("${title}", stem)
        .replace("${date}", &format!("{year:04}-{month:02}-{day:02}"))
        .replace("${year}", &format!("{year:04}"))
        .replace("${month}", &format!("{month:02}"))
        .replace("${day}", &format!("{day:02}"))
        .replace("${time}", &format!("{:02}-{:02}-{:02}", rem / 3600, (rem % 3600) / 60, rem % 60))
}

/// Discover actual Markdown image destinations using the shared parser. This
/// covers escaped parentheses, reference images and angle-bracket paths,
/// and ignores lookalike image syntax inside code.
fn image_sources(text: &str) -> Vec<String> {
    use rune_markdown::{Event, Parser, Tag};
    let mut out = Vec::new();
    for event in Parser::new_ext(text, crate::markdown::document_options()) {
        if let Event::Start(Tag::Image { dest_url, .. }) = event {
            if !dest_url.is_empty() && !dest_url.contains("://")
                && !dest_url.starts_with("data:") && !dest_url.starts_with('#')
                && !out.iter().any(|existing| existing == dest_url.as_ref())
            {
                out.push(dest_url.into_owned());
            }
        }
    }
    out
}

/// Synchronously decode the local images a document refers to and register their
/// ready handles keyed by the source string Markdown passes to `images()`.
fn load_doc_images(
    cache: &ImageCache,
    images: &mut std::collections::HashMap<String, Image>,
    doc: &Doc,
) {
    let base = doc
        .path
        .as_ref()
        .and_then(|p| p.parent())
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    let root_dir = doc
        .path
        .as_deref()
        .and_then(|p| doc_image_root_dir(p, &doc.text.text));
    for src in image_sources(&doc.text.text) {
        if images.contains_key(&src) {
            continue;
        }
        let candidate = Path::new(&src);
            let path = if candidate.is_absolute() {
                candidate.to_path_buf()
            } else if let Some(root) = &root_dir {
                root.join(candidate)
            } else {
                base.join(candidate)
            };
        if !path.is_file() {
            continue;
        }
        let image = cache.file(&path, 1200.0, 1.25);
        let _ = image.wait();
        images.insert(src, image);
    }
}

impl State {
    /// Deactivating a window or dismissing a popup must not cancel an edit.
    pub fn dismiss_transient_menus(&mut self) {
        self.menu = None;
        self.menu_submenu = None;
        self.context_menu = None;
        self.sidebar_menu_open = false;
        self.sidebar_hovered = false;
    }

    /// Whether a full-screen UI layer owns pointer, wheel and keyboard input.
    pub fn has_blocking_overlay(&self) -> bool {
        self.menu.is_some()
            || self.sidebar_menu_open
            || self.context_menu.is_some()
            || self.rename_dialog.is_some()
            || self.link_dialog.is_some()
            || self.delete_confirm.is_some()
            || self.revert_confirm.is_some()
            || self.close_confirm.is_some()
            || self.image_create_prompt.is_some()
            || self.properties_doc.is_some()
            || self.workspace_search_open
            || self.about_open
            || self.word_count_open
            || self.emoji_open
            || self.settings_open
            || self.quick_open
    }

    /// Let a long list reach the top before opening its search field.
    pub fn should_open_find_on_sidebar_overscroll(&self, delta_y: f32) -> bool {
        self.sidebar_open
            && matches!(self.sidebar_tab, SidebarTab::Files | SidebarTab::Outline)
            && !self.has_blocking_overlay()
            && self.view_mode == ViewMode::Live
            && !self.find_open
            && !self.find_bar_open
            && self.sidebar_scroll_y <= 0.5
            && delta_y > 0.0
    }

    /// Suspend the current live editor before a temporary sidebar query owns
    /// focus. All sidebar find entry points use this so block and continuous
    /// document editors resume identically.
    pub fn begin_sidebar_find(&mut self, tx: &mut Tx) {
        self.resume_after_find |= self.editing_block.is_some()
            || self.writing_doc == Some(self.doc().id);
        self.commit_block();
        self.find_open = true;
        tx.focus_when_shown("sidebar-find-input", false);
    }

    pub fn dismiss_sidebar_find(&mut self, tx: &mut Tx) {
        if self.find_bar_open {
            self.status.clear();
        }
        let resume = self.resume_after_find;
        self.close_find();
        if resume {
            self.resume_live_selection(tx);
        }
        self.restore_input_focus(tx);
    }

    /// The only in-memory page is not an entry in the filesystem browser.
    /// This remains true while typing, not just before the first keystroke.
    pub fn sidebar_files_empty(&self) -> bool {
        self.workspace_dir.is_none() && self.docs.len() == 1 && self.doc().path.is_none()
    }

    pub fn is_pristine_session(&self) -> bool {
        self.workspace_dir.is_none()
            && self.docs.len() == 1
            && self.doc().path.is_none()
            && !self.doc().dirty
            && self.doc().text.text.is_empty()
            && self.editing_block.is_none()
    }

    pub fn focus_empty_page(&self, tx: &mut Tx) {
        if !self.read_only && self.view_mode == ViewMode::Live && self.doc().text.text.is_empty()
            && !self.has_blocking_overlay() && !self.find_bar_open && !self.find_open
        {
            tx.focus_when_shown("writing-editor", false);
        }
    }

    pub fn doc(&self) -> &Doc {
        &self.docs[self.active.min(self.docs.len().saturating_sub(1))]
    }

    pub fn doc_mut(&mut self) -> &mut Doc {
        let idx = self.active.min(self.docs.len().saturating_sub(1));
        &mut self.docs[idx]
    }

    pub fn palette(&self) -> theme::Theme {
        let mut palette = theme::named_theme(self.current_theme());
        palette.body_font = self.body_font;
        palette
    }

    pub fn sync_title(&self, tx: &mut Tx) {
        let doc = self.doc();
        let title = if doc.title.is_empty() || self.is_pristine_session() {
            crate::WINDOW_TITLE.to_string()
        } else {
            format!("{} - {}", doc.title, crate::WINDOW_TITLE)
        };
        tx.set_title(title);
    }

    pub fn refresh_active_images(&mut self) {
        let mut images = std::collections::HashMap::new();
        load_doc_images(&self.image_cache, &mut images, self.doc());
        self.images = images;
    }

    pub fn select_doc(&mut self, idx: usize, tx: &mut Tx) {
        if idx < self.docs.len() {
            if self.active == idx {
                self.restore_input_focus(tx);
                return;
            }
            self.clear_preview_selection();
            self.commit_block();
            self.close_find();
            self.reset_history();
            self.active = idx;
            self.refresh_active_images();
            self.observe_history();
            self.restore_input_focus(tx);
            self.active_heading = None;
            self.scroll_y = -1.0;
            self.spy_follow_scroll = false;
            self.status.clear();
            self.sync_title(tx);
            self.save_prefs();
        }
    }

    pub fn next_document(&mut self, tx: &mut Tx) {
        if self.docs.len() > 1 {
            self.select_doc((self.active + 1) % self.docs.len(), tx);
        }
    }

    pub fn new_doc(&mut self, tx: &mut Tx) {
        self.request_workspace_action(PendingAction::NewDocument, tx);
    }

    fn new_doc_unchecked(&mut self, tx: &mut Tx) {
        self.commit_block();
        self.close_find();
        if self.is_pristine_session() {
            self.focus_empty_page(tx);
            return;
        }
        self.reset_history();
        let id = self.next_id;
        self.next_id += 1;
        let title = format!("未命名-{id}");
        self.docs.push(Doc::new(id, &title, None, ""));
        self.active = self.docs.len() - 1;
        self.refresh_active_images();
        self.view_mode = ViewMode::Live;
        self.active_heading = None;
        self.scroll_y = -1.0;
        self.spy_follow_scroll = false;
        self.status = "已新建文档".into();
        self.observe_history();
        self.focus_empty_page(tx);
        self.sync_title(tx);
        self.save_prefs();
    }

    /// Help is opened on demand. A user's own second or third document is
    /// never a substitute for the reference pages.
    pub fn open_quick_start(&mut self, tx: &mut Tx) {
        self.open_help("快速入门", include_str!("../fixtures/quick-start.md"), tx);
    }

    pub fn open_markdown_guide(&mut self, tx: &mut Tx) {
        self.open_help("Markdown 参考", include_str!("../fixtures/markdown-guide.md"), tx);
    }

    pub fn open_shortcuts(&mut self, tx: &mut Tx) {
        self.open_help("快捷键", include_str!("../fixtures/shortcuts.md"), tx);
    }

    fn open_help(&mut self, title: &str, body: &str, tx: &mut Tx) {
        self.commit_block();
        let idx = self.docs.iter().position(|doc| {
            doc.path.is_none() && !doc.dirty && doc.title == title && doc.text.text == body
        }).unwrap_or_else(|| {
            let id = self.next_id;
            self.next_id += 1;
            self.docs.push(Doc::new(id, title, None, body));
            self.docs.len() - 1
        });
        self.view_mode = ViewMode::Live;
        self.select_doc(idx, tx);
    }

    pub fn open_dialog(&mut self, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: "打开 Markdown 文件".into(),
            ..FileDialogOptions::default()
        }
        .filter("Markdown", &["md", "markdown", "mdown", "txt"]);
        tx.open_files(options, |s: &mut State, result, tx: &mut Tx| match result {
            Ok(Some(paths)) => {
                s.request_workspace_action(PendingAction::OpenPaths(paths), tx);
            }
            Ok(None) => s.restore_input_focus(tx),
            Err(err) => {
                s.status = format!("无法打开文件对话框：{err}");
                s.restore_input_focus(tx);
            }
        });
    }

    pub fn open_path(&mut self, path: PathBuf, tx: &mut Tx) {
        self.request_workspace_action(PendingAction::OpenPaths(vec![path]), tx);
    }

    fn open_path_unchecked(&mut self, path: PathBuf, tx: &mut Tx) {
        self.commit_block();
        let normalized = path.canonicalize().unwrap_or_else(|_| path.clone());
        if let Some(idx) = self.docs.iter().position(|d| {
            d.path
                .as_ref()
                .is_some_and(|p| p.canonicalize().unwrap_or_else(|_| p.clone()) == normalized)
        }) {
            self.record_recent_file(&path);
            self.select_doc(idx, tx);
            return;
        }
        match std::fs::read_to_string(&path) {
            Ok(body) => {
                let id = self.next_id;
                self.next_id += 1;
                let title = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("未命名.md")
                    .to_string();
                if self.docs.len() == 1 && self.doc().path.is_none() && !self.doc().dirty && self.doc().text.text.is_empty() && self.editing_block.is_none() {
                    self.docs.clear();
                }
                self.docs.push(Doc::new(id, &title, Some(path.clone()), &body));
                self.active = self.docs.len() - 1;
                self.refresh_active_images();
                self.view_mode = ViewMode::Live;
                self.active_heading = None;
                self.scroll_y = -1.0;
                self.spy_follow_scroll = false;
                self.reset_history();
                self.observe_history();
                self.focus_empty_page(tx);
                self.status = format!("已打开 {title}");
                self.sync_title(tx);
                self.record_recent_file(&path);
                self.save_prefs();
            }
            Err(err) => self.status = format!("无法读取文件：{err}"),
        }
    }

    pub fn open_folder_dialog(&mut self, tx: &mut Tx) {
        self.sidebar_menu_open = false;
        let options = FileDialogOptions {
            title: "打开文件夹".into(),
            ..FileDialogOptions::default()
        };
        tx.open_folder(options, |s: &mut State, result, tx: &mut Tx| match result {
            Ok(Some(path)) => s.open_folder(path, tx),
            Ok(None) => s.restore_input_focus(tx),
            Err(err) => {
                eprintln!("typora-rune: folder picker: {err}");
                s.status = "无法打开系统文件夹选择器，请检查桌面环境后重试".into();
                s.restore_input_focus(tx);
            }
        });
    }

    pub fn import_markdown_dialog(&mut self, tx: &mut Tx) {
        self.commit_block();
        let options = FileDialogOptions {
            title: "导入文档".into(),
            ..FileDialogOptions::default()
        }
        .filter("文档", &["md", "markdown", "mdown", "docx", "rst", "tex", "html", "htm"]);
        tx.open_files(options, |s: &mut State, result, tx: &mut Tx| match result {
            Ok(Some(paths)) => {
                if let Err(err) = s.import_markdown_paths(&paths, tx) {
                    s.status = format!("导入失败：{err}");
                }
            }
            Ok(None) => {}
            Err(err) => s.status = format!("无法打开导入对话框：{err}"),
        });
    }

    /// Copy selected external Markdown documents or convert supported Pandoc
    /// formats into the active workspace (or document folder), without overwriting.
    pub fn import_markdown_paths(&mut self, sources: &[PathBuf], tx: &mut Tx) -> Result<usize, String> {
        let dest_dir = self
            .workspace_dir
            .clone()
            .or_else(|| self.doc().path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf))
            .ok_or_else(|| "请先打开工作区文件夹或保存当前文档，再导入 Markdown".to_string())?;
        if !dest_dir.is_dir() {
            return Err(format!("目标文件夹不存在：{}", dest_dir.display()));
        }
        let mut prepared = Vec::new();
        for source in sources {
            let ext = source
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            let direct_markdown = crate::services::files::is_markdown_path(source);
            let converted = if direct_markdown { None } else { Some(crate::services::pandoc::import_text(source)?) };
            let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("imported");
            let ext_dot = if direct_markdown { format!(".{ext}") } else { ".md".into() };
            prepared.push((source, stem.to_owned(), ext_dot, converted));
        }
        let mut imported = Vec::new();
        for (source, stem, ext_dot, converted) in prepared {
            let direct = dest_dir.join(format!("{stem}{ext_dot}"));
            let target = if direct.exists() { unique_child_path(&dest_dir, &stem, &ext_dot) } else { direct };
            if let Some(document) = converted {
                document.write(&target).map_err(|err| format!("{}：{err}", source.display()))?;
            } else {
                std::fs::copy(source, &target).map_err(|err| format!("{}：{err}", source.display()))?;
            }
            imported.push(target);
        }
        if imported.is_empty() {
            return Err("没有可导入的文档".into());
        }
        let count = imported.len();
        self.request_workspace_action(PendingAction::OpenPaths(imported), tx);
        self.status = format!("已导入 {count} 个 Markdown 文件到：{}", dest_dir.display());
        Ok(count)
    }

    /// Replace the working set with Markdown files found recursively under
    /// `folder`. Nested files are listed with their relative POSIX-style path.
    pub fn open_folder(&mut self, folder: PathBuf, tx: &mut Tx) {
        self.request_workspace_action(PendingAction::OpenFolder(folder), tx);
    }

    fn open_folder_unchecked(&mut self, folder: PathBuf, tx: &mut Tx) -> bool {
        let opened = self.load_folder(folder, tx);
        if opened {
            self.save_prefs();
        }
        opened
    }

    /// Startup restores the selected file and drafts before writing preferences.
    fn load_folder(&mut self, folder: PathBuf, tx: &mut Tx) -> bool {
        self.commit_block();
        let root = crate::services::workspace::workspace_root(&folder);
        if let Err(error) = std::fs::read_dir(&root) {
            self.status = format!("无法打开文件夹 {}：{error}", root.display());
            return false;
        }
        let (files, folders) = crate::services::workspace::scan(&root);
        let has_files = !files.is_empty();
        let name = root
            .file_name()
            .and_then(|n| n.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| root.display().to_string());
        let mut docs = Vec::new();
        for path in files {
            let Ok(body) = std::fs::read_to_string(&path) else {
                continue;
            };
            let title = path
                .strip_prefix(&root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            let id = self.next_id;
            self.next_id += 1;
            let doc = Doc::new(id, &title, Some(path), &body);
            docs.push(doc);
        }
        if docs.is_empty() && has_files {
            self.status = format!("无法读取文件夹中的 Markdown 文件：{}", root.display());
            return false;
        }
        let count = docs.len();
        if docs.is_empty() {
            docs.push(Doc::new(self.next_id, "未命名", None, ""));
            self.next_id += 1;
        }
        self.close_find();
        self.editing_block = None;
        self.block_range = None;
        self.block_edit = TextEdit::new("");
        self.clear_preview_selection();
        self.docs = docs;
        self.sidebar_scroll_y = 0.0;
        self.active = 0;
        self.view_mode = ViewMode::Live;
        self.active_heading = None;
        self.scroll_y = -1.0;
        self.spy_follow_scroll = false;
        self.refresh_active_images();
        self.workspace_name = name.clone();
        self.record_recent_dir(&root);
        self.workspace_dir = Some(root);
        self.workspace_folders = folders;
        self.collapsed_groups.clear();
        self.root_collapsed = false;
        self.status = format!("已打开文件夹 {name}：{count} 个 Markdown 文件");
        self.reset_history();
        self.observe_history();
        self.sync_title(tx);
        self.focus_empty_page(tx);
        true
    }

    /// Leave the folder without reopening debug fixtures.
    pub fn close_folder_workspace(&mut self, tx: &mut Tx) {
        if self.workspace_dir.is_none() {
            return;
        }
        self.request_workspace_action(PendingAction::CloseFolderWorkspace, tx);
    }

    fn close_folder_workspace_unchecked(&mut self, tx: &mut Tx) {
        self.commit_block();
        self.close_find();
        self.editing_block = None;
        self.block_range = None;
        self.block_edit = TextEdit::new("");
        self.block_visual = TextEdit::new("").rich();
        self.writing_doc = None;
        self.docs = vec![Doc::new(self.next_id, "未命名", None, "")];
        self.next_id += 1;
        self.images.clear();
        self.active = 0;
        self.view_mode = ViewMode::Live;
        self.active_heading = None;
        self.scroll_y = -1.0;
        self.spy_follow_scroll = false;
        self.workspace_name.clear();
        self.workspace_dir = None;
        self.workspace_folders.clear();
        self.collapsed_groups.clear();
        self.root_collapsed = false;
        self.status = "已关闭文件夹工作区".into();
        self.sidebar_scroll_y = 0.0;
        self.reset_history();
        self.observe_history();
        self.focus_empty_page(tx);
        self.sync_title(tx);
        self.save_prefs();
    }

    pub fn save(&mut self, tx: &mut Tx) {
        let Some(path) = self.doc().path.clone() else {
            self.save_as(tx);
            return;
        };
        self.commit_for_save(tx);
        let doc = self.doc();
        let body = doc.text.text.clone();
        let title = doc.title.clone();
        match std::fs::write(&path, body) {
            Ok(()) => {
                self.doc_mut().dirty = false;
                self.clear_active_draft();
                self.status = format!("已保存 {title}");
                tx.set_document_edited(false);
            }
            Err(err) => self.status = format!("保存失败：{err}"),
        }
    }

    /// Save dirty named documents directly and ask for a destination for
    /// every untitled document. Cancelling a picker leaves it and remaining
    /// untitled documents unchanged.
    pub fn save_all_open(&mut self, tx: &mut Tx) {
        self.commit_for_save(tx);
        let mut saved = 0;
        let mut errors = 0;
        let mut untitled = Vec::new();
        let dir = app_data_dir();
        for doc in &mut self.docs {
            if !doc.dirty { continue; }
            let Some(path) = &doc.path else { untitled.push(doc.id); continue; };
            match std::fs::write(path, &doc.text.text) {
                Ok(()) => {
                    doc.dirty = false;
                    saved += 1;
                    if let Some(dir) = &dir { clear_draft_in(dir, doc.id); }
                }
                Err(_) => errors += 1,
            }
        }
        self.save_all_untitled(untitled, saved, errors, tx);
    }

    fn save_all_untitled(&mut self, mut ids: Vec<u32>, saved: usize, errors: usize, tx: &mut Tx) {
        self.sync_title(tx);
        tx.set_document_edited(self.doc().dirty);
        self.status = format!("保存全部：成功 {saved}，未命名 {}，失败 {errors}", ids.len());
        if ids.is_empty() { return; }
        let id = ids.remove(0);
        let Some(doc) = self.docs.iter().find(|d| d.id == id && d.dirty && d.path.is_none()) else {
            self.save_all_untitled(ids, saved, errors, tx);
            return;
        };
        let options = FileDialogOptions {
            title: format!("保存 {}", doc.title),
            file_name: Some(format!("{}.md", doc.title)),
            directory: self.workspace_dir.clone(),
            ..FileDialogOptions::default()
        }.filter("Markdown", &["md", "markdown", "txt"]);
        tx.save_file(options, move |s: &mut State, result, tx| {
            let Ok(Some(path)) = result else {
                s.status = format!("已停止保存全部：成功 {saved}，未保存 {}，失败 {errors}", ids.len() + 1);
                return;
            };
            // Bind the dialog to its document id, not the currently selected tab.
            if s.docs.iter().any(|d| d.id != id && d.path.as_ref().is_some_and(|p| normalize_path(p) == normalize_path(&path))) {
                s.status = "保存全部失败：目标路径已被其他打开的文档使用".into();
                return;
            }
            let title = s.relative_doc_title(&path);
            let Some(doc) = s.docs.iter_mut().find(|doc| doc.id == id) else { return; };
            match std::fs::write(&path, &doc.text.text) {
                Ok(()) => {
                    doc.path = Some(path.clone());
                    doc.title = title;
                    doc.dirty = false;
                    if let Some(dir) = app_data_dir() { clear_draft_in(&dir, id); }
                    s.record_recent_file(&path);
                    s.refresh_active_images();
                    s.save_all_untitled(ids, saved + 1, errors, tx);
                }
                Err(err) => s.status = format!("保存全部失败：{err}，未保存 {} 份文档", ids.len() + 1),
            }
        });
    }

    /// Clean files can be refreshed immediately; dirty ones need confirmation.
    pub fn reload_active(&mut self, tx: &mut Tx) {
        self.commit_block();
        if self.doc().path.is_none() { return; }
        if self.doc().dirty {
            self.begin_revert_active();
        } else {
            self.revert_confirm = Some(self.doc().id);
            self.confirm_revert(tx);
        }
    }

    pub fn save_as(&mut self, tx: &mut Tx) {
        let doc = self.doc();
        let id = doc.id;
        let options = FileDialogOptions {
            title: "另存为".into(),
            file_name: Some(doc.title.clone()),
            directory: doc.path.as_ref().and_then(|p| p.parent().map(Path::to_path_buf)).or_else(|| self.workspace_dir.clone()),
            ..FileDialogOptions::default()
        }
        .filter("Markdown", &["md", "markdown", "txt"]);
        tx.save_file(options, move |s: &mut State, result, tx: &mut Tx| match result {
            Ok(Some(path)) => {
                if s.docs.iter().any(|doc| doc.id != id && doc.path.as_ref().is_some_and(|p| normalized_path_key(p) == normalized_path_key(&path))) {
                    s.status = "另存为失败：目标路径已被其他打开的文档使用".into();
                    return;
                }
                if s.doc().id == id { s.commit_for_save(tx); }
                let Some(doc) = s.docs.iter().find(|doc| doc.id == id) else { return; };
                let body = doc.text.text.clone();
                let title = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("未命名.md")
                    .to_string();
                match std::fs::write(&path, body) {
                    Ok(()) => {
                        let Some(doc) = s.docs.iter_mut().find(|doc| doc.id == id) else { return; };
                        doc.path = Some(path.clone());
                        doc.title = title.clone();
                        doc.dirty = false;
                        if let Some(dir) = app_data_dir() { clear_draft_in(&dir, id); }
                        s.refresh_active_images();
                        s.status = format!("已保存 {title}");
                        s.sync_title(tx);
                        s.record_recent_file(&path);
                        s.save_prefs();
                        tx.set_document_edited(s.doc().dirty || (s.doc().id != id && s.editing_block.is_some()));
                    }
                    Err(err) => s.status = format!("保存失败：{err}"),
                }
            }
            Ok(None) => s.restore_input_focus(tx),
            Err(err) => {
                s.status = format!("无法打开保存对话框：{err}");
                s.restore_input_focus(tx);
            }
        });
    }

    /// Export the active document as a self-contained HTML file. Local images
    /// are embedded as data URIs; the source document and dirty state are untouched.
    pub fn export_html_to(&mut self, path: &Path) -> Result<(), String> {
        self.commit_block();
        let html = self.current_html_for_export();
        std::fs::write(path, html).map_err(|err| err.to_string())?;
        self.status = format!(
            "已导出 HTML：{}（{} 词）",
            path.file_name().and_then(|n| n.to_str()).unwrap_or("export.html"),
            word_count(&self.doc().text.text)
        );
        self.record_recent_export(path);
        Ok(())
    }

    fn current_html_for_export(&self) -> String {
        let doc = self.doc();
        let doc_base = doc.path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf);
        let root = doc
            .path
            .as_deref()
            .and_then(|p| doc_image_root_dir(p, &doc.text.text));
        let base = root.as_deref().or(doc_base.as_deref());
        let title = doc.title.strip_suffix(".md").unwrap_or(&doc.title);
        let theme = if self.export_follow_theme { self.current_theme() } else { theme::ThemeName::default() };
        let mut html = crate::export::markdown_to_html_with_theme(&doc.text.text, base, theme, Some(title), self.hard_breaks, self.auto_links, self.markdown_highlight);
        if self.export_follow_theme && let Some(css) = self.body_font.css() {
            html = html.replacen("</style>", &format!("html,body{{font-family:{css}}}</style>"), 1);
        }
        if self.wrap_code {
            html = html.replacen("</style>", "pre{white-space:pre-wrap;overflow-wrap:anywhere}</style>", 1);
        }
        if self.export_paper != "A4" {
            html = html.replace("@page{size:A4;", &format!("@page{{size:{};", self.export_paper));
        }
        let margin = match self.export_margin.as_str() {
            "narrow" => "10mm 10mm",
            "wide" => "25mm 20mm",
            _ => "15mm 13mm",
        };
        if margin != "15mm 13mm" {
            html = html.replace(
                &format!("@page{{size:{};margin:15mm 13mm}}", self.export_paper),
                &format!("@page{{size:{};margin:{margin}}}", self.export_paper),
            );
        }
        html
    }

    /// Print the active document to PDF through installed Edge/Chrome headless.
    /// Blocks the UI thread for roughly one to two seconds while the engine runs.
    pub fn export_pdf_to(&mut self, path: &Path) -> Result<(), String> {
        self.commit_block();
        let html = self.current_html_for_export();
        crate::export::print_html_to_pdf(&html, path)?;
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("export.pdf");
        let size = std::fs::metadata(path).map(|m| m.len()).unwrap_or(0);
        self.status = format!("已导出 PDF：{name}（{:.1} KB）", size as f64 / 1024.0);
        self.record_recent_export(path);
        Ok(())
    }

    pub fn export_pdf_dialog(&mut self, tx: &mut Tx) {
        self.commit_block();
        let stem = self
            .doc()
            .title
            .strip_suffix(".md")
            .unwrap_or(&self.doc().title)
            .to_string();
        let options = FileDialogOptions {
            title: "导出 PDF".into(),
            file_name: Some(format!("{stem}.pdf")),
            directory: self.resolved_export_directory(),
            ..FileDialogOptions::default()
        }
        .filter("PDF 文档", &["pdf"]);
        tx.save_file(options, |s: &mut State, result, _tx: &mut Tx| match result {
            Ok(Some(path)) => {
                if let Err(err) = s.export_pdf_to(&path) {
                    s.status = format!("导出 PDF 失败：{err}");
                }
            }
            Ok(None) => {}
            Err(err) => s.status = format!("无法打开导出对话框：{err}"),
        });
    }

    /// Resolve the user's default export folder. Empty means let the OS file
    /// dialog choose its usual location. Relative values resolve against the
    /// workspace root (or active document folder); missing folders are ignored.
    pub fn resolved_export_directory(&self) -> Option<PathBuf> {
        let raw = self.export_default_dir.text.trim();
        if raw.is_empty() {
            return None;
        }
        let expanded = self
            .doc()
            .path
            .as_deref()
            .map(|doc| expand_path_placeholders(raw, doc))
            .unwrap_or_else(|| raw.to_string());
        let path = Path::new(&expanded);
        let candidate = if path.is_absolute() {
            normalize_path(path)
        } else {
            let base = self
                .workspace_dir
                .clone()
                .or_else(|| self.doc().path.as_ref().and_then(|p| p.parent()).map(Path::to_path_buf))
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_else(|| PathBuf::from("."));
            normalize_path(&base.join(path))
        };
        if !candidate.exists() && self.export_auto_create_dir {
            let _ = std::fs::create_dir_all(&candidate);
        }
        candidate.is_dir().then_some(candidate)
    }

    /// Build a print-ready PDF of the active document (respecting theme,
    /// paper, margins and syntax highlighting) in the temporary folder and
    /// hand it to the system's default PDF viewer for preview/printing.
    pub fn print_preview(&mut self, tx: &mut Tx) {
        self.commit_block();
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join("typora-rune-print");
        if let Err(err) = std::fs::create_dir_all(&dir) {
            self.status = format!("无法创建打印临时目录：{err}");
            return;
        }
        let stem = self
            .doc()
            .title
            .strip_suffix(".md")
            .unwrap_or(&self.doc().title)
            .replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "_");
        let path = dir.join(format!("{stem}-{stamp}.pdf"));
        match self.export_pdf_to(&path) {
            Ok(()) => {
                // Temporary print artifacts should not appear in recent exports.
                self.recent_exports.retain(|existing| existing != &path);
                self.save_prefs();
                self.status = format!("已生成打印预览 PDF（{}），正在用默认查看器打开…", path.display());
                let _ = tx.open_path(&path);
            }
            Err(err) => self.status = format!("生成打印预览失败：{err}"),
        }
    }

    pub fn record_recent_export(&mut self, path: &Path) {
        let normalized = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        let key = normalized_path_key(&normalized);
        self.recent_exports.retain(|existing| normalized_path_key(existing) != key);
        self.recent_exports.insert(0, normalized);
        self.recent_exports.truncate(10);
        self.save_prefs();
    }

    pub fn open_recent_export(&mut self, path: &Path, tx: &mut Tx) {
        if !path.is_file() {
            let missing_key = normalized_path_key(path);
            self.recent_exports.retain(|existing| normalized_path_key(existing) != missing_key);
            self.save_prefs();
            self.status = "最近导出的文件已不存在，已从列表移除".into();
            return;
        }
        match tx.open_path(path) {
            Ok(()) => self.status = format!("已打开导出文件：{}", path.display()),
            Err(err) => self.status = format!("无法打开导出文件：{err}"),
        }
    }

    pub fn clear_recent_exports(&mut self) {
        self.recent_exports.clear();
        self.save_prefs();
        self.status = "已清除最近导出".into();
    }

    pub fn export_pandoc_dialog(&mut self, format: crate::services::pandoc::ExportFormat, tx: &mut Tx) {
        self.commit_block();
        let stem = self.doc().title.strip_suffix(".md").unwrap_or(&self.doc().title);
        let options = FileDialogOptions {
            title: format!("导出 {}", format.label()),
            file_name: Some(format!("{stem}.{}", format.extension())),
            directory: self.resolved_export_directory(),
            ..FileDialogOptions::default()
        }.filter(format.label(), &[format.extension()]);
        tx.save_file(options, move |s: &mut State, result, tx: &mut Tx| match result {
            Ok(Some(path)) => {
                let result = if format.is_binary() {
                    crate::services::pandoc::export_binary(&s.current_html_for_export(), format, &path)
                } else { crate::services::pandoc::export_text(&s.doc().text.text, format, &path) };
                match result {
                    Ok(()) => {
                        s.record_recent_export(&path);
                        s.status = format!("已导出 {}", format.label());
                        if s.export_open_after { let _ = tx.open_path(&path); }
                    }
                    Err(err) => s.status = format!("导出失败：{err}"),
                }
            }
            Ok(None) => {}
            Err(err) => s.status = format!("无法打开导出对话框：{err}"),
        });
    }

    pub fn export_dialog(&mut self, tx: &mut Tx) {
        self.commit_block();
        let stem = self
            .doc()
            .title
            .strip_suffix(".md")
            .unwrap_or(&self.doc().title)
            .to_string();
        let options = FileDialogOptions {
            title: "导出 HTML".into(),
            file_name: Some(format!("{stem}.html")),
            directory: self.resolved_export_directory(),
            ..FileDialogOptions::default()
        }
        .filter("HTML 文档", &["html", "htm"]);
        tx.save_file(options, |s: &mut State, result, tx: &mut Tx| match result {
            Ok(Some(path)) => {
                match s.export_html_to(&path) {
                    Ok(()) => {
                        if s.export_open_after {
                            let _ = tx.open_path(&path);
                        }
                    }
                    Err(err) => s.status = format!("导出失败：{err}"),
                }
            }
            Ok(None) => {}
            Err(err) => s.status = format!("无法打开导出对话框：{err}"),
        });
    }

    pub fn toggle_focus_mode(&mut self, tx: &mut Tx) {
        self.focus_mode = !self.focus_mode;
        if self.focus_mode && self.editing_block.is_none() && !self.read_only && self.view_mode == ViewMode::Live {
            let caret = self.doc().text.focus;
            if let Some(index) = self.blocks().iter().position(|r| r.start <= caret && caret <= r.end) {
                self.start_block(index, tx);
            }
        }
    }

    pub fn request_typewriter_center(&mut self) {
        if self.typewriter_mode && self.editing_block.is_some() {
            self.typewriter_request = self.typewriter_request.wrapping_add(1);
        }
    }

    pub fn toggle_typewriter_mode(&mut self, tx: &mut Tx) {
        self.typewriter_mode = !self.typewriter_mode;
        if self.typewriter_mode && self.editing_block.is_some() {
            self.request_typewriter_center();
            tx.scroll_center_in("live-scroll", "block-editor");
        }
    }

    pub fn toggle_always_on_top(&mut self) {
        if let Some(window) = &self.window_handle {
            self.always_on_top = !self.always_on_top;
            window.set_always_on_top(self.always_on_top);
        }
    }

    pub fn toggle_read_only(&mut self, tx: &mut Tx) {
        self.commit_block();
        self.writing_doc = None;
        self.read_only = !self.read_only;
        if self.read_only {
            self.replace_open = false;
            tx.blur();
        } else if self.view_mode == ViewMode::Source {
            tx.focus_when_shown("source-editor", false);
        } else {
            self.focus_empty_page(tx);
        }
        self.status = if self.read_only { "只读模式" } else { "编辑模式" }.into();
    }

    pub fn toggle_source(&mut self, tx: &mut Tx) {
        self.clear_preview_selection();
        self.footer_hint = None;
        self.sidebar_hovered = false;
        self.sidebar_menu_open = false;
        self.resizing_sidebar = false;
        self.status.clear();
        let was_editing = self.editing_block.is_some() || self.writing_doc.is_some() || self.resume_after_find;
        self.close_find();
        self.active_heading = None;
        self.spy_follow_scroll = false;
        self.scroll_y = -1.0;
        if self.view_mode == ViewMode::Live {
            self.resume_after_source = was_editing;
            let closing = self.visible_closing_markers();
            self.commit_block();
            if closing > 0 {
                let edit = &mut self.doc_mut().text;
                let end = edit.focus + closing;
                if edit.text.get(edit.focus..end).is_some_and(|s| s.chars().all(|c| matches!(c, '*' | '_'))) {
                    edit.set_selection(end, end);
                }
            }
            self.writing_doc = None;
            self.view_mode = ViewMode::Source;
            tx.focus_when_shown("source-editor", false);
        } else {
            self.view_mode = ViewMode::Live;
            if std::mem::take(&mut self.resume_after_source) && !self.read_only {
                self.resume_live_selection(tx);
            } else {
                self.focus_empty_page(tx);
            }
        }
        // A view change is not a text edit and must not clear undo or redo.
        self.observe_history();
        tx.animated();
    }

    /// Source mode borrows the whole window without changing saved sidebar preferences.
    pub fn sidebar_visible(&self) -> bool {
        self.sidebar_open && self.view_mode == ViewMode::Live
    }

    pub fn source_cursor_changed(&mut self, _: &mut Tx) {
        self.resume_after_source = true;
    }

    pub fn begin_revert_active(&mut self) {
        self.commit_block();
        let doc = self.doc();
        if doc.path.is_none() {
            self.status = "文档尚未保存到磁盘，无法恢复".into();
            return;
        }
        if !doc.dirty {
            self.status = "文档没有未保存的修改".into();
            return;
        }
        self.revert_confirm = Some(doc.id);
        self.menu = None;
    }

    pub fn cancel_revert(&mut self) {
        self.revert_confirm = None;
    }

    pub fn confirm_revert(&mut self, tx: &mut Tx) {
        let Some(id) = self.revert_confirm.take() else { return };
        let Some(idx) = self.docs.iter().position(|d| d.id == id) else { return };
        let Some(path) = self.docs[idx].path.clone() else { return };
        match std::fs::read_to_string(&path) {
            Ok(body) => {
                let doc = &mut self.docs[idx];
                doc.text.text = body;
                doc.text.anchor = 0;
                doc.text.focus = 0;
                doc.dirty = false;
                if let Some(dir) = app_data_dir() {
                    clear_draft_in(&dir, id);
                }
                self.reset_history();
                self.status = format!("已恢复到磁盘版本：{}", self.docs[idx].title);
                self.sync_title(tx);
                tx.set_document_edited(false);
                self.save_prefs();
            }
            Err(err) => self.status = format!("恢复失败：{err}"),
        }
    }

    fn remove_document(&mut self, id: u32, tx: &mut Tx, prefix: &str) {
        let Some(idx) = self.docs.iter().position(|d| d.id == id) else {
            return;
        };
        let title = self.docs[idx].title.clone();
        if let Some(path) = self.docs[idx].path.clone().filter(|p| p.is_file()) {
            let path = path.canonicalize().unwrap_or(path);
            self.closed_files.retain(|p| p != &path);
            self.closed_files.insert(0, path);
            self.closed_files.truncate(10);
        }
        if let Some(dir) = app_data_dir() {
            clear_draft_in(&dir, id);
        }
        let removing_active = self.active == idx;
        self.docs.remove(idx);
        if self.docs.is_empty() {
            let new_id = self.next_id;
            self.next_id += 1;
            self.docs.push(Doc::new(new_id, "未命名", None, ""));
            self.active = 0;
        } else if self.active > idx || self.active >= self.docs.len() {
            self.active = self.active.saturating_sub(1).min(self.docs.len() - 1);
        }
        self.close_confirm = None;
        self.revert_confirm = None;
        if removing_active {
            self.refresh_active_images();
            self.editing_block = None;
            self.block_range = None;
            self.clear_preview_selection();
            self.close_find();
            self.reset_history();
            self.observe_history();
            self.active_heading = None;
            self.scroll_y = -1.0;
            self.spy_follow_scroll = false;
        }
        self.status = format!("{prefix}：{title}");
        self.restore_input_focus(tx);
        self.sync_title(tx);
        self.save_prefs();
    }

    pub fn current_theme(&self) -> theme::ThemeName {
        self.theme_name
    }

    pub fn set_theme(&mut self, name: theme::ThemeName) {
        self.theme_name = name;
        self.save_prefs();
    }


    pub fn toggle_sidebar(&mut self) {
        if self.view_mode == ViewMode::Source { return; }
        self.sidebar_hovered = false;
        self.sidebar_menu_open = false;
        if self.find_open {
            self.close_find();
        }
        self.sidebar_open = !self.sidebar_open;
        self.save_prefs();
    }

    pub fn show_outline(&mut self) {
        if self.view_mode == ViewMode::Source { return; }
        self.sidebar_open = true;
        self.close_find();
        self.sidebar_tab = SidebarTab::Outline;
        self.save_prefs();
    }

    pub fn show_file_view(&mut self, tree: bool) {
        if self.view_mode == ViewMode::Source { return; }
        self.sidebar_open = true;
        self.close_find();
        self.sidebar_tab = SidebarTab::Files;
        self.file_view_tree = tree;
        self.save_prefs();
    }

    fn reveal_path(&mut self, path: &Path) {
        self.root_collapsed = false;
        if let Some(root) = &self.workspace_dir
            && let Ok(relative) = path.strip_prefix(root)
        {
            self.collapsed_groups.retain(|key| !relative.starts_with(key));
        }
    }

    #[cfg(not(target_os = "macos"))]
    pub fn reveal_active_file(&mut self, tx: &mut Tx) {
        self.show_file_view(self.file_view_tree);
        if let Some(path) = self.doc().path.clone() {
            self.reveal_path(&path);
            tx.scroll_into_view(format!("file-{}", self.doc().id));
        }
    }

    pub fn set_sidebar_width(&mut self, width: f32) {
        self.sidebar_width = width.clamp(180.0, 420.0);
    }

    pub fn toggle_folder_group(&mut self, group: &str) {
        if let Some(pos) = self.collapsed_groups.iter().position(|g| g == group) {
            self.collapsed_groups.remove(pos);
        } else {
            self.collapsed_groups.push(group.to_string());
        }
    }

    pub fn toggle_root_collapsed(&mut self) {
        self.root_collapsed = !self.root_collapsed;
    }

    // ───────────────────────── undo / redo history ─────────────────────────

    fn history_snapshot(&self) -> HistorySnapshot {
        let doc = self.doc();
        HistorySnapshot {
            doc_id: doc.id,
            doc_text: doc.text.text.clone(),
            doc_anchor: doc.text.anchor,
            doc_focus: doc.text.focus,
            writing: self.writing_doc == Some(doc.id),
            editing_block: self.editing_block,
            block_range: self.block_range.clone(),
            block_text: self.block_edit.text.clone(),
            block_anchor: self.block_edit.anchor,
            block_focus: self.block_edit.focus,
            block_visual: self.block_visual.clone(),
            view_mode: self.view_mode,
        }
    }

    fn reset_history(&mut self) {
        self.writing_doc = None;
        self.resume_after_source = false;
        self.undo_stack.clear();
        self.redo_stack.clear();
        self.undo_observed = None;
    }

    /// Observe the current state as a new checkpoint; if it differs from the
    /// previously observed state, that previous state becomes undoable.
    pub fn record_history_change(&mut self) {
        let current = self.history_snapshot();
        if let Some(previous) = self.undo_observed.replace(current.clone()) {
            if previous != current {
                self.undo_stack.push(previous);
                if self.undo_stack.len() > 200 {
                    self.undo_stack.remove(0);
                }
                self.redo_stack.clear();
            }
        }
    }

    /// Call immediately before a programmatic edit (format command, replace,
    /// task toggle) so the pre-command state is undoable.
    pub fn push_undo_checkpoint(&mut self) {
        let current = self.history_snapshot();
        // Push whenever this state is not already the newest undo entry. This
        // also records the state reached by an Undo before a new command, so a
        // command issued after Undo remains undoable itself.
        if self.undo_stack.last() != Some(&current) {
            self.undo_stack.push(current);
            if self.undo_stack.len() > 200 {
                self.undo_stack.remove(0);
            }
            self.redo_stack.clear();
        }
        self.undo_observed = Some(self.history_snapshot());
    }

    fn restore_history(&mut self, snapshot: HistorySnapshot, tx: &mut Tx) {
        if let Some(doc) = self.docs.iter_mut().find(|d| d.id == snapshot.doc_id) {
            doc.text.text = snapshot.doc_text;
            let len = doc.text.text.len();
            doc.text.set_selection(snapshot.doc_anchor.min(len), snapshot.doc_focus.min(len));
        }
        self.writing_doc = snapshot.writing.then_some(snapshot.doc_id);
        self.editing_block = snapshot.editing_block;
        self.block_range = snapshot.block_range;
        self.block_edit = TextEdit::new(snapshot.block_text);
        let len = self.block_edit.text.len();
        self.block_edit.anchor = snapshot.block_anchor.min(len);
        self.block_edit.focus = snapshot.block_focus.min(len);
        self.block_visual = snapshot.block_visual;
        // A checkpoint can have live Markdown in a block or in the source
        // field. Bring it into the current view without switching modes.
        if self.view_mode == ViewMode::Source {
            self.commit_block();
            self.writing_doc = None;
        } else if snapshot.view_mode == ViewMode::Source && !self.find_bar_open {
            self.resume_live_selection(tx);
        }
        self.restore_input_focus(tx);
        self.observe_history();
    }

    pub fn undo(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        let current = self.history_snapshot();
        self.redo_stack.push(current);
        self.restore_history(previous, tx);
        self.status = "已撤销".into();
        if self.editing_block.is_none() { self.doc_mut().dirty = true; }
        self.sync_title(tx);
        let dirty = self.doc().dirty || self.editing_block.is_some();
        tx.set_document_edited(dirty);
        self.autosave_active_draft();
        true
    }

    pub fn redo(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current = self.history_snapshot();
        self.undo_stack.push(current);
        self.restore_history(next, tx);
        if self.editing_block.is_none() { self.doc_mut().dirty = true; }
        self.status = "已重做".into();
        self.sync_title(tx);
        tx.set_document_edited(self.doc().dirty || self.editing_block.is_some());
        self.autosave_active_draft();
        true
    }

    fn observe_history(&mut self) {
        self.undo_observed = Some(self.history_snapshot());
    }

    /// Keep a format command's checkpoint only when it changed something. A
    /// no-op command must not hide the previous undo step behind a duplicate.
    fn settle_format_history(
        &mut self,
        undo_depth: usize,
        redo_before: Vec<HistorySnapshot>,
        observed_before: Option<HistorySnapshot>,
        changed: bool,
    ) {
        if changed {
            self.observe_history();
            self.autosave_active_draft();
        } else if self.undo_stack.len() == undo_depth + 1
            && self.undo_stack.last() == observed_before.as_ref()
        {
            self.undo_stack.pop();
            self.redo_stack = redo_before;
            self.undo_observed = observed_before;
        }
    }

    pub fn has_active_selection(&self) -> bool {
        self.active_selection_range().is_some_and(|range| !range.is_empty())
    }

    pub fn has_document_content(&self) -> bool {
        if let Some(range) = self.block_range.as_ref() {
            let edit = if self.active_block_is_rich() { &self.block_visual } else { &self.block_edit };
            !edit.text.is_empty() || self.doc().text.text.len() > range.len()
        } else { !self.doc().text.text.is_empty() }
    }

    pub fn has_copy_selection(&self) -> bool {
        self.has_active_selection() || (self.view_mode == ViewMode::Live && self.editing_block.is_none()
            && self.preview_selection.as_ref().is_some_and(|(id, text)| *id == self.doc().id && !text.is_empty()))
    }

    pub(crate) fn clear_preview_selection(&mut self) {
        self.preview_dragging = false;
        self.preview_selection = None;
        self.preview_source = None;
    }

    pub fn observe_preview_selection(&mut self, change: &rune::SelectionChange, tx: &mut Tx) {
        if let Some(selection) = change.selection().filter(|s| !s.text().is_empty() && !s.truncated) {
            let released = self.preview_dragging && !change.dragging();
            self.preview_dragging = change.dragging();
            if released && self.activate_drag_selection(selection, tx) { return; }
            self.preview_selection = Some((self.doc().id, selection.text().to_owned()));
            self.preview_source = self.exact_preview_fragment(selection);
        } else if self.menu.is_none() {
            self.clear_preview_selection();
        }
    }

    /// Use the selected rendered node, not a global search of its spelling.
    /// This disambiguates identical paragraphs with different Markdown marks.
    fn exact_preview_fragment(&self, selection: &rune::TextSelection) -> Option<String> {
        let mut selected = selection.texts().iter().filter(|t| t.is_selected());
        let node = selected.next()?;
        if selected.next().is_some() { return None; }
        let index = self.rendered_block_index(node.path())?;
        let blocks = self.blocks();
        let source = self.doc().text.text.get(blocks.get(index)?.clone())?;
        let rendered = rune_kit::markdown::Rendered::new_with_transform(source, self.markdown_dialect(), &crate::markdown::extensions::transform_with_highlight(source, true, self.markdown_highlight));
        let texts: Vec<_> = rendered.texts().collect();
        let [visible] = texts.as_slice() else { return None; };
        // Reject transformed/padded leaf text whose offsets differ from the
        // parser; retain the conservative fallback in those cases.
        if visible.len() != node.len() || visible.get(node.range())? != node.text() { return None; }
        if node.is_whole() { return Some(source.to_owned()); }
        // A partial selection in a reversible rich paragraph retains only
        // the marks intersecting that selection, never adjacent content.
        if can_edit_as_rich(source) && block_kind(source) == BlockKind::Paragraph {
            let edit = markdown_to_rich_edit(source);
            if edit.text == *visible && markdown_from_rich_edit(&edit) == source {
                let range = node.range();
                let marks = edit.marks().iter().filter_map(|mark| {
                    let start = mark.start.max(range.start);
                    let end = mark.end.min(range.end);
                    (start < end).then(|| rune::MarkRange::new(start - range.start..end - range.start, mark.mark.clone()))
                }).collect();
                return Some(markdown_from_rich_edit(&TextEdit::from_parts(node.text().to_owned(), marks, Vec::new())));
            }
        }
        let spans = rendered.source_ranges(source, 0, node.range());
        let span = spans.first()?.start..spans.last()?.end;
        let raw = source.get(span.clone())?;
        if self.markdown_highlight && crate::markdown::highlight::spans(source).iter().any(|mark| mark.body.start <= span.start && span.end <= mark.body.end) {
            return Some(format!("=={raw}=="));
        }
        Some(raw.to_owned())
    }

    pub fn menu_select_all(&mut self, tx: &mut Tx) {
        if self.view_mode == ViewMode::Live && !self.read_only {
            self.select_live_document(tx);
        } else if self.view_mode == ViewMode::Live {
            tx.select_all_text("typora-markdown");
            self.status = "已全选文档".into();
        } else { self.edit_select_all(); }
    }

    fn active_selection_range(&self) -> Option<Range<usize>> {
        if self.editing_block.is_some() {
            if self.active_block_is_rich() {
                let (start, end) = self.block_visual.range();
                Some(start..end)
            } else {
                Some(self.block_selection_range())
            }
        } else if self.view_mode == ViewMode::Source || self.writing_doc == Some(self.doc().id) {
            Some(self.selection_range())
        } else {
            None
        }
    }

    pub fn edit_copy(&mut self, tx: &mut Tx) -> bool {
        // Live copy follows the same selection mapping as explicit copy-as
        // commands. Source input remains literal regardless of preferences.
        if self.view_mode == ViewMode::Live && (self.active_block_is_rich() || self.editing_block.is_none()) && self.has_copy_selection() {
            let markdown = self.copy_source_text();
            if !markdown.is_empty() {
                let plain = self.visible_copy_text(&markdown);
                let doc = self.doc();
                let root = doc.path.as_deref().and_then(|p| doc_image_root_dir(p, &doc.text.text));
                let base = root.as_deref().or_else(|| doc.path.as_ref().and_then(|p| p.parent()));
                let html = crate::export::markdown_to_html_fragment_with_options(&markdown, base, self.hard_breaks, self.auto_links, self.markdown_highlight);
                tx.copy_rich(rune::ClipboardContent::new(if self.copy_markdown_by_default { markdown } else { plain }).with_html(html));
                self.status = "已复制选区".into();
                return true;
            }
        }
        let Some(range) = self.active_selection_range() else {
            if let Some(selection) = tx.text_selection().filter(|s| !s.text().is_empty() && !s.truncated) {
                tx.copy(selection.text().to_owned());
                self.status = "已复制预览选区".into();
                return true;
            }
            if let Some((id, text)) = &self.preview_selection {
                if *id == self.doc().id && !text.is_empty() {
                    tx.copy(text.clone());
                    self.clear_preview_selection();
                    self.status = "已复制预览选区".into();
                    return true;
                }
            }
            self.status = "复制：当前没有选中文本，请先进入编辑或选择预览文字".into();
            return false;
        };
        let text = if self.active_block_is_rich() {
            self.block_visual.selected().to_string()
        } else if self.editing_block.is_some() {
            self.block_edit.text[range.clone()].to_string()
        } else {
            self.doc().text.text[range.clone()].to_string()
        };
        if text.is_empty() {
            self.status = "复制：当前没有选中文本".into();
            return false;
        }
        tx.copy(text.clone());
        self.status = format!("已复制 {} 个字符", text.chars().count());
        true
    }

    fn copy_source_text(&self) -> String {
        if let Some(range) = self.active_selection_range() {
            if !range.is_empty() {
                return if self.active_block_is_rich() {
                    let marks = self.block_visual.marks().iter().filter_map(|mark| {
                        let start = mark.start.max(range.start);
                        let end = mark.end.min(range.end);
                        (start < end).then(|| rune::MarkRange::new(
                            start - range.start..end - range.start, mark.mark.clone(),
                        ))
                    }).collect();
                    let selected = TextEdit::from_parts(
                        self.block_visual.text[range].to_string(), marks, Vec::new(),
                    );
                    markdown_from_rich_edit(&selected)
                } else if self.editing_block.is_some() {
                    self.block_edit.text[range].to_string()
                } else {
                    self.doc().text.text[range].to_string()
                };
            }
        }
        // A preview selection must not silently copy the entire document.
        // Resolve uniquely selected rendered text back to original bytes. A
        // complete rendered block retains its surrounding Markdown delimiters.
        if let Some((id, selected)) = &self.preview_selection {
            if *id == self.doc().id && !selected.is_empty() {
                if let Some(source) = &self.preview_source { return source.clone(); }
                let source = &self.doc().text.text;
                let rendered = rune_kit::markdown::Rendered::new_with_transform(source, self.markdown_dialect(), &crate::markdown::extensions::transform_with_highlight(source, true, self.markdown_highlight));
                let all = rendered.texts().collect::<Vec<_>>().join("\n");
                if all == *selected || all.replace("\n", "\n\n") == *selected {
                    return source.clone();
                }
                let hits = rendered.find(source, selected, rune_kit::Case::Sensitive);
                if let [ranges] = hits.as_slice() {
                    if let (Some(first), Some(last)) = (ranges.first(), ranges.last()) {
                        if let Some(block) = markdown_blocks(source).into_iter().find(|r| r.start <= first.start && last.end <= r.end) {
                            let block_source = &source[block];
                            let visible = rune_kit::markdown::Rendered::new_with_transform(block_source, self.markdown_dialect(), &crate::markdown::extensions::transform_with_highlight(block_source, false, self.markdown_highlight));
                            if visible.texts().collect::<Vec<_>>().join("\n") == *selected { return block_source.to_owned(); }
                        }
                        if let Some(raw) = source.get(first.start..last.end) { return raw.to_owned(); }
                    }
                }
                // Ambiguous repeated text is safer as a plain Markdown
                // fragment than attributing another occurrence's marks.
                return selected.clone();
            }
        }
        // Copy without a selection uses the full current document, including
        // uncommitted rich or source edits in the active paragraph.
        self.structural_source().map(|(source, _)| source).unwrap_or_default()
    }

    pub fn paste_as_plain_text(&mut self, tx: &mut Tx) {
        tx.read_clipboard(|s: &mut State, content, tx| {
            s.insert_plain_text_at_caret(content.text(), tx);
        });
    }

    pub fn edit_copy_as_plain_text(&mut self, tx: &mut Tx) -> bool {
        if self.active_selection_range().is_none() {
            if let Some(selection) = tx.text_selection().filter(|s| !s.text().is_empty() && !s.truncated) {
                tx.copy(selection.text().to_owned());
                self.status = "已复制为纯文本".into();
                return true;
            }
            if let Some((id, text)) = &self.preview_selection {
                if *id == self.doc().id && !text.is_empty() {
                    tx.copy(text.clone());
                    self.clear_preview_selection();
                    self.status = "已复制为纯文本".into();
                    return true;
                }
            }
        }
        let source = self.copy_source_text();
        if source.is_empty() {
            self.status = "复制为纯文本：当前没有可复制的内容".into();
            return false;
        }
        // Use the renderer's visible-text model rather than stripping Markdown
        // delimiters heuristically (which loses escaped punctuation and code).
        let plain = self.visible_copy_text(&source);
        let count = plain.chars().count();
        tx.copy(plain);
        self.status = format!("已复制为纯文本：{count} 个字符");
        true
    }

    pub fn edit_copy_as_markdown(&mut self, tx: &mut Tx) -> bool {
        let markdown = self.copy_source_text();
        if markdown.is_empty() {
            self.status = "复制为 Markdown：当前没有可复制的内容".into();
            return false;
        }
        let count = markdown.chars().count();
        if self.active_selection_range().is_none() { self.clear_preview_selection(); }
        tx.copy(markdown);
        self.status = format!("已复制为 Markdown：{count} 个字符");
        true
    }

    /// Put a compact HTML fragment and its visible plain-text fallback on the
    /// clipboard instead of copying source tags as text.
    pub fn edit_copy_simplified(&mut self, tx: &mut Tx) -> bool {
        let source = self.copy_source_text();
        if source.is_empty() { return false; }
        let rendered = rune_kit::markdown::Rendered::new_with_transform(&source, self.markdown_dialect(), &crate::markdown::extensions::transform_with_highlight(&source, true, self.markdown_highlight));
        let plain = rendered.texts().collect::<Vec<_>>().join("\n");
        let doc = self.doc();
        let root = doc.path.as_deref().and_then(|p| doc_image_root_dir(p, &doc.text.text));
        let base = root.as_deref().or_else(|| doc.path.as_ref().and_then(|p| p.parent()));
        let html = crate::export::markdown_to_html_fragment_with_options(&source, base, self.hard_breaks, self.auto_links, self.markdown_highlight);
        if self.active_selection_range().is_none() { self.clear_preview_selection(); }
        tx.copy_rich(rune::ClipboardContent::new(plain).with_html(html));
        self.status = "已复制内容及简化格式".into();
        true
    }

    pub fn edit_copy_as_html(&mut self, tx: &mut Tx) -> bool {
        let markdown = self.copy_source_text();
        if markdown.is_empty() {
            self.status = "复制为 HTML 代码：当前没有可复制的内容".into();
            return false;
        }
        if self.active_selection_range().is_none() { self.clear_preview_selection(); }
        let doc = self.doc();
        let root = doc.path.as_deref().and_then(|p| doc_image_root_dir(p, &doc.text.text));
        let base = root.as_deref().or_else(|| doc.path.as_ref().and_then(|p| p.parent()));
        let html = crate::export::markdown_to_html_fragment_with_options(&markdown, base, self.hard_breaks, self.auto_links, self.markdown_highlight);
        let count = html.chars().count();
        tx.copy(html);
        self.status = format!("已复制为 HTML 代码：{count} 个字符");
        true
    }

    pub fn edit_cut(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some(range) = self.active_selection_range() else {
            self.status = "剪切：请先进入块编辑或源码模式并选择文本（或使用 Ctrl+X）".into();
            return false;
        };
        let text = if self.active_block_is_rich() {
            self.block_visual.selected().to_string()
        } else if self.editing_block.is_some() {
            self.block_edit.text[range.clone()].to_string()
        } else {
            self.doc().text.text[range.clone()].to_string()
        };
        if text.is_empty() {
            self.status = "剪切：当前没有选中文本".into();
            return false;
        }
        self.push_undo_checkpoint();
        if self.active_block_is_rich() {
            self.block_visual.insert("");
        } else if self.editing_block.is_some() {
            self.block_edit.text.replace_range(range.clone(), "");
            self.block_edit.anchor = range.start.min(self.block_edit.text.len());
            self.block_edit.focus = self.block_edit.anchor;
        } else {
            {
                let doc = self.doc_mut();
                doc.text.text.replace_range(range.clone(), "");
                doc.text.anchor = range.start.min(doc.text.text.len());
                doc.text.focus = doc.text.anchor;
                doc.dirty = true;
            }
            self.sync_title(tx);
            tx.set_document_edited(true);
        }
        self.observe_history();
        self.autosave_active_draft();
        tx.copy(text.clone());
        self.status = format!("已剪切 {} 个字符", text.chars().count());
        true
    }

    pub fn edit_select_all(&mut self) -> bool {
        if self.active_block_is_rich() {
            self.block_visual.set_selection(0, self.block_visual.text.len());
            self.status = "已全选当前块内容".into();
            true
        } else if self.editing_block.is_some() {
            self.block_edit.anchor = 0;
            self.block_edit.focus = self.block_edit.text.len();
            self.status = "已全选当前块内容".into();
            true
        } else if self.view_mode == ViewMode::Source || self.writing_doc == Some(self.doc().id) {
            let len = self.doc().text.text.len();
            let doc = self.doc_mut();
            doc.text.anchor = 0;
            doc.text.focus = len;
            self.status = "已全选源码内容".into();
            true
        } else {
            self.status = "全选：请先进入块编辑或源码模式（或使用 Ctrl+A）".into();
            false
        }
    }

    // ───────────────────────── file context menu actions ─────────────────────────

    pub fn open_context_menu(&mut self, doc_id: Option<u32>, dir: PathBuf, x: f32, y: f32) {
        self.dismiss_transient_menus();
        self.about_open = false;
        self.rename_dialog = None;
        self.delete_confirm = None;
        self.properties_doc = None;
        self.context_menu = Some(ContextMenuState { doc_id, dir, x, y });
    }

    fn context_doc(&self) -> Option<&Doc> {
        let id = self.context_menu.as_ref()?.doc_id?;
        self.docs.iter().find(|doc| doc.id == id)
    }

    fn context_doc_path(&self) -> Option<PathBuf> {
        let doc = self.context_doc()?;
        Some(doc.path.clone()?.canonicalize().unwrap_or_else(|_| doc.path.clone().unwrap_or_default()))
    }

    fn relative_doc_title(&self, path: &Path) -> String {
        if let Some(root) = &self.workspace_dir {
            if let Ok(rel) = path.strip_prefix(root) {
                return rel.to_string_lossy().replace('\\', "/");
            }
        }
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("未命名.md")
            .to_string()
    }

    pub fn context_copy_path(&mut self, tx: &mut Tx) {
        let Some(path) = self.context_doc_path() else {
            self.status = "该文档尚未保存到磁盘".into();
            return;
        };
        let text = path.display().to_string();
        tx.copy(text.clone());
        self.status = format!("已复制文件路径：{text}");
    }

    pub fn context_open_location(&mut self, tx: &mut Tx) {
        let Some(path) = self.context_doc_path() else {
            self.status = "该文档尚未保存到磁盘".into();
            return;
        };
        let parent = path.parent().map(Path::to_path_buf).unwrap_or(path);
        match tx.open_path(&parent) {
            Ok(()) => self.status = format!("已打开文件位置：{}", parent.display()),
            Err(err) => self.status = format!("无法打开文件位置：{err}"),
        }
    }

    pub fn context_open_in_new_window(&mut self) {
        let Some(path) = self.context_doc_path() else {
            self.status = "该文档尚未保存到磁盘".into();
            return;
        };
        match std::env::current_exe() {
            Ok(exe) => match std::process::Command::new(exe)
                .env("TYPORA_RUNE_OPEN_PATH", &path)
                .env("TYPORA_RUNE_NEW_WINDOW", "1")
                .spawn()
            {
                Ok(_) => self.status = format!("已在新窗口打开：{}", path.display()),
                Err(err) => self.status = format!("无法打开新窗口：{err}"),
            },
            Err(err) => self.status = format!("无法定位程序：{err}"),
        }
    }

    pub fn context_new_file(&mut self, tx: &mut Tx) {
        let Some(dir) = self.context_menu.as_ref().map(|menu| menu.dir.clone()) else {
            return;
        };
        let path = unique_child_path(&dir, "未命名", ".md");
        let body = "";
        match std::fs::write(&path, body) {
            Ok(()) => {
                // The block range belongs to the old document. Flush it
                // before switching to the empty buffer of the new file.
                self.commit_block();
                self.close_find();
                self.clear_preview_selection();
                let title = self.relative_doc_title(&path);
                let id = self.next_id;
                self.next_id += 1;
                let mut doc = Doc::new(id, &title, Some(path.clone()), body);
                doc.dirty = false;
                if self.docs.len() == 1 && self.doc().path.is_none() && !self.doc().dirty && self.doc().text.text.is_empty() && self.editing_block.is_none() { self.docs.clear(); }
                self.docs.push(doc);
                self.active = self.docs.len() - 1;
                self.view_mode = ViewMode::Live;
                self.refresh_active_images();
                self.reset_history();
                self.observe_history();
                self.context_menu = None;
                self.record_recent_file(&path);
                self.reveal_path(&path);
                tx.scroll_into_view(format!("file-{id}"));
                self.focus_empty_page(tx);
                self.status = format!("已新建文件：{title}");
                self.sync_title(tx);
                self.save_prefs();
            }
            Err(err) => self.status = format!("新建文件失败：{err}"),
        }
    }

    pub fn context_new_folder(&mut self, tx: &mut Tx) {
        let Some(dir) = self.context_menu.as_ref().map(|menu| menu.dir.clone()) else {
            return;
        };
        let path = unique_child_path(&dir, "新建文件夹", "");
        match std::fs::create_dir(&path) {
            Ok(()) => {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("新建文件夹");
                if let Some(root) = &self.workspace_dir
                    && let Ok(relative) = path.strip_prefix(root)
                {
                    self.workspace_folders.push(relative.to_owned());
                    tx.scroll_into_view(format!("group-{}", relative.to_string_lossy().replace('\\', "/")));
                    self.reveal_path(&path);
                }
                self.context_menu = None;
                self.status = format!("已新建文件夹：{name}");
                self.sync_title(tx);
            }
            Err(err) => self.status = format!("新建文件夹失败：{err}"),
        }
    }

    pub fn context_duplicate(&mut self, tx: &mut Tx) {
        let Some(doc) = self.context_doc() else { return };
        let Some(source) = doc.path.clone() else {
            self.status = "该文档尚未保存到磁盘，无法创建副本".into();
            return;
        };
        let parent = source.parent().unwrap_or_else(|| Path::new("."));
        let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("未命名");
        let ext = source.extension().and_then(|e| e.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
        let dest = unique_child_path(parent, &format!("{stem} - 副本"), &ext);
        match std::fs::copy(&source, &dest) {
            Ok(_) => {
                let title = self.relative_doc_title(&dest);
                let id = self.next_id;
                self.next_id += 1;
                let body = std::fs::read_to_string(&dest).unwrap_or_default();
                self.docs.push(Doc::new(id, &title, Some(dest.clone()), &body));
                self.context_menu = None;
                self.status = format!("已创建副本：{title}");
                self.sync_title(tx);
                self.save_prefs();
            }
            Err(err) => self.status = format!("创建副本失败：{err}"),
        }
    }

    pub fn begin_rename(&mut self, tx: &mut Tx) {
        let Some(doc) = self.context_doc() else { return };
        let name = doc
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or(&doc.title)
            .to_string();
        let stem_end = Path::new(&name).file_stem().map_or(name.len(), |stem| stem.len());
        let mut name = TextEdit::new(&name);
        name.set_selection(0, stem_end);
        self.rename_dialog = Some(RenameState {
            doc_id: doc.id,
            name,
            error: None,
        });
        self.context_menu = None;
        self.delete_confirm = None;
        tx.focus_when_shown("rename-input", false);
    }

    pub fn cancel_rename(&mut self) {
        self.rename_dialog = None;
    }

    pub fn confirm_rename(&mut self, tx: &mut Tx) {
        let Some(dialog) = self.rename_dialog.as_mut() else { return };
        let new_name = dialog.name.text.trim().to_string();
        let invalid = new_name.is_empty()
            || new_name == "."
            || new_name == ".."
            || new_name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'));
        if invalid {
            dialog.error = Some("文件名不能为空，也不能包含 / \\ : * ? \" < > |".into());
            return;
        }
        let doc_id = dialog.doc_id;
        let Some(doc) = self.docs.iter().find(|d| d.id == doc_id) else {
            self.rename_dialog = None;
            return;
        };
        let old_title = doc.title.clone();
        let Some(old_path) = doc.path.clone() else {
            self.rename_dialog = None;
            return;
        };
        let parent = old_path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        let new_path = parent.join(&new_name);
        if new_path == old_path {
            self.rename_dialog = None;
            self.restore_input_focus(tx);
            return;
        }
        if new_path.exists() {
            if let Some(dialog) = self.rename_dialog.as_mut() {
                dialog.error = Some(format!("已存在同名文件：{new_name}"));
            }
            return;
        }
        let old_key = normalized_path_key(&old_path);
        match std::fs::rename(&old_path, &new_path) {
            Ok(()) => {
                let title = self.relative_doc_title(&new_path);
                if let Some(doc) = self.docs.iter_mut().find(|d| d.id == doc_id) {
                    doc.path = Some(new_path.clone());
                    doc.title = title.clone();
                }
                self.recent_files.retain(|path| normalized_path_key(path) != old_key);
                self.closed_files.retain(|path| normalized_path_key(path) != old_key);
                self.record_recent_file(&new_path);
                if self.doc().id == doc_id { self.autosave_active_draft(); }
                self.rename_dialog = None;
                self.restore_input_focus(tx);
                self.status = format!("已重命名：{old_title} → {title}");
                self.sync_title(tx);
                self.save_prefs();
            }
            Err(err) => {
                if let Some(dialog) = self.rename_dialog.as_mut() {
                    dialog.error = Some(format!("重命名失败：{err}"));
                }
            }
        }
    }

    pub fn begin_delete(&mut self) {
        let Some(doc) = self.context_doc() else { return };
        self.delete_confirm = Some(doc.id);
        self.context_menu = None;
    }

    pub fn cancel_delete(&mut self) {
        self.delete_confirm = None;
    }

    pub fn confirm_delete(&mut self, tx: &mut Tx) {
        let Some(doc_id) = self.delete_confirm.take() else { return };
        let Some(idx) = self.docs.iter().position(|d| d.id == doc_id) else { return };
        if let Some(path) = self.docs[idx].path.clone() {
            let key = normalized_path_key(&path);
            if let Err(err) = std::fs::remove_file(&path)
                && err.kind() != std::io::ErrorKind::NotFound
            {
                self.status = format!("删除失败：{err}");
                self.restore_input_focus(tx);
                return;
            }
            self.recent_files.retain(|p| normalized_path_key(p) != key);
            self.closed_files.retain(|p| normalized_path_key(p) != key);
        }
        self.remove_document(doc_id, tx, "已删除");
        tx.set_document_edited(self.doc().dirty || self.editing_block.is_some());
    }

    pub fn open_properties(&mut self) {
        if let Some(doc) = self.context_doc() {
            self.properties_doc = Some(doc.id);
            self.context_menu = None;
        }
    }

    // ───────────────────────── workspace-wide search ─────────────────────────

    pub fn open_workspace_search(&mut self, tx: &mut Tx, seed: Option<&str>) {
        self.dismiss_transient_menus();
        self.properties_doc = None;
        self.result_index = 0;
        self.workspace_search_open = true;
        if let Some(text) = seed {
            self.workspace_search_query = TextEdit::new(text);
        }
        self.status = "工作区搜索：输入关键词查找当前工作区内的所有 Markdown 文件".into();
        tx.focus_when_shown("workspace-search-input", false);
    }

    pub fn close_workspace_search(&mut self) {
        self.workspace_search_open = false;
    }

    /// Line-oriented search across every document in the current working set.
    pub(crate) fn workspace_search_pattern(&self) -> Result<regex::Regex, String> {
        Self::search_pattern(self.workspace_search_query.text.trim(), self.workspace_search_regex, self.workspace_search_whole_word, self.workspace_search_case_sensitive)
    }
    pub fn workspace_search_hits(&self) -> Vec<WorkspaceHit> {
        if self.workspace_search_query.text.trim().is_empty() {
            return Vec::new();
        }
        let Ok(pattern) = self.workspace_search_pattern() else { return Vec::new(); };
        let mut hits = Vec::new();
        let active = self.current_markdown();
        'docs: for (doc_index, doc) in self.docs.iter().enumerate() {
            let source = if doc_index == self.active { active.as_ref() } else { &doc.text.text };
            for (line_idx, line) in source.lines().enumerate() {
                if pattern.find_iter(line).any(|m| !m.is_empty()) {
                    let mut preview = line.trim().to_string();
                    if preview.chars().count() > 140 {
                        preview = preview.chars().take(139).collect::<String>() + "…";
                    }
                    hits.push(WorkspaceHit {
                        doc_index,
                        doc_title: doc.title.clone(),
                        line: line_idx + 1,
                        preview,
                    });
                    if hits.len() >= 200 {
                        break 'docs;
                    }
                }
            }
        }
        hits
    }

    /// Open a hit's document and highlight its matches with the in-document
    /// find bar, scrolling to the first highlight.
    pub fn open_workspace_search_hit(&mut self, doc_index: usize, line: usize, tx: &mut Tx) {
        if doc_index >= self.docs.len() {
            return;
        }
        let query = self.workspace_search_query.text.clone();
        self.workspace_search_open = false;
        if doc_index == self.active {
            let resume = self.editing_block.is_some() || self.resume_after_find;
            self.commit_block();
            self.close_find();
            self.resume_after_find = resume;
        } else {
            self.select_doc(doc_index, tx);
        }
        self.find_bar_open = true;
        self.find_open = self.sidebar_open && self.view_mode == ViewMode::Live;
        if self.find_open {
            self.sidebar_tab = SidebarTab::Find;
        }
        self.replace_open = false;
        self.find_query = TextEdit::new(query.trim());
        self.find_regex = self.workspace_search_regex;
        self.find_whole_word = self.workspace_search_whole_word;
        self.find_case_sensitive = self.workspace_search_case_sensitive;
        self.find_query_changed();
        let line_at = self.doc().text.line_range(line.saturating_sub(1));
        let matches = self.find_matches();
        let exact = matches.iter().position(|group| group.first().is_some_and(|r| r.start >= line_at.start && r.start <= line_at.end));
        self.find_index = exact.unwrap_or(0);
        self.find_started = exact.is_some();
        self.status = format!("已在工作区中定位：{} 第 {line} 行", self.doc().title);
        tx.focus_when_shown(if self.find_open { "sidebar-find-input" } else { "find-input" }, false);
        if self.find_started && self.view_mode == ViewMode::Source {
            let range = &matches[self.find_index][0];
            self.doc_mut().text.set_selection(range.start, range.end);
        } else if self.find_started { tx.scroll_center(format!("find-match-{}", self.find_index)); }
        else {
            self.doc_mut().text.set_selection(line_at.start, line_at.start);
            if let Some(index) = self.blocks().iter().position(|r| r.start <= line_at.start && line_at.start <= r.end) { tx.scroll_center(format!("edit-block-{index}")); }
        }
    }

    // ───────────────────────── preferences & images ─────────────────────────

    pub fn open_settings(&mut self, tab: SettingsTab) {
        self.menu = None;
        self.context_menu = None;
        self.about_open = false;
        self.settings_tab = tab;
        self.settings_open = true;
    }

    /// Insert/reorder a successfully opened or saved file in the recent list.
    pub fn record_recent_file(&mut self, path: &Path) {
        let normalized = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        self.recent_files
            .retain(|existing| existing.canonicalize().unwrap_or_else(|_| existing.clone()) != normalized);
        self.recent_files.insert(0, normalized);
        self.recent_files.truncate(10);
    }

    pub fn can_reopen_closed_file(&self) -> bool {
        self.closed_files.iter().any(|path| path.is_file())
    }

    pub fn reopen_closed_file(&mut self, tx: &mut Tx) {
        while !self.closed_files.is_empty() {
            let path = self.closed_files.remove(0);
            if !path.is_file() { continue; }
            // Opening one closed file does not replace the workspace or
            // discard edits in any other open document.
            self.open_path_unchecked(path, tx);
            self.save_prefs();
            return;
        }
        self.status = "没有可重新打开的文件".into();
        self.save_prefs();
    }

    pub fn clear_recent_files(&mut self) {
        self.recent_files.clear();
        self.closed_files.clear();
        self.save_prefs();
        self.status = "已清除最近文件".into();
    }

    pub fn record_recent_dir(&mut self, path: &Path) {
        let normalized = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        self.recent_dirs
            .retain(|existing| existing.canonicalize().unwrap_or_else(|_| existing.clone()) != normalized);
        self.recent_dirs.insert(0, normalized);
        self.recent_dirs.truncate(10);
    }

    pub fn clear_recent_dirs(&mut self) {
        self.recent_dirs.clear();
        self.save_prefs();
        self.status = "已清除最近目录".into();
    }

    pub fn open_quick(&mut self, tx: &mut Tx) {
        self.dismiss_transient_menus();
        self.settings_open = false;
        self.result_index = 0;
        self.quick_query = TextEdit::new("");
        self.quick_open = true;
        self.status = "快速打开：输入文件名筛选当前文档".into();
        tx.focus_when_shown("quick-open-input", false);
    }

    pub fn close_quick(&mut self) {
        self.quick_open = false;
    }

    /// Case-insensitive filename/title filter over the current working set.
    pub fn quick_open_results(&self) -> Vec<QuickOpenHit> {
        let query = self.quick_query.text.trim().to_lowercase();
        let mut scored: Vec<(u8, QuickOpenHit)> = self
            .docs
            .iter()
            .enumerate()
            .filter_map(|(idx, doc)| {
                let detail = doc
                    .path
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "未保存文档".into());
                let score = quick_match_score(&doc.title.to_lowercase(), &detail.to_lowercase(), &query)?;
                Some((score, QuickOpenHit {
                    index: Some(idx),
                    title: doc.title.clone(),
                    detail,
                    path: doc.path.clone(),
                }))
            })
            .collect();
        for path in &self.recent_files {
            let normalized = path.canonicalize().unwrap_or_else(|_| path.clone());
            let loaded = self.docs.iter().any(|doc| {
                doc.path
                    .as_ref()
                    .is_some_and(|p| p.canonicalize().unwrap_or_else(|_| p.clone()) == normalized)
            });
            if loaded || !normalized.is_file() {
                continue;
            }
            let title = normalized.file_name().and_then(|n| n.to_str()).unwrap_or("未命名.md").to_string();
            let detail = normalized.display().to_string();
            if let Some(score) = quick_match_score(&title.to_lowercase(), &detail.to_lowercase(), &query) {
                scored.push((score, QuickOpenHit {
                    index: None,
                    title,
                    detail,
                    path: Some(normalized),
                }));
            }
        }
        scored.sort_by_key(|(score, _)| *score);
        scored.into_iter().map(|(_, hit)| hit).collect()
    }

    pub fn open_quick_result(&mut self, hit: &QuickOpenHit, tx: &mut Tx) {
        self.quick_open = false;
        if let Some(doc_index) = hit.index {
            if doc_index < self.docs.len() {
                self.select_doc(doc_index, tx);
                self.status = format!("已打开：{}", self.doc().title);
            }
        } else if let Some(path) = &hit.path {
            self.open_path(path.clone(), tx);
        }
    }

    pub fn open_new_window(&mut self) {
        match std::env::current_exe().and_then(|exe| {
            std::process::Command::new(exe)
                .env_remove("TYPORA_RUNE_OPEN_PATH")
                .env("TYPORA_RUNE_NEW_WINDOW", "1")
                .spawn()
                .map(|_| ())
        }) {
            Ok(()) => self.status = "已在新窗口中打开 Typora Rune".into(),
            Err(err) => self.status = format!("无法打开新窗口：{err}"),
        }
    }

    fn prepare_active_context(&mut self) -> bool {
        let doc = self.doc();
        let Some(path) = doc.path.clone() else {
            return false;
        };
        let dir = path
            .parent()
            .map(Path::to_path_buf)
            .or_else(|| self.workspace_dir.clone())
            .unwrap_or_else(|| PathBuf::from("."));
        let id = doc.id;
        self.open_context_menu(Some(id), dir, 0.0, 0.0);
        true
    }

    pub fn active_properties(&mut self) {
        if self.prepare_active_context() { self.open_properties(); }
    }

    pub fn active_open_location(&mut self, tx: &mut Tx) {
        if self.prepare_active_context() {
            self.context_open_location(tx);
            self.context_menu = None;
        }
    }

    #[cfg(target_os = "macos")]
    pub fn active_duplicate(&mut self, tx: &mut Tx) {
        if self.prepare_active_context() {
            self.context_duplicate(tx);
            self.context_menu = None;
        } else {
            self.status = "请先保存文档，再创建副本".into();
        }
    }

    #[cfg(target_os = "macos")]
    pub fn active_rename(&mut self, tx: &mut Tx) {
        if self.prepare_active_context() {
            self.begin_rename(tx);
        } else {
            self.status = "请先保存文档，再重命名".into();
        }
    }

    pub fn active_delete(&mut self) {
        if self.prepare_active_context() {
            self.begin_delete();
        } else {
            self.status = "该文档尚未保存到磁盘".into();
        }
    }

    pub fn move_active_dialog(&mut self, tx: &mut Tx) {
        self.commit_block();
        let doc = self.doc();
        if doc.path.is_none() {
            self.status = "请先保存文档，再移动到其他位置".into();
            return;
        }
        let options = FileDialogOptions {
            title: "移动文件到".into(),
            file_name: Some(doc.title.clone()),
            ..FileDialogOptions::default()
        }
        .filter("Markdown 文档", &["md", "markdown", "mdown", "txt"]);
        tx.save_file(options, |s: &mut State, result, tx: &mut Tx| match result {
            Ok(Some(path)) => {
                if let Err(err) = s.move_active_to(path, tx) {
                    s.status = format!("移动失败：{err}");
                }
            }
            Ok(None) => {}
            Err(err) => s.status = format!("无法打开移动对话框：{err}"),
        });
    }

    /// Move the active on-disk document to a new path, carrying any unsaved
    /// in-memory edits with it and updating path/title/recent state.
    pub fn move_active_to(&mut self, new_path: PathBuf, tx: &mut Tx) -> Result<(), String> {
        self.commit_block();
        let id = self.doc().id;
        let Some(old_path) = self.doc().path.clone() else {
            return Err("文档尚未保存到磁盘".into());
        };
        let old_norm = old_path.canonicalize().unwrap_or_else(|_| old_path.clone());
        let new_abs = if new_path.is_absolute() {
            new_path
        } else {
            std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")).join(new_path)
        };
        let new_norm = if new_abs.exists() {
            new_abs.canonicalize().unwrap_or_else(|_| new_abs.clone())
        } else {
            normalize_path(&new_abs)
        };
        if new_norm == old_norm {
            return Ok(());
        }
        if new_norm.exists() {
            return Err("目标位置已存在同名文件".into());
        }
        if let Some(parent) = new_norm.parent() {
            if !parent.is_dir() {
                return Err("目标文件夹不存在".into());
            }
        }
        std::fs::rename(&old_norm, &new_norm).map_err(|err| err.to_string())?;
        let body = self.doc().text.text.clone();
        std::fs::write(&new_norm, body).map_err(|err| err.to_string())?;
        let title = self.relative_doc_title(&new_norm);
        if let Some(doc) = self.docs.iter_mut().find(|d| d.id == id) {
            doc.path = Some(new_norm.clone());
            doc.title = title.clone();
            doc.dirty = false;
        }
        if let Some(dir) = app_data_dir() {
            clear_draft_in(&dir, id);
        }
        self.record_recent_file(&new_norm);
        self.reset_history();
        self.status = format!("已移动文件到：{}", new_norm.display());
        self.sync_title(tx);
        tx.set_document_edited(false);
        self.save_prefs();
        Ok(())
    }

    pub fn close_settings(&mut self) {
        self.settings_open = false;
        self.save_prefs();
    }

    pub fn zoom_typography(&mut self, delta: f32) {
        self.editor_font_size = (self.editor_font_size + delta).clamp(12.0, 24.0);
        self.status = format!("编辑器字号：{:.0} px", self.editor_font_size);
        self.save_prefs();
    }

    pub fn reset_typography(&mut self) {
        self.editor_font_size = 16.0;
        self.editor_line_spacing = 1.0;
        self.status = "已恢复实际大小（16 px，1.0× 行距）".into();
        self.save_prefs();
    }

    pub fn image_folder_template(&self) -> String {
        match self.image_mode {
            ImageInsertMode::CurrentFolder => "./".into(),
            ImageInsertMode::Assets => "./assets".into(),
            ImageInsertMode::FilenameAssets => "./${filename}.assets".into(),
            ImageInsertMode::Custom => self.image_custom_folder.text.trim().to_string(),
        }
    }

    /// Resolve the configured image folder for the active document without
    /// creating anything. Returns Err for an invalid template.
    pub fn resolved_image_folder(&self) -> Result<PathBuf, String> {
        let doc_path = self
            .doc()
            .path
            .clone()
            .ok_or_else(|| "请先保存文档，再插入图片".to_string())?;
        let base = doc_path.parent().map(Path::to_path_buf).unwrap_or_else(|| PathBuf::from("."));
        // Per-document image folder in Markdown front matter.
        // `typora-copy-images-to` takes precedence over global preferences.
        let template = front_matter_value(&self.doc().text.text, "typora-copy-images-to")
            .unwrap_or_else(|| self.image_folder_template());
        let expanded = expand_path_placeholders(&template, &doc_path);
        let raw = Path::new(&expanded);
        let is_relative_hint = template.starts_with("./")
            || template.starts_with("../")
            || template.starts_with(".\\")
            || template.starts_with("..\\")
            || template == ".";
        let folder = if raw.is_absolute() {
            normalize_path(raw)
        } else if is_relative_hint {
            normalize_path(&base.join(raw))
        } else {
            return Err("图片文件夹需以 ./ 或 ../ 开头，或使用绝对路径（支持 ${filename} 等占位符）".into());
        };
        Ok(folder)
    }

    pub fn insert_image_dialog(&mut self, tx: &mut Tx) {
        if self.read_only { return; }
        self.commit_block();
        self.close_find();
        let options = FileDialogOptions {
            title: "插入图片".into(),
            ..FileDialogOptions::default()
        }
        .filter("图片", &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"]);
        tx.open_file(options, |s: &mut State, result, tx: &mut Tx| match result {
            Ok(Some(path)) => {
                if let Err(err) = s.insert_image_path(&path, tx) {
                    s.status = format!("插入图片失败：{err}");
                }
            }
            Ok(None) => {}
            Err(err) => s.status = format!("无法打开图片选择对话框：{err}"),
        });
    }

    /// Copy an image into the configured destination (creating folders and
    /// expanding placeholders) and insert Markdown at the active document caret.
    pub fn insert_image_path(&mut self, source: &Path, tx: &mut Tx) -> Result<String, String> {
        if self.read_only { return Err("只读模式".into()); }
        let allow_create = self.image_auto_create_folder;
        self.insert_image_path_inner(source, tx, allow_create)
    }

    fn insert_image_path_inner(&mut self, source: &Path, tx: &mut Tx, allow_create: bool) -> Result<String, String> {
        self.image_create_prompt = None;
        self.commit_block();
        self.push_undo_checkpoint();
        let folder = self.resolved_image_folder()?;
        if !folder.exists() {
            if allow_create {
                std::fs::create_dir_all(&folder).map_err(|err| format!("无法创建文件夹 {}：{err}", folder.display()))?;
            } else {
                self.image_create_prompt = Some(source.to_path_buf());
                return Err(format!("目标文件夹不存在：{}（可在偏好设置中开启自动创建文件夹，或确认创建目录并继续）", folder.display()));
            }
        }
        if !folder.is_dir() {
            return Err(format!("目标路径不是文件夹：{}", folder.display()));
        }
        let doc_path = self.doc().path.clone().ok_or_else(|| "请先保存文档".to_string())?;
        let base = normalize_path(doc_path.parent().unwrap_or_else(|| Path::new(".")));
        let source_norm = normalize_path(&source.canonicalize().unwrap_or_else(|_| source.to_path_buf()));
        let file_name = source
            .file_name()
            .and_then(|n| n.to_str())
            .ok_or_else(|| "无法读取图片文件名".to_string())?;
        let stem = source.file_stem().and_then(|s| s.to_str()).unwrap_or("image");
        let ext = source.extension().and_then(|e| e.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
        let mut target = normalize_path(&folder.join(file_name));
        if !target.exists() {
            if source_norm != target {
                std::fs::copy(&source_norm, &target).map_err(|err| format!("复制图片失败：{err}"))?;
            }
        } else if source_norm != target {
            target = normalize_path(&unique_child_path(&folder, stem, &ext));
            std::fs::copy(&source_norm, &target).map_err(|err| format!("复制图片失败：{err}"))?;
        }
        // With YAML `typora-root-url`, Markdown image paths are written relative
        // to that root directory; otherwise relative to the document folder.
        let markdown_base = doc_image_root_dir(&doc_path, &self.doc().text.text).unwrap_or_else(|| base.clone());
        let rel = relative_path(&markdown_base, &target);
        let alt = target.file_stem().and_then(|s| s.to_str()).unwrap_or("image").replace([']', '['], "");
        let needs_escape = self.image_auto_escape
            && rel.chars().any(|c| c.is_whitespace() || matches!(c, '(' | ')' | '<' | '>'));
        let dest = if needs_escape { format!("<{rel}>") } else { rel.clone() };
        let snippet = format!("![{alt}]({dest})");
        let Range { start, end } = self.selection_range();
        {
            let doc = self.doc_mut();
            if end > doc.text.text.len() {
                return Err("文档选区无效".into());
            }
            doc.text.text.replace_range(start..end, &snippet);
            let caret = start + snippet.len();
            doc.text.anchor = caret.min(doc.text.text.len());
            doc.text.focus = caret.min(doc.text.text.len());
            doc.dirty = true;
        }
        let img = self.image_cache.file(&target, 1200.0, 1.25);
        let _ = img.wait();
        self.images.insert(rel.clone(), img);
        self.status = format!("已插入图片：{rel}（保存于 {}）", folder.display());
        self.sync_title(tx);
        tx.set_document_edited(true);
        self.autosave_active_draft();
        self.observe_history();
        Ok(rel)
    }

    /// Insert PNG bytes from an image clipboard through the same copy-policy,
    /// placeholders and resource-folder handling as local file insertion.
    pub fn insert_clipboard_png(&mut self, png: &[u8], tx: &mut Tx) -> Result<String, String> {
        if self.read_only { return Err("只读模式".into()); }
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("typora-rune-paste-{}", std::process::id()));
        std::fs::create_dir_all(&dir).map_err(|err| err.to_string())?;
        let temp = dir.join(format!("image-{stamp}.png"));
        std::fs::write(&temp, png).map_err(|err| err.to_string())?;
        let result = self.insert_image_path(&temp, tx);
        let _ = std::fs::remove_file(&temp);
        let _ = std::fs::remove_dir(&dir);
        result
    }

    pub fn cancel_image_create(&mut self) {
        self.image_create_prompt = None;
        self.status = "已取消插入图片（未创建文件夹）".into();
    }

    pub fn confirm_image_create(&mut self, tx: &mut Tx) {
        if let Some(source) = self.image_create_prompt.take() {
            match self.insert_image_path_inner(&source, tx, true) {
                Ok(_) => {}
                Err(err) => self.status = format!("插入图片失败：{err}"),
            }
        }
    }

    /// Handle a clipboard that contains an image or copied image files when no
    /// text field consumed the paste. Returns true when an image was inserted.
    pub fn paste_clipboard_content(&mut self, content: &rune::ClipboardContent, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        if let Some(image) = content.image() {
            match self.insert_clipboard_png(image.png(), tx) {
                Ok(_) => return true,
                Err(err) => {
                    self.status = format!("粘贴图片失败：{err}");
                    return true;
                }
            }
        }
        let image_exts = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];
        if let Some(path) = content.files().iter().find(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|ext| image_exts.iter().any(|allowed| ext.eq_ignore_ascii_case(allowed)))
        }) {
            match self.insert_image_path(path, tx) {
                Ok(_) => return true,
                Err(err) => {
                    self.status = format!("粘贴图片失败：{err}");
                    return true;
                }
            }
        }
        let text = content.text();
        if !text.is_empty() {
            return self.insert_plain_text_at_caret(text, tx);
        }
        false
    }

    /// Insert plain clipboard text at the active block editor or document caret,
    /// replacing any selection and recording an undo checkpoint.
    pub fn insert_plain_text_at_caret(&mut self, text: &str, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        if text.is_empty() {
            return false;
        }
        if self.editing_block.is_some() {
            self.push_undo_checkpoint();
            if self.active_block_is_rich() {
                self.block_visual.insert(text);
            } else {
                let Range { start, end } = self.block_selection_range();
                self.block_edit.text.replace_range(start..end, text);
                let caret = start + text.len();
                self.block_edit.anchor = caret.min(self.block_edit.text.len());
                self.block_edit.focus = self.block_edit.anchor;
            }
            self.observe_history();
            self.autosave_active_draft();
            self.status = format!("已粘贴 {} 个字符", text.chars().count());
            return true;
        }
        self.commit_block();
        self.push_undo_checkpoint();
        let Range { start, end } = self.selection_range();
        if end > self.doc().text.text.len() {
            return false;
        }
        {
            let doc = self.doc_mut();
            doc.text.text.replace_range(start..end, text);
            let caret = start + text.len();
            doc.text.anchor = caret.min(doc.text.text.len());
            doc.text.focus = doc.text.anchor;
            doc.dirty = true;
        }
        self.observe_history();
        self.sync_title(tx);
        tx.set_document_edited(true);
        self.autosave_active_draft();
        self.status = format!("已粘贴 {} 个字符", text.chars().count());
        true
    }

    /// Handle files dropped from Explorer/Finder onto the window: images are
    /// inserted via the configured image policy, Markdown files are opened.
    pub fn handle_dropped_files(&mut self, files: &[PathBuf], tx: &mut Tx) -> bool {
        let image_exts = ["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"];
        let mut images = 0usize;
        let mut paths = Vec::new();
        for path in files {
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase())
                .unwrap_or_default();
            if image_exts.contains(&ext.as_str()) {
                match self.insert_image_path(path, tx) {
                    Ok(_) => images += 1,
                    Err(err) => self.status = format!("拖入图片失败：{err}"),
                }
            } else if crate::services::files::is_markdown_path(path) {
                paths.push(path.clone());
            }
        }
        let opened = paths.len();
        if opened > 0 {
            self.request_workspace_action(PendingAction::OpenPaths(paths), tx);
            if self.close_confirm.is_some() {
                return true;
            }
        }
        if images > 0 || opened > 0 {
            let mut parts = Vec::new();
            if images > 0 {
                parts.push(format!("已插入 {images} 张拖入图片"));
            }
            if opened > 0 {
                parts.push(format!("已打开 {opened} 个拖入文档"));
            }
            self.status = parts.join("，");
            true
        } else {
            self.status = "拖放内容不含受支持的图片或 Markdown 文件".into();
            false
        }
    }

    fn is_task_marker_at(text: &str, offset: usize) -> bool {
        text.get(offset..offset.saturating_add(3))
            .is_some_and(|marker| matches!(marker, "[ ]" | "[x]" | "[X]" | "[~]"))
    }

    fn resolve_task_marker_offset(&self, block_key: &str, offset: usize) -> Option<usize> {
        let text = &self.doc().text.text;
        let block = block_key
            .strip_prefix("edit-block-")
            .or_else(|| block_key.strip_prefix('b'))
            .and_then(|index| index.parse::<usize>().ok())
            .and_then(|index| self.blocks().get(index).map(|range| (range.start, range.end)));

        if let Some((block_start, block_end)) = block {
            if (offset < block_start || offset >= block_end)
                && let Some(candidate) = block_start.checked_add(offset)
                && Self::is_task_marker_at(text, candidate)
            {
                return Some(candidate);
            }
        }

        Self::is_task_marker_at(text, offset).then_some(offset)
    }

    /// Toggle a GFM task marker at `marker_offset` (the byte of `[` in the source).
    pub fn toggle_task(&mut self, marker_offset: usize, checked: bool) {
        self.toggle_task_from_source("", marker_offset, checked);
    }

    pub fn toggle_task_from_source(&mut self, block_key: &str, marker_offset: usize, checked: bool) {
        if self.read_only { return; }
        let Some(marker_offset) = self.resolve_task_marker_offset(block_key, marker_offset) else {
            self.status = "任务列表位置已变化，请重新点击".into();
            return;
        };
        self.push_undo_checkpoint();
        let doc = self.doc_mut();
        let at = marker_offset + 1;
        let marker = if checked { "x" } else { " " };
        doc.text.text.replace_range(at..at + 1, marker);
        doc.dirty = true;
        self.autosave_active_draft();
        self.observe_history();
    }

    // ───────────────────────── find and replace ─────────────────────────

    pub fn open_find(&mut self, tx: &mut Tx, with_replace: bool) {
        let with_replace = with_replace && !self.read_only;
        self.last_find_was_replace = false;
        self.resume_after_find |= self.editing_block.is_some()
            || self.writing_doc == Some(self.doc().id);
        self.commit_block();
        self.search = TextEdit::new("");
        self.find_query.set_selection(0, self.find_query.text.len());
        self.find_bar_open = true;
        // Keep the full replace controls accessible, even with the sidebar hidden.
        self.find_open = self.sidebar_open && !with_replace && self.view_mode == ViewMode::Live;
        if self.find_open {
            self.sidebar_tab = SidebarTab::Find;
        } else if self.sidebar_tab == SidebarTab::Find {
            self.sidebar_tab = SidebarTab::Files;
        }
        self.replace_open = with_replace;
        self.find_index = 0;
        self.find_started = false;
        self.active_heading = None;
        self.spy_follow_scroll = false;
        self.status = if with_replace {
            "替换：输入查找与替换内容".into()
        } else {
            "查找：输入关键词，回车跳到下一处".into()
        };
        tx.focus_when_shown(if self.find_open { "sidebar-find-input" } else { "find-input" }, false);
    }

    pub fn close_find(&mut self) {
        self.resume_after_find = false;
        self.last_find_was_replace = false;
        self.search = TextEdit::new("");
        self.find_bar_open = false;
        self.find_open = false;
        if self.sidebar_tab == SidebarTab::Find {
            self.sidebar_tab = SidebarTab::Files;
        }
        self.replace_open = false;
        self.find_index = 0;
        self.find_started = false;
    }

    pub(crate) fn markdown_dialect(&self) -> rune_kit::markdown::Dialect {
        rune_kit::markdown::Dialect::default()
            .hard_breaks(self.hard_breaks)
            .html_breaks(true)
            .autolink(self.auto_links)
    }

    fn find_case(&self) -> rune_kit::Case {
        if self.find_case_sensitive {
            rune_kit::Case::Sensitive
        } else {
            rune_kit::Case::Insensitive
        }
    }

    /// Matches in visible text mapped back to exact source ranges. Regex
    /// expansions are computed against the rendered match, never Markdown
    /// delimiters or link destinations.
    fn find_pattern(&self) -> Result<regex::Regex, String> {
        Self::search_pattern(&self.find_query.text, self.find_regex, self.find_whole_word, self.find_case_sensitive)
    }

    fn search_pattern(query: &str, regex: bool, whole_word: bool, case_sensitive: bool) -> Result<regex::Regex, String> {
        let query = if regex { query.to_owned() } else { regex::escape(query) };
        let pattern = if whole_word { format!(r"\b(?:{query})\b") } else { query };
        regex::RegexBuilder::new(&pattern)
            .case_insensitive(!case_sensitive)
            .size_limit(2 * 1024 * 1024)
            .build().map_err(|err| err.to_string())
    }

    fn resolved_find_matches(&self) -> Result<Vec<FindMatch>, String> {
        if !self.find_bar_open || self.find_query.text.is_empty() { return Ok(Vec::new()); }
        let source = &self.doc().text.text;
        if self.view_mode == ViewMode::Source {
            // Link destinations and literal Markdown markers are visible in
            // source mode. Offsets here are already document byte offsets.
            let regex = self.find_pattern()?;
            return Ok(regex.captures_iter(source).filter_map(|captures| {
                let found = captures.get(0)?;
                if found.is_empty() { return None; }
                let replacement = if self.find_regex {
                    let mut expanded = String::new();
                    captures.expand(&self.replace_query.text, &mut expanded);
                    expanded
                } else {
                    self.replace_query.text.clone()
                };
                Some((vec![found.range()], Some(replacement)))
            }).collect());
        }
        let transform = crate::markdown::extensions::transform_with_highlight(source, true, self.markdown_highlight);
        if !self.find_regex && !self.find_whole_word {
            let groups = rune_kit::markdown::find_with_transform(source, &self.find_query.text, self.find_case(), self.markdown_dialect(), &transform);
            return Ok(groups.into_iter().map(|group| {
                // A non-contiguous visual match crosses hidden markup. Do
                // not replace a raw span that could leave broken delimiters.
                let replacement = (group.len() == 1 && source.get(group[0].clone()).is_some_and(|raw| {
                    if self.find_case_sensitive { raw == self.find_query.text }
                    else { raw.to_lowercase() == self.find_query.text.to_lowercase() }
                })).then(|| self.replace_query.text.clone());
                (group, replacement)
            }).collect());
        }
        let regex = self.find_pattern()?;
        let rendered = rune_kit::markdown::Rendered::new_with_transform(source, self.markdown_dialect(), &transform);
        let mut matches = Vec::new();
        for (index, text) in rendered.texts().enumerate() {
            for captures in regex.captures_iter(text) {
                let Some(found) = captures.get(0) else { continue; };
                // Zero-width regex matches cannot be highlighted reliably.
                if found.is_empty() { continue; }
                let group = rendered.source_ranges(source, index, found.range());
                if group.is_empty() { continue; }
                let replacement = (group.len() == 1 && source.get(group[0].clone()) == Some(found.as_str())).then(|| {
                    if self.find_regex {
                        let mut result = String::new();
                        captures.expand(&self.replace_query.text, &mut result);
                        result
                    } else { self.replace_query.text.clone() }
                });
                matches.push((group, replacement));
            }
        }
        Ok(matches)
    }

    pub fn find_matches(&self) -> Vec<Vec<Range<usize>>> {
        self.resolved_find_matches().unwrap_or_default().into_iter().map(|(group, _)| group).collect()
    }

    /// Called when the query text changes: restart navigation at the first match.
    pub fn find_query_changed(&mut self) {
        self.find_index = 0;
        self.find_started = false;
        let count = match self.resolved_find_matches() { Ok(matches) => matches.len(), Err(err) => { self.status = format!("无效正则表达式：{err}"); return; } };
        self.status = if self.find_query.text.is_empty() {
            "查找：输入关键词".into()
        } else if count == 0 {
            "查找：没有匹配".into()
        } else {
            format!("查找：共 {count} 处匹配")
        };
    }

    pub fn toggle_find_case(&mut self) {
        self.find_case_sensitive = !self.find_case_sensitive;
        self.find_query_changed();
    }

    pub fn toggle_find_whole_word(&mut self) { self.find_whole_word = !self.find_whole_word; self.find_query_changed(); }

    pub fn toggle_find_regex(&mut self) { self.find_regex = !self.find_regex; self.find_query_changed(); }

    pub fn next_match(&mut self, forward: bool, tx: &mut Tx) {
        let matches = match self.resolved_find_matches() { Ok(matches) => matches, Err(err) => { self.status = format!("无效正则表达式：{err}"); return; } };
        let count = matches.len();
        if count == 0 {
            self.find_index = 0;
            self.find_started = false;
            self.status = if self.find_query.text.is_empty() {
                "查找：输入关键词".into()
            } else {
                "查找：没有匹配".into()
            };
            return;
        }
        let next = if !self.find_started {
            self.find_started = true;
            if forward { 0 } else { count - 1 }
        } else {
            let current = self.find_index.min(count - 1);
            if forward {
                (current + 1) % count
            } else {
                (current + count - 1) % count
            }
        };
        self.find_index = next;
        self.status = format!("查找：第 {}/{} 处匹配", next + 1, count);
        if self.view_mode == ViewMode::Source {
            let span = &matches[next].0[0];
            self.doc_mut().text.set_selection(span.start, span.end);
        } else {
            tx.scroll_center(format!("find-match-{next}"));
        }
    }

    fn match_span(group: &[Range<usize>]) -> Option<Range<usize>> {
        let first = group.first()?;
        let last = group.last()?;
        Some(first.start..last.end)
    }

    /// Replace the current match (the source span covered by its range group).
    pub fn replace_current(&mut self, tx: &mut Tx) {
        if self.read_only { return; }
        let matches = match self.resolved_find_matches() { Ok(matches) => matches, Err(err) => { self.status = format!("无效正则表达式：{err}"); return; } };
        if matches.is_empty() {
            self.status = "替换：没有可替换的匹配".into();
            return;
        }
        let idx = if self.find_started {
            self.find_index.min(matches.len() - 1)
        } else {
            self.find_started = true;
            0
        };
        let (group, replacement) = &matches[idx];
        let Some(replacement) = replacement else { self.status = "匹配跨越 Markdown 格式或生成内容，不能安全替换".into(); return; };
        let Some(span) = Self::match_span(group) else { return; };
        let caret = span.start + replacement.len();
        self.push_undo_checkpoint();
        {
            let doc = self.doc_mut();
            if span.end > doc.text.text.len() {
                return;
            }
            doc.text.text.replace_range(span, replacement);
            doc.text.anchor = caret.min(doc.text.text.len());
            doc.text.focus = caret.min(doc.text.text.len());
            doc.dirty = true;
        }
        self.find_index = idx;
        self.find_started = true;
        self.sync_title(tx);
        tx.set_document_edited(true);
        self.autosave_active_draft();
        self.observe_history();
        let remaining = self.find_matches().len();
        self.status = format!("替换：已替换 1 处，剩余 {remaining} 处匹配");
        if remaining > 0 {
            let next = self.find_index.min(remaining - 1);
            tx.scroll_center(format!("find-match-{next}"));
        }
    }

    /// Replace every current match in one pass; returns the number replaced.
    pub fn replace_all(&mut self, tx: &mut Tx) -> usize {
        if self.read_only { return 0; }
        let matches = match self.resolved_find_matches() { Ok(matches) => matches, Err(err) => { self.status = format!("无效正则表达式：{err}"); return 0; } };
        let total = matches.len();
        let mut spans: Vec<(Range<usize>, String)> = matches.into_iter().filter_map(|(group, replacement)| Some((Self::match_span(&group)?, replacement?))).collect();
        spans.sort_by_key(|(span, _)| (span.start, span.end));
        spans.dedup_by(|a,b| a.0 == b.0);
        // A mapped transform may produce overlapping source spans. Skip
        // ambiguous ranges instead of performing offset-invalid edits.
        let mut end = 0;
        spans.retain(|(span, _)| { if span.start < end { false } else { end = span.end; true } });
        if spans.is_empty() {
            self.status = if total > 0 { "匹配跨越 Markdown 格式或生成内容，不能安全替换".into() } else { "替换：没有可替换的匹配".into() };
            return 0;
        }
        let count = spans.len();
        self.push_undo_checkpoint();
        {
            let doc = self.doc_mut();
            let mut text = doc.text.text.clone();
            for (span, replacement) in spans.iter().rev() {
                if span.end <= text.len() {
                    text.replace_range(span.clone(), replacement);
                }
            }
            doc.text.text = text;
            doc.text.anchor = 0;
            doc.text.focus = 0;
            doc.dirty = true;
        }
        self.find_index = 0;
        self.find_started = false;
        self.sync_title(tx);
        tx.set_document_edited(true);
        self.autosave_active_draft();
        self.observe_history();
        self.status = if total == count { format!("替换：已全部替换 {count} 处") } else { format!("替换：已替换 {count} 处，跳过 {} 处不安全的格式或生成内容", total - count) };
        count
    }

    // ───────────────────────── editing commands ─────────────────────────

    /// Resolve authored same-document anchors and local Markdown links inside
    /// the editor. External web links keep the system handler; executable and
    /// unknown schemes are never handed to the OS.
    pub fn follow_document_link(&mut self, url: &str, tx: &mut Tx) {
        if self.follow_toc_link(url, tx) { return; }
        if url.starts_with("http://") || url.starts_with("https://") || url.starts_with("mailto:") {
            self.status = format!("已打开链接：{url}");
            let _ = tx.open_url(url);
            return;
        }
        let (path, fragment) = url.split_once('#').map_or((url, None), |(path, fragment)| (path, Some(fragment)));
        if path.is_empty() {
            if let Some(fragment) = fragment { self.jump_heading_fragment(fragment, tx); }
            return;
        }
        if path.starts_with("//") || path.split('/').next().is_some_and(|first| first.contains(':')) { self.status = "不支持的链接协议".into(); return; }
        let Some(decoded) = decode_link_component(path) else { self.status = "无效的链接路径".into(); return; };
        let candidate = Path::new(&decoded);
        let base = self.doc().path.as_ref().and_then(|p| p.parent()).or(self.workspace_dir.as_deref());
        let resolved = if candidate.is_absolute() { candidate.to_path_buf() } else if let Some(base) = base { base.join(candidate) } else { self.status = "请先保存文档，才能解析相对链接".into(); return; };
        if !resolved.is_file() || !resolved.extension().and_then(|p| p.to_str()).is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "md" | "markdown" | "mdown" | "txt")) {
            self.status = "本地 Markdown 链接的目标不存在或格式不支持".into();
            return;
        }
        // Opening another tab does not discard or replace existing documents.
        // Retain the current draft while navigating a local link.
        let canonical = resolved.canonicalize().unwrap_or(resolved);
        self.open_path_unchecked(canonical.clone(), tx);
        if self.doc().path.as_ref().is_some_and(|p| normalized_path_key(p) == normalized_path_key(&canonical)) {
            if let Some(fragment) = fragment { self.jump_heading_fragment(fragment, tx); }
        }
    }

    fn jump_heading_fragment(&mut self, fragment: &str, tx: &mut Tx) {
        self.commit_block();
        let Some(fragment) = decode_link_component(fragment) else { self.status = "无效的标题链接".into(); return; };
        let target = fragment.to_lowercase();
        let headings = self.outline();
        let anchors = crate::markdown::extensions::heading_anchors(headings.iter().map(|h| h.title.as_str()));
        let index = anchors.iter().position(|anchor| *anchor == target)
            .or_else(|| headings.iter().position(|heading| heading.title.to_lowercase() == target));
        if let Some(index) = index {
            self.active_heading = Some(index);
            self.spy_follow_scroll = false;
            self.status = format!("已定位：{}", self.outline()[index].title);
            tx.scroll_center(format!("heading-{index}"));
        } else { self.status = format!("没有找到标题：{fragment}"); }
    }

    pub fn follow_toc_link(&mut self, url: &str, tx: &mut Tx) -> bool {
        if let Some(number) = url.strip_prefix("#rune-footnote-").and_then(|raw| raw.parse::<usize>().ok()) {
            use rune_markdown::{Event, Options, Parser, Tag};
            self.commit_block();
            let mut labels = Vec::new();
            let mut definitions = Vec::new();
            for (event, range) in Parser::new_ext(&self.doc().text.text, Options::ENABLE_FOOTNOTES).into_offset_iter() {
                match event {
                    Event::FootnoteReference(label) => {
                        if !labels.contains(&label.to_string()) { labels.push(label.to_string()); }
                    }
                    Event::Start(Tag::FootnoteDefinition(label)) => definitions.push((label.to_string(), range.start)),
                    _ => {}
                }
            }
            if let Some(label) = number.checked_sub(1).and_then(|i| labels.get(i)) {
                if let Some((_, at)) = definitions.iter().find(|(name, _)| name == label) {
                    let at = *at;
                    self.doc_mut().text.set_selection(at, at);
                    if let Some(index) = self.blocks().iter().position(|r| r.start <= at && at <= r.end) {
                        self.start_block(index, tx);
                        tx.scroll_center("block-editor");
                    }
                    self.status = format!("已定位脚注 {label}");
                }
            }
            return true;
        }
        let Some(index) = url.strip_prefix("#rune-toc-").and_then(|raw| raw.parse::<usize>().ok()) else { return false; };
        self.commit_block();
        if let Some(entry) = self.outline().get(index) {
            self.active_heading = Some(index);
            self.spy_follow_scroll = false;
            self.status = format!("已定位：{}", entry.title);
            tx.scroll_center(format!("heading-{index}"));
        }
        true
    }

    pub fn outline(&self) -> Vec<OutlineEntry> {
        crate::markdown::extensions::parsed_headings(&self.doc().text.text).into_iter()
            .filter(|(_, title, _)| !title.is_empty())
            .map(|(level, title, offset)| OutlineEntry { level, title, offset }).collect()
    }
}


#[cfg(test)]
mod tests;

fn decode_link_component(value: &str) -> Option<String> {
    let mut bytes = value.bytes();
    let mut decoded = Vec::with_capacity(value.len());
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let high = (bytes.next()? as char).to_digit(16)?;
            let low = (bytes.next()? as char).to_digit(16)?;
            decoded.push((high * 16 + low) as u8);
        } else { decoded.push(byte); }
    }
    let decoded = String::from_utf8(decoded).ok()?;
    (!decoded.chars().any(char::is_control)).then_some(decoded)
}

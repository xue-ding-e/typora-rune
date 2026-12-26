use super::*;

pub(super) use crate::domain::preferences::StoredPrefs;

pub(super) fn app_data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("TYPORA_RUNE_HOME") {
        if !dir.is_empty() {
            return Some(PathBuf::from(dir));
        }
    }
    #[cfg(not(test))]
    if rune::is_headless() {
        return None;
    }
    #[cfg(not(test))]
    {
        return std::env::var_os("APPDATA")
            .map(|base| PathBuf::from(base).join("TyporaRune"))
            .or_else(|| {
                std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".typora-rune"))
            });
    }
    // Unit tests never read or write the real user profile.
    #[cfg(test)]
    {
        None
    }
}

pub(super) fn prefs_file(dir: &Path) -> PathBuf {
    dir.join("prefs.ini")
}

pub(super) fn parse_prefs(text: &str) -> StoredPrefs {
    let mut prefs = StoredPrefs::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim();
        match key.trim() {
            "theme" => {
                if let Some(name) = theme::ThemeName::parse(value) {
                    prefs.theme_name = name;
                    prefs.dark = name.dark();
                }
            }
            "sidebar_open" => prefs.sidebar_open = value == "true" || value == "1",
            "sidebar_width" => {
                if let Ok(width) = value.parse::<f32>() {
                    if width.is_finite() {
                        prefs.sidebar_width = width.clamp(180.0, 420.0);
                    }
                }
            }
            "sidebar_tab" => {
                prefs.sidebar_tab = if value == "outline" {
                    SidebarTab::Outline
                } else {
                    SidebarTab::Files
                };
            }
            "active_title" => {
                if !value.is_empty() {
                    prefs.active_title = Some(value.to_string());
                }
            }
            "window" => {
                let parts: Vec<&str> = value.split(',').map(str::trim).collect();
                if parts.len() == 7 {
                    let parsed = (
                        parts[0].parse::<i32>(),
                        parts[1].parse::<i32>(),
                        parts[2].parse::<u32>(),
                        parts[3].parse::<u32>(),
                        parts[4].parse::<f64>(),
                        parts[5].parse::<bool>(),
                        parts[6].parse::<bool>(),
                    );
                    if let (Ok(x), Ok(y), Ok(w), Ok(h), Ok(scale), Ok(max), Ok(full)) = parsed {
                        if w >= 400 && h >= 300 && scale.is_finite() && scale > 0.0 {
                            prefs.window = Some(WindowPlacement {
                                position: (x, y),
                                content_size: (w, h),
                                scale,
                                maximized: max,
                                full_screen: full,
                                ..WindowPlacement::default()
                            });
                        }
                    }
                }
            }
            "workspace" => {
                if !value.is_empty() {
                    prefs.workspace = Some(PathBuf::from(value));
                }
            }
            "image_mode" => {
                prefs.image_mode = match value {
                    "current" => ImageInsertMode::CurrentFolder,
                    "assets" => ImageInsertMode::Assets,
                    "filename_assets" => ImageInsertMode::FilenameAssets,
                    "custom" => ImageInsertMode::Custom,
                    _ => prefs.image_mode,
                };
            }
            "image_custom_folder" => {
                if !value.is_empty() {
                    prefs.image_custom_folder = value.to_string();
                }
            }
            "image_auto_create_folder" => {
                prefs.image_auto_create_folder = value == "true" || value == "1"
            }
            "image_auto_escape" => prefs.image_auto_escape = value == "true" || value == "1",
            "restore_workspace" => prefs.restore_workspace = value == "true" || value == "1",
            "draft_autosave" => prefs.draft_autosave = value == "true" || value == "1",
            "recent_file" => {
                if !value.is_empty() && !prefs.recent_files.iter().any(|p| p == Path::new(value)) {
                    prefs.recent_files.push(PathBuf::from(value));
                }
            }
            "closed_file" => {
                if !value.is_empty() && prefs.closed_files.len() < 10 && !prefs.closed_files.iter().any(|p| p == Path::new(value)) {
                    prefs.closed_files.push(PathBuf::from(value));
                }
            }
            "recent_dir" => {
                if !value.is_empty() && !prefs.recent_dirs.iter().any(|p| p == Path::new(value)) {
                    prefs.recent_dirs.push(PathBuf::from(value));
                }
            }
            "body_font" => { if let Some(font) = theme::BodyFont::parse(value) { prefs.body_font = font; } }
            "editor_font_size" => {
                if let Ok(size) = value.parse::<f32>() {
                    if size.is_finite() {
                        prefs.editor_font_size = size.clamp(12.0, 24.0);
                    }
                }
            }
            "export_follow_theme" => prefs.export_follow_theme = value == "true" || value == "1",
            "editor_line_spacing" => {
                if let Ok(spacing) = value.parse::<f32>() {
                    if spacing.is_finite() {
                        prefs.editor_line_spacing = spacing.clamp(1.0, 2.0);
                    }
                }
            }
            "export_open_after" => prefs.export_open_after = value == "true" || value == "1",
            "restore_window_placement" => {
                prefs.restore_window_placement = value == "true" || value == "1"
            }
            "show_status_bar" => prefs.show_status_bar = value == "true" || value == "1",
            "show_toolbar" => prefs.show_toolbar = value == "true" || value == "1",
            "file_view_tree" => prefs.file_view_tree = value == "true" || value == "1",
            "copy_markdown_by_default" => prefs.copy_markdown_by_default = value == "true" || value == "1",
            "auto_pair_markdown" => prefs.auto_pair_markdown = value == "true" || value == "1",
            "auto_pair" => prefs.auto_pair = value == "true" || value == "1",
            "smart_quotes" => prefs.smart_quotes = value == "true" || value == "1",
            "smart_dashes" => prefs.smart_dashes = value == "true" || value == "1",
            "spellcheck" => prefs.spellcheck = value == "true" || value == "1",
            "wrap_code" => prefs.wrap_code = value == "true" || value == "1",
            "hard_breaks" => prefs.hard_breaks = value == "true" || value == "1",
            "markdown_highlight" => prefs.markdown_highlight = value == "true" || value == "1",
            "auto_links" => prefs.auto_links = value == "true" || value == "1",
            "default_code_language" => prefs.default_code_language = value.to_owned(),
            "export_paper" => {
                if matches!(value, "A4" | "Letter" | "A3") {
                    prefs.export_paper = value.to_string();
                }
            }
            "export_margin" => {
                if matches!(value, "normal" | "narrow" | "wide") {
                    prefs.export_margin = value.to_string();
                }
            }
            "export_default_dir" => prefs.export_default_dir = value.to_string(),
            "export_auto_create_dir" => {
                prefs.export_auto_create_dir = value == "true" || value == "1"
            }
            "recent_export" => {
                if !value.is_empty() && !prefs.recent_exports.iter().any(|p| p == Path::new(value))
                {
                    prefs.recent_exports.push(PathBuf::from(value));
                }
            }
            _ => {}
        }
    }
    prefs
}

pub(super) fn load_prefs_from(dir: &Path) -> Option<StoredPrefs> {
    std::fs::read_to_string(prefs_file(dir))
        .ok()
        .map(|text| parse_prefs(&text))
}

pub(super) fn save_prefs_to(dir: &Path, state: &State) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let mut content = format!(
        "theme={}\nsidebar_open={}\nsidebar_width={:.1}\nsidebar_tab={}\nactive_title={}\n",
        state.current_theme().id(),
        state.sidebar_open,
        state.sidebar_width,
        match state.sidebar_tab {
            // A search is transient. Its input and matches do not survive a restart.
            SidebarTab::Files | SidebarTab::Find => "files",
            SidebarTab::Outline => "outline",
        },
        state.doc().title,
    );
    if let Some(w) = state.window_placement {
        content.push_str(&format!(
            "window={},{},{},{},{:.3},{},{}\n",
            w.position.0,
            w.position.1,
            w.content_size.0,
            w.content_size.1,
            w.scale,
            w.maximized,
            w.full_screen
        ));
    }
    if let Some(root) = &state.workspace_dir {
        content.push_str(&format!("workspace={}\n", root.display()));
    }
    content.push_str(&format!(
        "image_mode={}\nimage_custom_folder={}\nimage_auto_create_folder={}\nimage_auto_escape={}\nrestore_workspace={}\ndraft_autosave={}\n",
        match state.image_mode {
            ImageInsertMode::CurrentFolder => "current",
            ImageInsertMode::Assets => "assets",
            ImageInsertMode::FilenameAssets => "filename_assets",
            ImageInsertMode::Custom => "custom",
        },
        state.image_custom_folder.text.trim(),
        state.image_auto_create_folder,
        state.image_auto_escape,
        state.restore_workspace,
        state.draft_autosave,
    ));
    for path in &state.recent_files {
        content.push_str(&format!("recent_file={}\n", path.display()));
    }
    for path in &state.closed_files {
        content.push_str(&format!("closed_file={}\n", path.display()));
    }
    for path in &state.recent_dirs {
        content.push_str(&format!("recent_dir={}\n", path.display()));
    }
    content.push_str(&format!("editor_font_size={:.1}\nbody_font={}\n", state.editor_font_size, state.body_font.id()));
    content.push_str(&format!(
        "editor_line_spacing={:.1}\n",
        state.editor_line_spacing
    ));
    content.push_str(&format!(
        "export_follow_theme={}\nexport_open_after={}\nrestore_window_placement={}\n",
        state.export_follow_theme, state.export_open_after, state.restore_window_placement
    ));
    content.push_str(&format!("show_status_bar={}\nshow_toolbar={}\nfile_view_tree={}\n", state.show_status_bar, state.show_toolbar, state.file_view_tree));
    content.push_str(&format!("auto_pair={}\nauto_pair_markdown={}\ncopy_markdown_by_default={}\n", state.auto_pair, state.auto_pair_markdown, state.copy_markdown_by_default));
    content.push_str(&format!("smart_quotes={}\nsmart_dashes={}\nspellcheck={}\n",
        state.smart_quotes, state.smart_dashes, state.spellcheck));
    content.push_str(&format!("wrap_code={}\nhard_breaks={}\n", state.wrap_code, state.hard_breaks));
    content.push_str(&format!("markdown_highlight={}\n", state.markdown_highlight));
    content.push_str(&format!("auto_links={}\ndefault_code_language={}\n", state.auto_links, state.default_code_language.text.replace(['\r', '\n'], "")));
    content.push_str(&format!("export_paper={}\n", state.export_paper));
    content.push_str(&format!("export_margin={}\n", state.export_margin));
    content.push_str(&format!(
        "export_default_dir={}\n",
        state.export_default_dir.text
    ));
    content.push_str(&format!(
        "export_auto_create_dir={}\n",
        state.export_auto_create_dir
    ));
    for path in &state.recent_exports {
        content.push_str(&format!("recent_export={}\n", path.display()));
    }
    std::fs::write(prefs_file(dir), content)
}

// ───────────────────────── unsaved draft autosave ─────────────────────────

pub(super) struct SavedDraft {
    pub(super) id: u32,
    pub(super) title: String,
    pub(super) path: Option<PathBuf>,
    pub(super) text: String,
    pub(super) saved_at: u128,
}

pub(super) fn drafts_dir(dir: &Path) -> PathBuf {
    dir.join("drafts")
}

pub(super) fn draft_paths(dir: &Path, id: u32) -> (PathBuf, PathBuf) {
    let base = drafts_dir(dir);
    (
        base.join(format!("{id}.md")),
        base.join(format!("{id}.meta")),
    )
}

/// Autosave one dirty document's full text plus metadata for recovery.
pub(super) fn save_draft_to(dir: &Path, doc: &Doc) -> std::io::Result<()> {
    std::fs::create_dir_all(drafts_dir(dir))?;
    let (text_path, meta_path) = draft_paths(dir, doc.id);
    let saved_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path_line = doc
        .path
        .as_ref()
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|| "-".into());
    let meta = format!("{}\n{}\n{saved_at}\n", doc.title, path_line);
    std::fs::write(&text_path, &doc.text.text)?;
    std::fs::write(meta_path, meta)
}

pub(super) fn clear_draft_in(dir: &Path, id: u32) {
    let (text_path, meta_path) = draft_paths(dir, id);
    let _ = std::fs::remove_file(text_path);
    let _ = std::fs::remove_file(meta_path);
}

pub(super) fn load_drafts_from(dir: &Path) -> Vec<SavedDraft> {
    let mut drafts = Vec::new();
    let Ok(entries) = std::fs::read_dir(drafts_dir(dir)) else {
        return drafts;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("meta") {
            continue;
        }
        let Some(id) = path
            .file_stem()
            .and_then(|s| s.to_str())
            .and_then(|s| s.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(meta) = std::fs::read_to_string(&path) else {
            continue;
        };
        let mut lines = meta.lines();
        let Some(title) = lines.next() else {
            continue;
        };
        let path = lines
            .next()
            .filter(|p| !p.is_empty() && *p != "-")
            .map(PathBuf::from);
        let saved_at = lines
            .next()
            .and_then(|t| t.parse::<u128>().ok())
            .unwrap_or(0);
        let (text_path, _) = draft_paths(dir, id);
        let Ok(text) = std::fs::read_to_string(text_path) else {
            continue;
        };
        drafts.push(SavedDraft {
            id,
            title: title.to_string(),
            path,
            text,
            saved_at,
        });
    }
    drafts.sort_by_key(|d| d.id);
    drafts
}

impl State {
    pub(super) fn apply_prefs(&mut self, prefs: StoredPrefs) {
        self.dark = prefs.dark;
        self.theme_name = prefs.theme_name;
        self.sidebar_open = prefs.sidebar_open;
        self.set_sidebar_width(prefs.sidebar_width);
        self.sidebar_tab = prefs.sidebar_tab;
        if let Some(title) = prefs.active_title {
            if let Some(idx) = self.docs.iter().position(|doc| doc.title == title) {
                self.active = idx;
            }
        }
        self.window_placement = prefs.window;
        self.workspace_dir = prefs.workspace;
        self.image_mode = prefs.image_mode;
        self.image_custom_folder = TextEdit::new(&prefs.image_custom_folder);
        self.image_auto_create_folder = prefs.image_auto_create_folder;
        self.image_auto_escape = prefs.image_auto_escape;
        self.restore_workspace = prefs.restore_workspace;
        self.draft_autosave = prefs.draft_autosave;
        // Drop stale recent entries during restore so menus never offer a file
        // or folder that no longer exists on disk.
        self.recent_files = prefs.recent_files;
        self.recent_files.retain(|path| path.is_file());
        self.closed_files = prefs.closed_files;
        self.closed_files.retain(|path| path.is_file());
        self.recent_dirs = prefs.recent_dirs;
        self.recent_dirs.retain(|path| path.is_dir());
        self.editor_font_size = prefs.editor_font_size;
        self.body_font = prefs.body_font;
        self.editor_line_spacing = prefs.editor_line_spacing;
        self.export_follow_theme = prefs.export_follow_theme;
        self.export_open_after = prefs.export_open_after;
        self.restore_window_placement = prefs.restore_window_placement;
        self.show_status_bar = prefs.show_status_bar;
        self.show_toolbar = prefs.show_toolbar;
        self.file_view_tree = prefs.file_view_tree;
        self.auto_pair = prefs.auto_pair;
        self.auto_pair_markdown = prefs.auto_pair_markdown;
        self.copy_markdown_by_default = prefs.copy_markdown_by_default;
        self.smart_quotes = prefs.smart_quotes;
        self.smart_dashes = prefs.smart_dashes;
        self.spellcheck = prefs.spellcheck;
        self.wrap_code = prefs.wrap_code;
        self.hard_breaks = prefs.hard_breaks;
        self.auto_links = prefs.auto_links;
        self.markdown_highlight = prefs.markdown_highlight;
        self.default_code_language = TextEdit::new(&prefs.default_code_language);
        self.export_paper = prefs.export_paper;
        self.export_margin = prefs.export_margin;
        self.export_default_dir = TextEdit::new(&prefs.export_default_dir);
        self.export_auto_create_dir = prefs.export_auto_create_dir;
        self.recent_exports = prefs.recent_exports;
        self.recent_exports.retain(|path| path.is_file());
    }

    /// Persist theme, sidebar state, active tab and active document.
    /// Silent on failure: preferences are a convenience, never a blocker to editing.
    pub fn save_prefs(&self) {
        let Some(dir) = app_data_dir() else {
            return;
        };
        if let Err(err) = save_prefs_to(&dir, self) {
            eprintln!("typora-rune: could not save preferences: {err}");
        }
    }

    /// Autosave the active document when it has unsaved changes, or remove its
    /// stale draft once clean. No-op without a data directory (plain headless).
    pub fn autosave_active_draft(&self) {
        if !self.draft_autosave {
            return;
        }
        let Some(dir) = app_data_dir() else {
            return;
        };
        if let Err(err) = self.autosave_active_draft_to(&dir) {
            eprintln!("typora-rune: could not autosave draft: {err}");
        }
    }

    pub(super) fn autosave_active_draft_to(&self, dir: &Path) -> std::io::Result<()> {
        if !self.draft_autosave {
            return Ok(());
        }
        let doc = self.doc();
        if let Some(range) = self.block_range.as_ref().filter(|_| self.editing_block.is_some()) {
            let source = if self.active_block_is_rich() {
                markdown_from_rich_edit(&self.block_visual)
            } else {
                self.block_edit.text.clone()
            };
            if doc.text.text.get(range.clone()).is_some_and(|previous| previous != source) {
                // Save an independent snapshot, leaving the live editor and its undo state intact.
                let mut text = doc.text.text.clone();
                text.replace_range(range.clone(), &source);
                let snapshot = Doc::new(doc.id, &doc.title, doc.path.clone(), &text);
                return save_draft_to(dir, &snapshot);
            }
        }
        if doc.dirty {
            save_draft_to(dir, doc)
        } else {
            clear_draft_in(dir, doc.id);
            Ok(())
        }
    }

    pub(super) fn clear_active_draft(&self) {
        if let Some(dir) = app_data_dir() {
            clear_draft_in(&dir, self.doc().id);
        }
    }

    /// Draft ids are filenames on disk. A folder can have a different ordering
    /// after a restart, so match saved files by path and reserve ids for drafts.
    pub(super) fn restore_drafts(&mut self, dir: &Path) -> usize {
        let drafts = load_drafts_from(dir);
        let Some(newest) = drafts.iter().max_by_key(|draft| draft.saved_at) else {
            return 0;
        };
        let newest_id = newest.id;
        let count = drafts.len();
        if self.is_pristine_session() {
            self.docs.clear();
        }
        let ids: std::collections::HashSet<_> = drafts.iter().map(|draft| draft.id).collect();
        let canonical = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_owned());
        let mut open_files: std::collections::HashMap<_, _> = self.docs.iter().enumerate()
            .filter_map(|(idx, doc)| Some((canonical(doc.path.as_deref()?), idx)))
            .collect();
        if let Some(id) = ids.iter().max() {
            self.next_id = self.next_id.max(id.saturating_add(1));
        }
        for draft in drafts {
            let target = draft.path.as_deref().and_then(|path| open_files.remove(&canonical(path)));
            let mut doc = Doc::new(draft.id, &draft.title, draft.path, &draft.text);
            doc.text.anchor = doc.text.text.len();
            doc.text.focus = doc.text.anchor;
            doc.dirty = true;
            let idx = if let Some(idx) = target {
                self.docs[idx] = doc;
                idx
            } else {
                self.docs.push(doc);
                self.docs.len() - 1
            };
            if draft.id == newest_id {
                self.active = idx;
            }
        }
        // Only clean files can have inherited an id taken by a recovered draft.
        for doc in &mut self.docs {
            if !doc.dirty && ids.contains(&doc.id) {
                doc.id = self.next_id;
                self.next_id += 1;
            }
        }
        self.view_mode = ViewMode::Live;
        self.active_heading = None;
        self.scroll_y = 0.0;
        self.spy_follow_scroll = false;
        self.refresh_active_images();
        count
    }
}

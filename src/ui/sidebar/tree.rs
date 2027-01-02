//! Folder view. Only directory changes and file operations access the
//! filesystem. Pointer movement and layout use the in-memory workspace.
use super::*;
use rune::Key;
use rune_kit::glyphs;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

pub(super) fn visible_file(s: &State, doc: &crate::app::Doc) -> bool {
    // A newly opened empty directory starts with a scratch page.
    !(s.workspace_dir.is_some()
        && s.docs.len() == 1
        && doc.path.is_none()
        && !doc.dirty
        && doc.text.text.is_empty())
}

fn folder_key(path: &Path) -> String {
    if path.as_os_str().is_empty() {
        "workspace-root".into()
    } else {
        format!("group-{}", path.to_string_lossy().replace('\\', "/"))
    }
}

struct Node {
    path: PathBuf,
    key: String,
    file: Option<usize>,
}

fn nodes(s: &State, root: &Path) -> Vec<Node> {
    let mut rows = vec![Node {
        key: "workspace-root".into(),
        path: PathBuf::new(),
        file: None,
    }];
    if s.root_collapsed {
        return rows;
    }

    // Path ordering puts a folder immediately before its descendants, so
    // collapsing a branch can skip that whole subtree by component prefix.
    let mut entries = BTreeMap::new();
    for folder in &s.workspace_folders {
        entries.insert(folder.clone(), None);
    }
    let mut external = Vec::new();
    for (idx, doc) in s.docs.iter().enumerate() {
        if !visible_file(s, doc) {
            continue;
        }
        if let Some(relative) = doc.path.as_deref().and_then(|p| p.strip_prefix(root).ok()) {
            for parent in relative
                .ancestors()
                .skip(1)
                .filter(|p| !p.as_os_str().is_empty())
            {
                entries.entry(parent.to_path_buf()).or_insert(None);
            }
            entries.insert(relative.to_owned(), Some(idx));
        } else {
            // Untitled tabs and files opened from outside the folder have no
            // ancestors inside the workspace. Retain their real identities.
            external.push(Node {
                key: format!("file-{}", doc.id),
                path: PathBuf::from(&doc.title),
                file: Some(idx),
            });
        }
    }
    let mut hidden: Option<PathBuf> = None;
    for (path, file) in entries {
        if hidden.as_ref().is_some_and(|dir| path.starts_with(dir)) {
            continue;
        }
        let key = if let Some(idx) = file {
            format!("file-{}", s.docs[idx].id)
        } else {
            let name = path.to_string_lossy().replace('\\', "/");
            hidden = s.collapsed_groups.contains(&name).then(|| path.clone());
            folder_key(&path)
        };
        rows.push(Node { path, key, file });
    }
    rows.extend(external);
    rows
}

pub(super) fn workspace(tree: El, s: &State, t: &Theme) -> El {
    let root = s
        .workspace_dir
        .as_deref()
        .or_else(|| s.docs.iter().find_map(|d| d.path.as_deref()?.parent()))
        .unwrap_or(Path::new("."));
    let rows = nodes(s, root);
    let mut tree = tree
        .role("tree")
        .label("文件树")
        .focus_group()
        .focus_group_wrap(false);
    for (i, node) in rows.iter().enumerate() {
        let level = node.path.components().count() as f32;
        let parent = node.path.parent().map(folder_key);
        let label = node
            .path
            .file_name()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_else(|| s.workspace_name.clone());
        let indent = (12.0 + 16.0 * level).min((s.sidebar_width - 88.0).max(0.0));
        let base = row()
            .key(node.key.clone())
            .w_full()
            .h(32.0)
            .items_center()
            .gap(5.0)
            .role("treeitem")
            .focusable(true)
            .cursor(Cursor::Pointer)
            .pr(10.0)
            .hover_fill(t.file_hover_bg);
        let item = if let Some(idx) = node.file {
            let doc = &s.docs[idx];
            let active = idx == s.active;
            let ink = if active {
                t.file_active_text
            } else {
                t.file_text
            };
            let item = base
                .pl(indent + 14.0)
                .label(format!("打开 {}", doc.title))
                .a11y_selected(active)
                .hover_fill(if active {
                    t.file_active_bg
                } else {
                    t.file_hover_bg
                })
                .fill(if active {
                    t.file_active_bg
                } else {
                    Color::TRANSPARENT
                })
                .border_sides(
                    [0., 0., 0., 4.],
                    if active {
                        t.file_active_border
                    } else {
                        Color::TRANSPARENT
                    },
                )
                .child(icon(&glyphs::FILE_TEXT, 16.0).color(ink))
                .child(
                    text(label)
                        .font(FONT_FILE)
                        .color(ink)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .on_key_preview(move |s: &mut State, ev, tx| {
                    if ev.mods != rune::Mods::default() {
                        return false;
                    }
                    if ev.key == Key::Left
                        && let Some(key) = &parent
                    {
                        tx.focus(key.clone(), true);
                        return true;
                    }
                    if ev.key == Key::Function(2)
                        && let Some(path) = s.docs[idx].path.as_deref()
                    {
                        let dir = path.parent().unwrap_or(Path::new(".")).to_owned();
                        s.open_context_menu(Some(s.docs[idx].id), dir, 0.0, 0.0);
                        s.begin_rename(tx);
                        return true;
                    }
                    false
                });
            file_actions(item, idx, doc.id)
        } else {
            let group = node.path.to_string_lossy().replace('\\', "/");
            let collapsed = if i == 0 {
                s.root_collapsed
            } else {
                s.collapsed_groups.contains(&group)
            };
            let folder = root.join(&node.path);
            let child = rows
                .get(i + 1)
                .filter(|next| next.path.parent() == Some(node.path.as_path()))
                .map(|next| next.key.clone());
            let key_group = group.clone();
            base.pl(indent)
                .expanded(!collapsed)
                .label(format!("折叠或展开文件夹 {label}"))
                .child(
                    text(if collapsed { "▸" } else { "▾" })
                        .w(10.0)
                        .font(FONT_SMALL)
                        .color(t.tab_inactive),
                )
                .child(
                    icon(
                        if collapsed {
                            &glyphs::FOLDER
                        } else {
                            &glyphs::FOLDER_OPEN
                        },
                        16.0,
                    )
                    .color(t.folder_icon),
                )
                .child(
                    text(label)
                        .font(FONT_FILE)
                        .color(t.file_text)
                        .truncate()
                        .grow(1.0)
                        .min_w(0.0),
                )
                .on_key_preview(move |s: &mut State, ev, tx| {
                    if ev.mods != rune::Mods::default() || !matches!(ev.key, Key::Left | Key::Right)
                    {
                        return false;
                    }
                    let expand = ev.key == Key::Right;
                    if expand == collapsed {
                        toggle(s, &key_group);
                    } else if let Some(key) = if expand { &child } else { &parent } {
                        tx.focus(key.clone(), true);
                        tx.scroll_into_view(key.clone());
                    }
                    true
                })
                .on_press(move |s: &mut State| toggle(s, &group))
                .on_secondary_press(move |s: &mut State, press: PointerPress, _: &mut Tx| {
                    s.open_context_menu(None, folder.clone(), press.x, press.y);
                })
        };
        tree = tree.child(item);
    }
    tree
}

fn toggle(s: &mut State, group: &str) {
    if group.is_empty() {
        s.toggle_root_collapsed();
    } else {
        s.toggle_folder_group(group);
    }
}

use std::path::{Path, PathBuf};

pub fn workspace_root(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_path_buf())
}

/// One traversal supplies both the documents and the tree. Read directory
/// contents here, never during a frame. Keep empty directories addressable.
pub fn scan(root: &Path) -> (Vec<PathBuf>, Vec<PathBuf>) {
    fn walk(
        root: &Path,
        dir: &Path,
        depth: usize,
        files: &mut Vec<PathBuf>,
        folders: &mut Vec<PathBuf>,
    ) {
        if depth > 8 || files.len() >= 300 {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        if dir != root
            && let Ok(relative) = dir.strip_prefix(root)
        {
            folders.push(relative.to_owned());
        }
        let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
        paths.sort();
        for path in paths {
            if files.len() >= 300 {
                break;
            }
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            if path.is_dir() {
                if !matches!(name, "target" | "node_modules" | "dist") {
                    walk(root, &path, depth + 1, files, folders);
                }
            } else if crate::services::files::is_markdown_path(&path)
                && path
                    .metadata()
                    .is_ok_and(|meta| meta.is_file() && meta.len() <= 4 * 1024 * 1024)
            {
                files.push(path);
            }
        }
    }
    let mut files = Vec::new();
    let mut folders = Vec::new();
    walk(root, root, 0, &mut files, &mut folders);
    files.sort();
    (files, folders)
}

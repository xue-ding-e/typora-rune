//! Link and image operations share the Markdown parser's source offsets.
use super::*;
use rune_markdown::{Event, Parser, Tag, TagEnd};

#[derive(Debug)]
struct InlineObject {
    range: Range<usize>,
    label: Range<usize>,
    destination: String,
    title: String,
    image: bool,
}

fn object_at(text: &str, caret: usize, image: bool) -> Option<InlineObject> {
    let mut stack: Vec<InlineObject> = Vec::new();
    for (event, range) in Parser::new_ext(text, crate::markdown::document_options()).into_offset_iter() {
        match event {
            Event::Start(Tag::Link { dest_url, title, .. } | Tag::Image { dest_url, title, .. }) => {
                let is_image = text[range.clone()].starts_with("![");
                stack.push(InlineObject { range: range.clone(), label: range.end..range.start, destination: dest_url.into_owned(), title: title.into_owned(), image: is_image });
            }
            Event::End(TagEnd::Link | TagEnd::Image) => {
                if let Some(mut object) = stack.pop() {
                    if object.label.start > object.label.end {
                        let raw = &text[object.range.clone()];
                        let prefix = if object.image { "![" } else { "[" };
                        if raw.strip_prefix(prefix).is_some_and(|rest| rest.starts_with(']')) {
                            let at = object.range.start + prefix.len();
                            object.label = at..at;
                        }
                    }
                    if object.image == image && object.range.start <= caret && caret <= object.range.end
                        && object.label.start <= object.label.end
                    {
                        return Some(object);
                    }
                    if let Some(parent) = stack.last_mut() {
                        parent.label.start = parent.label.start.min(object.range.start);
                        parent.label.end = parent.label.end.max(object.range.end);
                    }
                }
            }
            _ => {
                if let Some(object) = stack.last_mut() {
                    object.label.start = object.label.start.min(range.start);
                    object.label.end = object.label.end.max(range.end);
                }
            }
        }
    }
    None
}

impl State {
    fn active_object(&self, image: bool) -> Option<InlineObject> {
        let (source, caret) = self.structural_source()?;
        object_at(&source, caret, image)
    }

    /// Convert an inline link to a reference without altering the label or
    /// destination. Choose an unused reference label in the real document.
    pub fn convert_link_to_reference(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some(object) = object_at(&source, caret, false) else { return false; };
        let raw = &source[object.range.clone()];
        if !raw.starts_with('[') || !raw.ends_with(')') || object.label.start <= object.range.start { return false; }
        let label = &source[object.label.clone()];
        let tail = &source[object.label.end..object.range.end];
        let Some(target) = tail.strip_prefix("](").and_then(|v| v.strip_suffix(')')) else { return false; };
        let parser = Parser::new_ext(&source, crate::markdown::document_options());
        let name = (1..).map(|index| format!("ref-{index}")).find(|id| parser.reference_definitions().get(id).is_none()).unwrap();
        let target = target.to_owned();
        let link = format!("[{label}][{name}]");
        let at = object.range.start;
        let end = source.len();
        let newline = if source.contains("\r\n") { "\r\n" } else { "\n" };
        let mut result = source;
        result.replace_range(object.range, &link);
        if !result.ends_with(newline) { result.push_str(newline); }
        if !result.ends_with(&newline.repeat(2)) { result.push_str(newline); }
        result.push_str(&format!("[{name}]: {target}"));
        result.push_str(newline);
        self.apply_structural_edit(0..end, &result, at + link.len(), "已转换为引用链接", tx);
        true
    }

    pub fn has_inline_object(&self, image: bool) -> bool {
        self.active_object(image).is_some()
    }

    pub fn copy_object_destination(&mut self, image: bool, tx: &mut Tx) {
        if let Some(object) = self.active_object(image) {
            tx.copy(object.destination);
            self.status = "已复制地址".into();
        }
    }

    pub fn unlink(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some(object) = object_at(&source, caret, false) else { return false; };
        let Some(label) = source.get(object.label.clone()) else { return false; };
        if object.label.start < object.range.start || object.label.end > object.range.end || object.label == object.range { return false; }
        let caret = object.range.start + label.len();
        self.apply_structural_edit(object.range, label, caret, "已移除链接，保留文字", tx);
        true
    }

    pub fn open_object_url(&mut self, image: bool, tx: &mut Tx) {
        if let Some(object) = self.active_object(image) {
            let url = object.destination;
            if url.starts_with("https://") || url.starts_with("http://") || url.starts_with("mailto:") {
                self.status = match tx.open_url(&url) {
                    Ok(()) => format!("已打开链接：{url}"),
                    Err(err) => format!("无法打开链接：{err:?}"),
                };
            }
        }
    }

    pub fn object_has_web_url(&self, image: bool) -> bool {
        self.active_object(image).is_some_and(|o| o.destination.starts_with("https://") || o.destination.starts_with("http://") || o.destination.starts_with("mailto:"))
    }

    fn local_image_path_at_caret(&self) -> Option<PathBuf> {
        let (source, caret) = self.structural_source()?;
        let object = object_at(&source, caret, true)?;
        let dest = object.destination;
        if dest.contains("://") || dest.starts_with("data:") || dest.starts_with('#') || dest.is_empty() { return None; }
        let path = Path::new(&dest);
        let resolved = if path.is_absolute() {
            path.to_path_buf()
        } else {
            let doc = self.doc().path.as_deref()?;
            let base = doc_image_root_dir(doc, &source).or_else(|| doc.parent().map(Path::to_path_buf))?;
            base.join(path)
        };
        resolved.is_file().then_some(resolved)
    }

    pub fn can_copy_image(&self) -> bool { self.local_image_path_at_caret().is_some() }

    pub fn copy_image_at_caret(&mut self, tx: &mut Tx) {
        let Some(path) = self.local_image_path_at_caret() else { return; };
        let image = self.image_cache.file(&path, 1200.0, 1.25);
        let _ = image.wait();
        if image.is_ready() {
            tx.copy_image(&image);
            self.status = "已复制图片".into();
        } else {
            self.status = "无法解码图片".into();
        }
    }

    /// Replace the selected image's source using a local picker; preserve
    /// the alt text/title and do not delete or overwrite either image.
    pub fn replace_image_dialog(&mut self, tx: &mut Tx) {
        if self.read_only || !self.has_inline_object(true) { return; }
        let options = FileDialogOptions { title: "替换图片".into(), ..FileDialogOptions::default() }
            .filter("图片", &["png", "jpg", "jpeg", "gif", "webp", "bmp", "svg"]);
        tx.open_file(options, |s: &mut State, result, tx| {
            match result {
                Ok(Some(path)) => { s.replace_image_source(&path, tx); }
                Ok(None) => {}
                Err(error) => s.status = format!("无法打开图片选择器：{error}"),
            }
        });
    }

    pub fn replace_image_source(&mut self, path: &Path, tx: &mut Tx) -> bool {
        if self.read_only || !path.is_file() { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some(object) = object_at(&source, caret, true) else { return false; };
        let Some(doc_path) = self.doc().path.as_deref() else {
            self.status = "请先保存文档".into();
            return false;
        };
        let base = doc_image_root_dir(doc_path, &source).or_else(|| doc_path.parent().map(Path::to_path_buf));
        let Some(base) = base else { return false; };
        let absolute = normalize_path(path);
        let dest = relative_path(&normalize_path(&base), &absolute);
        // Angle syntax covers spaces/parentheses; reject an impossible
        // literal newline or angle bracket instead of producing broken Markdown.
        if dest.contains(['<', '>', '\r', '\n']) { return false; }
        let label = &source[object.label.clone()];
        let raw_title = if object.title.is_empty() { String::new() }
            else { format!(" \"{}\"", object.title.replace('\\', "\\\\").replace('"', r#"\""#)) };
        let replacement = format!("![{label}](<{dest}>{raw_title})");
        if source[object.range.clone()] == replacement { return false; }
        let at = object.range.start;
        self.apply_structural_edit(object.range, &replacement, at + 2, "已替换图片", tx);
        self.refresh_active_images();
        true
    }

    pub fn convert_image_path(&mut self, absolute: bool, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some(path) = self.local_image_path_at_caret() else { return false; };
        if !absolute { return self.replace_image_source(&path, tx); }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some(object) = object_at(&source, caret, true) else { return false; };
        let path = normalize_path(&path).to_string_lossy().replace('\\', "/");
        if path.contains(['<', '>', '\r', '\n']) { return false; }
        let label = &source[object.label.clone()];
        let title = if object.title.is_empty() { String::new() }
            else { format!(" \"{}\"", object.title.replace('\\', "\\\\").replace('"', r#"\""#)) };
        let replacement = format!("![{label}](<{path}>{title})");
        let at = object.range.start;
        if source[object.range.clone()] == replacement { return false; }
        self.apply_structural_edit(object.range, &replacement, at + 2, "已转换为绝对路径", tx);
        self.refresh_active_images();
        true
    }

    pub fn open_image_location_at_caret(&mut self, tx: &mut Tx) {
        if let Some(path) = self.local_image_path_at_caret() {
            if let Some(parent) = path.parent() {
                self.status = match tx.open_path(parent) {
                    Ok(()) => "已打开图片所在文件夹".into(),
                    Err(error) => format!("无法打开图片所在文件夹：{error}"),
                };
            }
        }
    }

    /// Remove the Markdown image reference, never delete its source file.
    pub fn remove_image_reference(&mut self, tx: &mut Tx) -> bool {
        if self.read_only { return false; }
        let Some((source, caret)) = self.structural_source() else { return false; };
        let Some(object) = object_at(&source, caret, true) else { return false; };
        let at = object.range.start;
        self.apply_structural_edit(object.range, "", at, "已移除图片引用", tx);
        true
    }

    pub fn copy_image_path_at_caret(&mut self, tx: &mut Tx) {
        if let Some(path) = self.local_image_path_at_caret() {
            tx.copy(path.to_string_lossy().into_owned());
            self.status = "已复制图片文件路径".into();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn objects_use_parser_offsets_and_resolved_destinations() {
        let source = "[**中文**](https://example.org/a_(b)) and ![alt](<x y.png>)";
        let link = object_at(source, source.find("中文").unwrap(), false).unwrap();
        assert_eq!(link.destination, "https://example.org/a_(b)");
        assert_eq!(&source[link.label], "**中文**");
        let image = object_at(source, source.find("alt").unwrap(), true).unwrap();
        assert_eq!(image.destination, "x y.png");
        assert_eq!(&source[image.label], "alt");
        let code = "`[x](https://example.org)`";
        assert!(object_at(code, 3, false).is_none());
    }

    #[test]
    fn reference_link_and_nested_image_are_resolved() {
        let source = "[中文][ref]\n\n[ref]: https://example.org";
        assert_eq!(object_at(source, 2, false).unwrap().destination, "https://example.org");
        let source = "[![alt](image.png)](https://example.org)";
        assert_eq!(object_at(source, 4, false).unwrap().destination, "https://example.org");
        assert_eq!(object_at(source, 4, true).unwrap().destination, "image.png");
    }
}

#[cfg(test)]
#[test]
fn empty_alt_is_a_valid_image_target() {
    let text = "![](local.png)";
    let image = object_at(text, 2, true).unwrap();
    assert_eq!(&text[image.label], "");
    assert_eq!(image.destination, "local.png");
}

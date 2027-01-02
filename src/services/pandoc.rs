//! Optional Pandoc conversion. Use fixed reader/writer formats and an argument
//! vector, never shell interpolation, remote input, or user-provided filters.
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

#[derive(Clone, Copy)]
pub enum ExportFormat { Plain, Rst, Latex, Docx, Epub }

impl ExportFormat {
    pub fn extension(self) -> &'static str {
        match self { Self::Plain => "txt", Self::Rst => "rst", Self::Latex => "tex", Self::Docx => "docx", Self::Epub => "epub" }
    }
    pub fn writer(self) -> &'static str {
        match self { Self::Plain => "plain", Self::Rst => "rst", Self::Latex => "latex", Self::Docx => "docx", Self::Epub => "epub" }
    }
    pub fn is_binary(self) -> bool { matches!(self, Self::Docx | Self::Epub) }
    pub fn label(self) -> &'static str {
        match self { Self::Plain => "纯文本", Self::Rst => "reStructuredText", Self::Latex => "LaTeX", Self::Docx => "Word (.docx)", Self::Epub => "EPUB" }
    }
}

fn program() -> PathBuf {
    std::env::var_os("TYPORA_RUNE_PANDOC").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("pandoc"))
}

fn convert(input: &[u8], reader: &str, writer: &str) -> Result<String, String> {
    convert_in(input, reader, writer, None)
}

fn convert_in(input: &[u8], reader: &str, writer: &str, media: Option<&Path>) -> Result<String, String> {
    String::from_utf8(convert_bytes(input, reader, writer, media)?).map_err(|err| err.to_string())
}

fn convert_bytes(input: &[u8], reader: &str, writer: &str, media: Option<&Path>) -> Result<Vec<u8>, String> {
    let mut command = Command::new(program());
    command.args(["--sandbox", "--from", reader, "--to", writer]);
    if let Some(dir) = media { command.current_dir(dir).arg("--extract-media=media"); }
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped())
        .spawn().map_err(|err| format!("无法启动 Pandoc，请安装官方 Pandoc：{err}"))?;
    let mut stdin = child.stdin.take().ok_or("无法打开 Pandoc 输入")?;
    // Drain output while sending input; a large document must not deadlock on
    // either bounded pipe.
    let input = input.to_vec();
    let writer_thread = std::thread::spawn(move || stdin.write_all(&input));
    let output = child.wait_with_output().map_err(|err| err.to_string())?;
    let written = writer_thread.join().map_err(|_| "Pandoc 输入线程失败")?;
    if !output.status.success() { return Err(String::from_utf8_lossy(&output.stderr).trim().to_owned()); }
    written.map_err(|err| err.to_string())?;
    Ok(output.stdout)
}

pub fn export_text(source: &str, format: ExportFormat, output: &Path) -> Result<(), String> {
    if format.is_binary() { return Err("二进制导出须使用 HTML 资源转换".into()); }
    let converted = convert(source.as_bytes(), "markdown", format.writer())?;
    std::fs::write(output, converted).map_err(|err| err.to_string())
}


/// Use sanitized, self-contained HTML for binary export so document-local
/// images and rendered math/diagrams travel with the file. Pandoc remains
/// sandboxed; binaries needing external data files must not bypass it.
pub fn export_binary(html: &str, format: ExportFormat, output: &Path) -> Result<(), String> {
    if !format.is_binary() { return Err("不支持的二进制导出格式".into()); }
    let bytes = convert_bytes(html.as_bytes(), "html", format.writer(), None)
        .map_err(|err| format!("{err}。Word/EPUB 导出需要官方内嵌数据版 Pandoc（https://pandoc.org/installing.html）"))?;
    if !bytes.starts_with(b"PK\x03\x04") { return Err("Pandoc 未生成有效文档".into()); }
    // Stage a complete document next to the destination. A failed conversion
    // or write must never truncate a previously saved file.
    let parent = output.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = parent.join(format!(".typora-rune-export-{}-{stamp}-{n}", std::process::id()));
    let mut file = std::fs::OpenOptions::new().create_new(true).write(true).open(&path).map_err(|e| e.to_string())?;
    let written = file.write_all(&bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = written.and_then(|_| std::fs::rename(&path, output));
    if result.is_err() { let _ = std::fs::remove_file(&path); }
    result.map_err(|e| e.to_string())
}

/// Converted Markdown and any embedded files, all prepared before the
/// destination workspace is modified.
pub struct ImportedDocument {
    markdown: String,
    // Each edit references one unique relative media file in the final asset directory.
    media: Vec<(String, Vec<u8>)>,
    edits: Vec<(std::ops::Range<usize>, String)>,
}

impl ImportedDocument {
    pub fn write(self, target: &Path) -> Result<(), String> {
        use std::io::Write;
        let mut markdown = self.markdown;
        let mut assets = None;
        if !self.media.is_empty() {
            let parent = target.parent().ok_or("导入目标缺少父目录")?;
            let stem = target.file_stem().and_then(|v| v.to_str()).unwrap_or("imported");
            let mut i = 1usize;
            let dir = loop {
                let name = if i == 1 { format!("{stem}.assets") } else { format!("{stem}.assets-{i}") };
                match std::fs::create_dir(parent.join(&name)) {
                    Ok(()) => break (name.clone(), parent.join(name)),
                    Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => i += 1,
                    Err(err) => return Err(err.to_string()),
                }
            };
            // Asset directory was allocated exclusively for this import.
            for (name, data) in &self.media {
                if let Err(err) = std::fs::write(dir.1.join(name), data) {
                    let _ = std::fs::remove_dir_all(&dir.1);
                    return Err(err.to_string());
                }
            }
            for (range, file) in self.edits.iter().rev() {
                let dest = format!("{}/{}", dir.0, file);
                markdown.replace_range(range.clone(), &format!("<{dest}>"));
            }
            assets = Some(dir.1);
        }
        let result = (|| -> std::io::Result<()> {
            let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(target)?;
            if let Err(err) = file.write_all(markdown.as_bytes()) {
                drop(file);
                let _ = std::fs::remove_file(target);
                return Err(err);
            }
            Ok(())
        })();
        if let Err(err) = result {
            if let Some(dir) = assets { let _ = std::fs::remove_dir_all(dir); }
            return Err(err.to_string());
        }
        Ok(())
    }
}

struct ImportTemp(PathBuf);
impl ImportTemp {
    fn new() -> Result<Self, String> {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("typora-rune-import-{}-{stamp}-{n}", std::process::id()));
        std::fs::create_dir(&path).map_err(|err| err.to_string())?;
        Ok(Self(path))
    }
}
impl Drop for ImportTemp { fn drop(&mut self) { let _ = std::fs::remove_dir_all(&self.0); } }

pub fn import_text(source: &Path) -> Result<ImportedDocument, String> {
    use rune_markdown::{Event, Parser, Tag};
    let reader = match source.extension().and_then(|v| v.to_str()).map(str::to_ascii_lowercase).as_deref() {
        Some("docx") => "docx",
        Some("rst") => "rst",
        Some("tex") => "latex",
        Some("html" | "htm") => "html",
        _ => return Err("不支持的导入格式".into()),
    };
    let bytes = std::fs::read(source).map_err(|err| err.to_string())?;
    let temp = (reader == "docx").then(ImportTemp::new).transpose()?;
    let markdown = convert_in(&bytes, reader, "markdown", temp.as_ref().map(|dir| dir.0.as_path()))?;
    let mut result = ImportedDocument { markdown, media: Vec::new(), edits: Vec::new() };
    let Some(temp) = temp else { return Ok(result); };
    let media_root = temp.0.join("media");
    if !media_root.exists() { return Ok(result); }
    let root = media_root.canonicalize().map_err(|err| err.to_string())?;
    let mut files = std::collections::BTreeMap::<PathBuf, String>::new();
    for (event, range) in Parser::new_ext(&result.markdown, crate::markdown::document_options()).into_offset_iter() {
        let Event::Start(Tag::Image { dest_url, .. }) = event else { continue; };
        if !dest_url.starts_with("media/") { continue; }
        let resolved = temp.0.join(dest_url.as_ref()).canonicalize().map_err(|_| "Word 嵌入图片提取失败")?;
        if !resolved.starts_with(&root) || !resolved.is_file() { return Err("Word 嵌入图片路径无效".into()); }
        let name = if let Some(name) = files.get(&resolved) { name.clone() } else {
            let ext = resolved.extension().and_then(|v| v.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "tif" | "tiff" | "emf" | "wmf") { return Err("Word 包含无法识别的嵌入图片格式".into()); }
            let name = format!("image-{}.{}", files.len() + 1, ext);
            let size = std::fs::metadata(&resolved).map_err(|err| err.to_string())?.len();
            let existing: usize = result.media.iter().map(|(_, data)| data.len()).sum();
            if size > 64 * 1024 * 1024 || existing as u64 + size > 256 * 1024 * 1024 { return Err("Word 嵌入图片超过导入大小限制".into()); }
            let data = std::fs::read(&resolved).map_err(|err| err.to_string())?;
            files.insert(resolved, name.clone());
            result.media.push((name.clone(), data));
            name
        };
        let raw = &result.markdown[range.clone()];
        // Pandoc emits inline image destinations. Replace only the parsed
        // destination, preserving the original alt/title/attribute text.
        let Some((label_end, _)) = raw.split_once("](") else { return Err("无法定位 Word 图片引用".into()); };
        let from = label_end.len() + 2;
        let Some(relative) = raw[from..].find(dest_url.as_ref()) else { return Err("无法定位 Word 图片引用".into()); };
        let at = from + relative;
        result.edits.push((range.start + at..range.start + at + dest_url.len(), name));
    }
    result.edits.sort_by_key(|(range, _)| range.start);
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn actual_pandoc_round_trip_unicode_text_formats() {
        if Command::new(program()).arg("--version").output().is_err() { return; }
        let source = "# 中文标题\n\n**内容**\n";
        let rst = convert(source.as_bytes(), "markdown", "rst").unwrap();
        assert!(rst.contains("中文标题"));
        assert!(rst.contains("**内容**"));
        let back = convert(rst.as_bytes(), "rst", "markdown").unwrap();
        assert!(back.contains("# 中文标题"));
        assert!(back.contains("**内容**"));
    }
}

#[cfg(test)]
#[test]
fn word_import_extracts_embedded_image_and_never_overwrites_existing_assets() {
    if Command::new(program()).arg("--version").output().is_err() { return; }
    let temp = ImportTemp::new().unwrap();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/assets/river-at-dawn.png");
    let source = temp.0.join("word.docx");
    let md = temp.0.join("source.md");
    std::fs::write(&md, format!("# 中文\n\n![替代文字](<{}>)\n", fixture.display())).unwrap();
    // Generate a controlled fixture using only a local project image.
    assert!(Command::new(program()).args(["-f", "markdown", "-t", "docx", "-o"]).arg(&source).arg(&md).status().unwrap().success());
    let target = temp.0.join("word.md");
    std::fs::create_dir(temp.0.join("word.assets")).unwrap();
    std::fs::write(temp.0.join("word.assets/keep.txt"), "keep").unwrap();
    import_text(&source).unwrap().write(&target).unwrap();
    let body = std::fs::read_to_string(&target).unwrap();
    assert!(body.contains("![替代文字](<word.assets-2/image-1.png>)"), "{body}");
    assert_eq!(std::fs::read(temp.0.join("word.assets-2/image-1.png")).unwrap(), std::fs::read(&fixture).unwrap());
    assert_eq!(std::fs::read_to_string(temp.0.join("word.assets/keep.txt")).unwrap(), "keep");
    assert!(import_text(&source).unwrap().write(&target).is_err());
    assert_eq!(std::fs::read_to_string(&target).unwrap(), body);
    assert!(!temp.0.join("word.assets-3").exists());
}

#[cfg(test)]
#[test]
fn sandboxed_binary_export_round_trips_content_and_images_or_preserves_destination() {
    if Command::new(program()).arg("--version").output().is_err() { return; }
    let temp = ImportTemp::new().unwrap();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures");
    let source = "# 中文标题\n\n**正文**\n\n![图片](assets/river-at-dawn.png)";
    let html = crate::services::export::markdown_to_html(source, Some(&fixtures), false, Some("测试"));
    for format in [ExportFormat::Docx, ExportFormat::Epub] {
        let path = temp.0.join(format!("output.{}", format.extension()));
        std::fs::write(&path, "existing").unwrap();
        match export_binary(&html, format, &path) {
            Ok(()) => {
                let bytes = std::fs::read(&path).unwrap();
                assert!(bytes.starts_with(b"PK\x03\x04"));
                let back = convert(&bytes, format.writer(), "markdown").unwrap();
                assert!(back.contains("中文标题") && back.contains("**正文**") && back.contains("图片"), "{back}");
                assert!(back.contains(".png"), "{back}");
            }
            Err(err) => {
                // Debian's unbundled Pandoc fails under --sandbox. Only that
                // specific known configuration is acceptable as a negative test.
                assert!(err.contains("Could not find data file"), "{err}");
                assert_eq!(std::fs::read(&path).unwrap(), b"existing");
                if std::env::var_os("TYPORA_RUNE_REQUIRE_BINARY_EXPORT").is_some() { panic!("{err}"); }
            }
        }
    }
    assert_eq!(std::fs::read_dir(&temp.0).unwrap().count(), 2);
}

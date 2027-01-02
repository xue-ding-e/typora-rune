use super::*;
// Formatting and Markdown regression cases below deliberately use named fixtures.
use super::example_session as init;
use rune::Mark;

#[test]
fn word_count_handles_cjk_and_latin_runs() {
    assert_eq!(word_count("Typora Rune"), 2);
    assert_eq!(word_count("所见即所得"), 5);
    assert_eq!(word_count("Hello, 世界! 42"), 4);
    assert_eq!(word_count("   "), 0);
}

#[test]
fn sidebar_overscroll_opens_find_only_when_sidebar_is_at_the_top() {
    let mut state = init();
    state.sidebar_scroll_y = -1.0;
    assert!(state.should_open_find_on_sidebar_overscroll(24.0));
    assert!(!state.should_open_find_on_sidebar_overscroll(-24.0));

    state.sidebar_scroll_y = 1.0;
    assert!(!state.should_open_find_on_sidebar_overscroll(24.0));
    state.sidebar_scroll_y = 0.0;
    state.find_bar_open = true;
    assert!(!state.should_open_find_on_sidebar_overscroll(24.0));

    state.find_bar_open = false;
    state.view_mode = ViewMode::Source;
    assert!(!state.should_open_find_on_sidebar_overscroll(24.0));
}

#[test]
fn blocking_overlays_own_input_while_find_panel_does_not() {
    let mut state = init();
    assert!(!state.has_blocking_overlay());
    state.rename_dialog = Some(RenameState {
        doc_id: 1,
        name: TextEdit::new("notes.md"),
        error: None,
    });
    assert!(state.has_blocking_overlay());
    state.rename_dialog = None;
    state.find_open = true;
    state.find_bar_open = true;
    assert!(!state.has_blocking_overlay());
}

#[test]
fn outline_lists_markdown_headings_but_not_code_fences() {
    let state = init();
    let titles: Vec<(u8, String)> = state
        .outline()
        .into_iter()
        .map(|e| (e.level, e.title))
        .collect();
    assert_eq!(
        titles,
        vec![
            (1, "Typora Rune".to_string()),
            (2, "功能清单".to_string()),
            (2, "代码示例".to_string()),
            (2, "表格".to_string()),
        ]
    );
}

#[test]
fn task_toggle_rewrites_only_the_marker_byte() {
    let mut state = init();
    let before = state.doc().text.text.clone();
    let offset = before.find("[ ]").expect("an open task marker");
    state.toggle_task(offset, true);
    let after = state.doc().text.text.clone();
    assert_eq!(&after[offset..offset + 3], "[x]");
    assert_eq!(before[..offset], after[..offset]);
    assert_eq!(before[offset + 3..], after[offset + 3..]);
    assert!(state.doc().dirty);
    let mut tx = Tx::default();
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, before);
    assert!(state.redo(&mut tx));
    assert_eq!(state.doc().text.text, after);
}

#[test]
fn task_toggle_maps_block_offsets_and_ignores_invalid_utf8_offsets() {
    let mut state = init();
    let before = state.doc().text.text.clone();
    let absolute = before.find("[ ]").expect("an open task marker");
    let blocks = state.blocks();
    let (block_index, block) = blocks
        .iter()
        .enumerate()
        .find(|(_, range)| before[range.start..range.end].contains("[ ]"))
        .expect("task block");
    let relative = absolute - block.start;
    state.toggle_task_from_source(&format!("b{block_index}"), relative, true);
    assert_eq!(&state.doc().text.text[absolute..absolute + 3], "[x]");

    let mut safe = init();
    let untouched = safe.doc().text.text.clone();
    let cjk = untouched.find("一个").expect("CJK text");
    safe.toggle_task(cjk + 1, true);
    assert_eq!(safe.doc().text.text, untouched);
}

#[test]
fn every_builtin_document_loads() {
    let state = init();
    assert_eq!(state.docs.len(), 4);
    assert_eq!(state.doc().title, "welcome.md");
    assert!(!state.doc().text.text.is_empty());
    assert!(
        state
            .docs
            .iter()
            .all(|doc| !doc.text.text.trim().is_empty())
    );
}

#[test]
fn outline_entries_carry_source_offsets_for_scroll_keys() {
    let state = init();
    let entries = state.outline();
    let text = &state.doc().text.text;
    assert_eq!(&text[entries[0].offset..], text);
    for entry in &entries {
        let line = text[entry.offset..].lines().next().unwrap_or("");
        assert!(
            line.trim_start().starts_with('#'),
            "offset points at heading line: {line}"
        );
        assert!(line.contains(&entry.title), "title is on that line");
    }
}

#[test]
fn bold_wraps_and_unwraps_a_selection() {
    let mut state = init();
    let original = state.doc().text.text.clone();
    let start = original.find("写作").expect("welcome text");
    let end = start + "写作".len();
    state.select(start, end);
    assert!(state.wrap_selection("**", "**", "粗体文字", true));
    assert!(state.doc().text.text[start..end + 4].starts_with("**写作**"));
    assert_eq!(state.doc().text.anchor, start + 2);
    assert_eq!(state.doc().text.focus, end + 2);
    assert!(state.wrap_selection("**", "**", "粗体文字", true));
    assert_eq!(state.doc().text.text, original);
}

#[test]
fn bold_without_selection_inserts_empty_markers_without_placeholder_text() {
    let mut state = init();
    state.select(0, 0);
    assert!(state.wrap_selection("**", "**", "粗体文字", true));
    let text = &state.doc().text.text;
    assert!(text.starts_with("****# Typora Rune"));
    assert!(!text.contains("粗体文字"));
    let anchor = state.doc().text.anchor;
    let focus = state.doc().text.focus;
    assert_eq!(anchor, focus, "caret sits between the inserted markers");
    assert_eq!(anchor, 2);
}

#[test]
fn heading_command_sets_level_and_toggles_back_to_paragraph() {
    let mut state = init();
    state.select(0, 0);
    assert!(state.apply_heading(2));
    assert!(state.doc().text.text.starts_with("## Typora Rune"));
    assert!(state.apply_heading(2));
    assert!(state.doc().text.text.starts_with("Typora Rune"));
    assert!(state.apply_heading(3));
    assert!(state.doc().text.text.starts_with("### Typora Rune"));
}

#[test]
fn line_prefix_covers_every_selected_line_and_toggles_off() {
    let mut state = init();
    let id = state.next_id;
    state.next_id += 1;
    state
        .docs
        .push(Doc::new(id, "scratch.md", None, "alpha\nbeta\ngamma"));
    state.active = state.docs.len() - 1;
    state.select(0, "alpha\nbeta".len());
    assert!(state.toggle_line_prefix("> "));
    assert_eq!(state.doc().text.text, "> alpha\n> beta\ngamma");
    let id = state.next_id;
    state.next_id += 1;
    state
        .docs
        .push(Doc::new(id, "quoted.md", None, "> alpha\n> beta"));
    state.active = state.docs.len() - 1;
    state.select(0, state.doc().text.text.len());
    assert!(state.toggle_line_prefix("> "));
    assert_eq!(state.doc().text.text, "alpha\nbeta");
}

#[test]
fn link_command_wraps_selection_and_selects_the_url() {
    let mut state = init();
    let original = state.doc().text.text.clone();
    let start = original.find("写作").unwrap();
    let end = start + "写作".len();
    state.select(start, end);
    assert!(state.insert_link());
    let text = &state.doc().text.text;
    assert!(text[start..].starts_with("[写作](https://)"));
    let anchor = state.doc().text.anchor;
    let focus = state.doc().text.focus;
    assert_eq!(&text[anchor..focus], "https://");
}

#[test]
fn markdown_blocks_cover_welcome_document_in_order() {
    let state = init();
    let text = &state.doc().text.text;
    let blocks = markdown_blocks(text);
    let kinds: Vec<BlockKind> = blocks
        .iter()
        .map(|r| block_kind(&text[r.clone()]))
        .collect();
    assert_eq!(
        kinds,
        vec![
            BlockKind::Heading(1),
            BlockKind::Quote,
            BlockKind::Heading(2),
            BlockKind::List,
            BlockKind::Heading(2),
            BlockKind::Fence,
            BlockKind::Heading(2),
            BlockKind::Table,
            BlockKind::Quote,
            BlockKind::Rule,
            BlockKind::Paragraph,
        ]
    );
    assert!(blocks.windows(2).all(|w| w[0].end < w[1].start));
    for range in &blocks {
        let slice = &text[range.clone()];
        assert_eq!(
            slice.trim(),
            slice,
            "block excludes surrounding blank lines"
        );
        assert!(!slice.is_empty());
    }
    assert!(text[blocks[5].clone()].starts_with("```rust"));
    assert_eq!(blocks[5].end, text.find("```\n\n## 表格").unwrap() + 3);
    assert_eq!(
        &text[blocks[7].clone()],
        "| 功能 | 状态 | 说明 |\n| --- | :---: | --- |\n| 文件树 | 完成 | 左侧边栏 |\n| 大纲 | 完成 | 自动提取标题 |\n| 源码模式 | 完成 | Ctrl+/ |"
    );
}

#[test]
fn block_edit_commits_changes_back_and_maps_selection() {
    let mut state = init();
    let original = state.doc().text.text.clone();
    assert!(state.begin_block(3));
    assert_eq!(state.editing_block, Some(3));
    let range = state.block_range.clone().unwrap();
    assert!(state.block_edit.text.starts_with("- **实时预览**"));
    state.block_edit.text.push_str(" TEST");
    let new_len = state.block_edit.text.len();
    state.block_edit.anchor = new_len - 5;
    state.block_edit.focus = new_len;
    assert!(state.commit_block());
    assert_eq!(state.editing_block, None);
    assert_eq!(state.block_range, None);
    let doc = &state.doc();
    assert!(doc.text.text.contains("- [x] 支持任务列表\n- [ ] 试试导出 PDF / HTML\n- 支持 *斜体*、**粗体**、~~删除线~~ 与 `行内代码` TEST"));
    assert!(doc.dirty);
    assert_eq!(
        &doc.text.text[range.start + new_len - 5..range.start + new_len],
        " TEST"
    );
    assert_eq!(doc.text.anchor, range.start + new_len - 5);
    assert_eq!(doc.text.focus, range.start + new_len);
    assert_ne!(doc.text.text, original);
    assert!(!state.commit_block(), "second commit is a no-op");
}

#[test]
fn block_cancel_discards_uncommitted_edits() {
    let mut state = init();
    let original = state.doc().text.text.clone();
    assert!(state.begin_block(1));
    state.block_edit.text.push_str(" SHOULD_NOT_STAY");
    state.cancel_block();
    assert_eq!(state.doc().text.text, original);
    assert!(!state.doc().dirty);
    assert_eq!(state.editing_block, None);
    assert!(state.block_visual.text.is_empty());
}

#[test]
fn block_parser_handles_setext_and_loose_document_spacing() {
    let src = "Title\n=====\n\nParagraph one\ncontinues\n\n> quote\n\n1. one\n2. two\n\n```md\n# not a heading\n```";
    let blocks = markdown_blocks(src);
    let kinds: Vec<BlockKind> = blocks.iter().map(|r| block_kind(&src[r.clone()])).collect();
    assert_eq!(
        kinds,
        vec![
            BlockKind::Heading(1),
            BlockKind::Paragraph,
            BlockKind::Quote,
            BlockKind::List,
            BlockKind::Fence,
        ]
    );
    assert_eq!(&src[blocks[0].clone()], "Title\n=====");
    assert_eq!(&src[blocks[1].clone()], "Paragraph one\ncontinues");
    assert_eq!(&src[blocks[4].clone()], "```md\n# not a heading\n```");
}

#[test]
fn block_parser_preserves_long_fences_and_rejects_invalid_openers() {
    for (opening, short, closing) in [("````md", "```", "`````"), ("~~~~md", "~~~", "~~~~")] {
        let fence = format!("{opening}\n{short}\n# literal heading\n{closing}");
        let source = format!("{fence}\n\n# real heading");
        let blocks = markdown_blocks(&source);
        assert_eq!(blocks.len(), 2);
        assert_eq!(&source[blocks[0].clone()], fence);
        assert_eq!(&source[blocks[1].clone()], "# real heading");
        assert_eq!(block_kind(&source[blocks[0].clone()]), BlockKind::Fence);
    }
    let invalid = "```bad`info\n# real heading";
    let blocks = markdown_blocks(invalid);
    assert_eq!(blocks.len(), 2);
    assert_eq!(block_kind(&invalid[blocks[0].clone()]), BlockKind::Paragraph);
}

#[test]
fn block_parser_keeps_loose_lists_and_indented_code_whole() {
    let src = "- first\n\n  continued\n\n- second\n\n    child code\n\n# heading\n\n    # literal\n\n    second code\n\nTail";
    let blocks = markdown_blocks(src);
    let parts: Vec<_> = blocks.iter().map(|r| &src[r.clone()]).collect();
    assert_eq!(parts, vec!["- first\n\n  continued\n\n- second\n\n    child code", "# heading", "    # literal\n\n    second code", "Tail"]);
    assert_eq!(block_kind(parts[2]), BlockKind::Fence);
    let source = "> quote\nlazy continuation\n\nA | B\n--- | ---\n1 | 2\n\nTail";
    let parts: Vec<_> = markdown_blocks(source).into_iter().map(|r| &source[r]).collect();
    assert_eq!(parts, vec!["> quote\nlazy continuation", "A | B\n--- | ---\n1 | 2", "Tail"]);
    assert_eq!(block_kind(parts[1]), BlockKind::Table);
}

#[test]
fn sidebar_width_has_a_default_and_clamps_drag() {
    let mut state = init();
    assert_eq!(state.sidebar_width, 272.0);
    state.set_sidebar_width(100.0);
    assert_eq!(state.sidebar_width, 180.0);
    state.set_sidebar_width(999.0);
    assert_eq!(state.sidebar_width, 420.0);
    state.set_sidebar_width(333.0);
    assert_eq!(state.sidebar_width, 333.0);
}

#[test]
fn find_matches_rendered_text_with_case_modes() {
    let mut state = init();
    assert!(state.find_matches().is_empty(), "bar closed => no matches");
    state.find_bar_open = true;
    state.find_query = TextEdit::new("typora");
    assert_eq!(
        state.find_matches().len(),
        3,
        "heading, code string and footer"
    );
    state.find_case_sensitive = true;
    assert_eq!(
        state.find_matches().len(),
        0,
        "the query is case-sensitive"
    );
    state.find_query = TextEdit::new("Typora");
    assert_eq!(state.find_matches().len(), 3);
    let groups = state.find_matches();
    let text = &state.doc().text.text;
    assert_eq!(&text[groups[0][0].clone()], "Typora");
    assert_eq!(&text[groups[1][0].clone()], "Typora");
    assert_eq!(&text[groups[2][0].clone()], "Typora");
    state.find_query = TextEdit::new("不存在的词");
    assert!(state.find_matches().is_empty());
}

#[test]
fn next_and_previous_match_wrap_and_report_progress() {
    let mut state = init();
    let mut tx = Tx::default();
    state.open_find(&mut tx, false);
    state.find_query = TextEdit::new("Typora");
    state.find_query_changed();
    assert!(state.status.contains("共 3 处匹配"));
    state.next_match(true, &mut tx);
    assert_eq!(state.find_index, 0);
    assert!(state.status.contains("第 1/3 处匹配"));
    state.next_match(true, &mut tx);
    assert_eq!(state.find_index, 1);
    assert!(state.status.contains("第 2/3 处匹配"));
    state.next_match(true, &mut tx);
    assert_eq!(state.find_index, 2);
    state.next_match(true, &mut tx);
    assert_eq!(state.find_index, 0, "wraps forward");
    state.next_match(false, &mut tx);
    assert_eq!(state.find_index, 2, "wraps backward");
    state.find_query = TextEdit::new("zz-not-found");
    state.find_query_changed();
    state.next_match(true, &mut tx);
    assert_eq!(state.find_index, 0);
    assert!(state.status.contains("没有匹配"));
}

#[test]
fn replace_current_then_replace_all_updates_document() {
    let mut state = init();
    let mut tx = Tx::default();
    state.open_find(&mut tx, true);
    state.find_query = TextEdit::new("Typora");
    state.replace_query = TextEdit::new("Rune");
    state.find_query_changed();
    state.replace_current(&mut tx);
    assert!(state.doc().text.text.starts_with("# Rune Rune"));
    assert!(state.doc().dirty);
    assert!(state.status.contains("已替换 1 处"));
    assert!(state.status.contains("剩余 2 处"));
    assert_eq!(state.find_matches().len(), 2);
    let replaced = state.replace_all(&mut tx);
    assert_eq!(replaced, 2);
    let text = &state.doc().text.text;
    assert!(!text.contains("Typora"));
    assert!(text.contains("Hello, Rune Rune!"));
    assert!(text.contains("[Rune Rune 项目主页](https://github.com/xue-ding-e/typora-rune)"));
    assert!(state.status.contains("已全部替换 2 处"));
    assert!(state.find_matches().is_empty());
}

#[test]
fn replace_all_on_fresh_document_replaces_three_occurrences() {
    let mut state = init();
    let mut tx = Tx::default();
    state.open_find(&mut tx, true);
    state.find_query = TextEdit::new("Typora");
    state.replace_query = TextEdit::new("Rune");
    state.find_query_changed();
    assert_eq!(state.replace_all(&mut tx), 3);
    let text = &state.doc().text.text;
    assert!(text.starts_with("# Rune Rune"));
    assert!(text.contains("[Rune Rune 项目主页](https://github.com/xue-ding-e/typora-rune)"));
    assert!(state.doc().dirty);
}

#[test]
fn image_sources_finds_local_markdown_images_and_skips_remote() {
    let text = "![A](assets/a.png) and ![B](<assets/b c.png> \"title\")\n![remote](https://example.com/x.png)\n![again](assets/a.png)";
    assert_eq!(
        image_sources(text),
        vec!["assets/a.png".to_string(), "assets/b c.png".to_string()]
    );
    assert!(image_sources("no images here").is_empty());
}

#[test]
fn builtin_math_document_loads_its_local_banner_image() {
    let state = init();
    let image = state
        .images
        .get("assets/river-at-dawn.png")
        .expect("banner registered from fixtures/diagrams-and-math.md");
    assert!(image.is_ready());
    assert!(image.error().is_none());
    let [width, height] = image.size().unwrap();
    assert!(width > 0 && width == 3 * height);
}

#[test]
fn preferences_roundtrip_theme_sidebar_and_active_document() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("typora-rune-prefs-{}-{nonce}", std::process::id()));
    let mut state = init();
    state.set_theme(theme::ThemeName::Pearl);
    state.sidebar_open = false;
    state.set_sidebar_width(392.0);
    state.sidebar_tab = SidebarTab::Outline;
    state.active = 3;
    state.window_placement = Some(rune::WindowPlacement {
        position: (100, 120),
        content_size: (1400, 900),
        scale: 1.25,
        maximized: false,
        full_screen: false,
        ..rune::WindowPlacement::default()
    });
    state.workspace_dir = Some(PathBuf::from("D:/notes/workspace"));
    save_prefs_to(&dir, &state).expect("save prefs");
    let written = std::fs::read_to_string(prefs_file(&dir)).expect("prefs file");
    assert!(written.contains("theme=pearl"));
    assert!(written.contains("sidebar_open=false"));
    assert!(written.contains("sidebar_width=392.0"));
    assert!(written.contains("sidebar_tab=outline"));
    assert!(written.contains("active_title=diagrams-and-math.md"));
    assert!(written.contains("window=100,120,1400,900,1.250,false,false"));
    assert!(written.contains("workspace=D:/notes/workspace"));
    let prefs = load_prefs_from(&dir).expect("load prefs");
    assert_eq!(prefs.theme_name, theme::ThemeName::Pearl);
    assert!(!prefs.sidebar_open);
    assert_eq!(prefs.sidebar_width, 392.0);
    assert_eq!(prefs.sidebar_tab, SidebarTab::Outline);
    assert_eq!(prefs.active_title.as_deref(), Some("diagrams-and-math.md"));
    let saved_window = prefs.window.expect("window placement");
    assert_eq!(saved_window.position, (100, 120));
    assert_eq!(saved_window.content_size, (1400, 900));
    assert_eq!(saved_window.scale, 1.25);
    assert!(!saved_window.maximized);
    assert_eq!(
        prefs.workspace.as_deref(),
        Some(Path::new("D:/notes/workspace"))
    );
    let mut restored = init();
    restored.apply_prefs(prefs);
    assert!(!restored.palette().dark);
    assert!(!restored.sidebar_open);
    assert_eq!(restored.sidebar_width, 392.0);
    assert_eq!(restored.sidebar_tab, SidebarTab::Outline);
    assert_eq!(restored.active, 3);
    assert_eq!(restored.doc().title, "diagrams-and-math.md");
    assert_eq!(
        restored.window_placement.map(|w| w.content_size),
        Some((1400, 900))
    );
    assert_eq!(
        restored.workspace_dir.as_deref(),
        Some(Path::new("D:/notes/workspace"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn prefs_parser_clamps_width_and_defaults_on_garbage() {
    let prefs = parse_prefs(
        "theme=night\nsidebar_width=9999\nsidebar_tab=outline\nactive_title=missing.md\n",
    );
    assert_eq!(prefs.sidebar_width, 420.0);
    assert_eq!(prefs.sidebar_tab, SidebarTab::Outline);
    assert_eq!(prefs.theme_name, theme::ThemeName::Night);
    let defaults = parse_prefs("not a prefs file\nsidebar_width=NaN\n");
    assert_eq!(defaults, StoredPrefs::default());
    let mut state = init();
    state.apply_prefs(prefs);
    assert_eq!(
        state.active, 0,
        "unknown title falls back to the first document"
    );
}

#[test]
fn exporting_current_document_writes_standalone_html_without_dirtying() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let path = std::env::temp_dir().join(format!(
        "typora-rune-export-{}-{nonce}.html",
        std::process::id()
    ));
    let mut state = init();
    state.active = 3;
    state.export_html_to(&path).expect("export active document");
    let html = std::fs::read_to_string(&path).expect("exported file");
    assert!(html.starts_with("<!doctype html>"));
    assert!(html.contains("<title>图表与数学公式</title>"));
    assert!(html.contains("<img src=\"data:image/png;base64,"));
    assert!(html.contains("Exported from Typora Rune"));
    assert!(
        !state.doc().dirty,
        "exporting must not mark the document dirty"
    );
    assert!(state.status.contains("已导出 HTML"));
    assert_eq!(state.recent_exports.len(), 1);
    assert!(state.recent_exports[0].ends_with(path.file_name().unwrap()));
    let mut tx = Tx::default();
    state.open_recent_export(&path, &mut tx);
    assert!(state.status.contains("已打开导出文件"));
    let _ = std::fs::remove_file(&path);
    state.open_recent_export(&path, &mut tx);
    assert!(state.recent_exports.is_empty());
    assert!(state.status.contains("已不存在"));
    state.recent_exports.push(path.with_extension("pdf"));
    state.clear_recent_exports();
    assert!(state.recent_exports.is_empty());
    assert!(state.status.contains("已清除最近导出"));
}

#[test]
fn autosaved_drafts_restore_dirty_builtin_and_external_documents() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("typora-rune-drafts-{}-{nonce}", std::process::id()));
    let mut state = init();
    state
        .doc_mut()
        .text
        .text
        .push_str("\n\nDRAFT-MARKER for builtin");
    state.doc_mut().dirty = true;
    save_draft_to(&dir, state.doc()).expect("save built-in draft");
    assert!(draft_paths(&dir, 1).0.is_file());
    assert!(draft_paths(&dir, 1).1.is_file());
    let meta = std::fs::read_to_string(draft_paths(&dir, 1).1).unwrap();
    assert!(meta.starts_with("welcome.md\n"));

    let external_id = state.next_id;
    let mut external = Doc::new(
        external_id,
        "notes.md",
        Some(PathBuf::from("D:/notes/notes.md")),
        "# Notes\n\nunsaved external text",
    );
    external.dirty = true;
    save_draft_to(&dir, &external).expect("save external draft");

    let mut restored = init();
    assert_eq!(restored.restore_drafts(&dir), 2);
    let welcome = restored.docs.iter().find(|d| d.id == 1).unwrap();
    assert!(welcome.text.text.contains("DRAFT-MARKER for builtin"));
    assert!(welcome.dirty, "restored built-in is marked dirty");
    let notes = restored
        .docs
        .iter()
        .find(|d| d.title == "notes.md")
        .expect("external draft appended");
    assert_eq!(notes.text.text, "# Notes\n\nunsaved external text");
    assert_eq!(notes.path.as_deref(), Some(Path::new("D:/notes/notes.md")));
    assert!(notes.dirty);
    assert_eq!(restored.next_id, external_id + 1);
    assert_eq!(
        restored.doc().title,
        "notes.md",
        "newest restored draft becomes active"
    );

    clear_draft_in(&dir, 1);
    assert!(!draft_paths(&dir, 1).0.exists());
    assert!(!draft_paths(&dir, 1).1.exists());
    let remaining = load_drafts_from(&dir);
    assert_eq!(remaining.len(), 1);
    assert_eq!(remaining[0].title, "notes.md");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn open_folder_loads_markdown_recursively_and_skips_non_markdown() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("typora-rune-folder-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(dir.join("notes")).unwrap();
    std::fs::create_dir_all(dir.join("empty-sub")).unwrap();
    std::fs::write(dir.join("a.md"), "# A\n\nalpha body").unwrap();
    std::fs::write(dir.join("b.markdown"), "# B\n\nbeta body").unwrap();
    std::fs::write(dir.join("notes/c.md"), "# C\n\ngamma body").unwrap();
    std::fs::write(dir.join("ignore.txt"), "not markdown extension").unwrap();
    std::fs::write(dir.join("notes/pixel.png"), [0u8, 1, 2, 3]).unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_folder(dir.clone(), &mut tx);
    assert_eq!(
        state
            .docs
            .iter()
            .map(|d| d.title.as_str())
            .collect::<Vec<_>>(),
        vec!["a.md", "b.markdown", "notes/c.md"]
    );
    assert_eq!(state.docs[0].text.text, "# A\n\nalpha body");
    assert_eq!(state.docs[2].text.text, "# C\n\ngamma body");
    assert!(state.docs.iter().all(|d| !d.dirty && d.path.is_some()));
    assert_eq!(state.active, 0);
    assert_eq!(state.doc().title, "a.md");
    assert_eq!(
        state
            .workspace_dir
            .as_deref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str()),
        dir.file_name().and_then(|n| n.to_str())
    );
    assert_eq!(
        state.workspace_name,
        dir.file_name().unwrap().to_string_lossy()
    );
    assert!(state.status.contains("3 个 Markdown 文件"));

    // An invalid directory reports the miss without discarding the working set.
    state.open_folder(dir.join("missing"), &mut tx);
    assert_eq!(state.docs.len(), 3);
    assert!(state.status.contains("无法打开文件夹"));
    state.toggle_folder_group("notes");
    assert!(state.collapsed_groups.iter().any(|g| g == "notes"));
    state.toggle_folder_group("notes");
    assert!(state.collapsed_groups.is_empty());
    state.close_folder_workspace(&mut tx);
    assert!(state.workspace_dir.is_none());
    assert!(state.workspace_name.is_empty());
    assert!(!state.root_collapsed);
    state.toggle_root_collapsed();
    assert!(state.root_collapsed);
    state.toggle_root_collapsed();
    assert!(!state.root_collapsed);
    assert!(state.is_pristine_session());
    assert_eq!(state.doc().title, "未命名");
    assert_eq!(state.next_id, state.doc().id + 1);
    assert!(!state.undo(&mut tx));
    assert!(state.status.contains("已关闭文件夹工作区"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inline_format_commands_stay_inside_active_block_editor() {
    let mut state = init();
    let mut tx = Tx::default();
    // Block 10 of the welcome document is a plain paragraph.
    assert!(state.begin_block(10));
    state.block_edit.text = "支持任务列表".into();
    state.block_edit.anchor = 0;
    state.block_edit.focus = state.block_edit.text.len();
    assert!(state.apply_format(FormatAction::Bold, &mut tx));
    assert_eq!(state.block_edit.text, "**支持任务列表**");
    assert_eq!(
        state.editing_block,
        Some(10),
        "still editing the block in place"
    );
    assert_eq!(state.view_mode, ViewMode::Live);
    assert!(state.status.contains("块内格式"));
    assert!(!state.doc().dirty, "document not touched until commit");
    assert!(!state.doc().text.text.contains("**支持任务列表**"));
    // Running the same command on the wrapped selection toggles it off.
    assert!(state.apply_format(FormatAction::Bold, &mut tx));
    assert_eq!(state.block_edit.text, "支持任务列表");
    // A different inline command wraps the still-selected text.
    assert!(state.apply_format(FormatAction::Italic, &mut tx));
    assert_eq!(state.block_edit.text, "*支持任务列表*");
    state.finish_block(&mut tx);
    assert!(state.editing_block.is_none());
    assert!(state.doc().dirty);
    assert!(state.doc().text.text.contains("*支持任务列表*"));
}

#[test]
fn block_inline_format_toggles_an_existing_span_at_caret() {
    let mut state = init();
    let mut tx = Tx::default();
    assert!(state.begin_block(10));
    state.block_edit.text = "**支持任务列表** 继续".into();
    state.block_edit.anchor = 5;
    state.block_edit.focus = 5;
    assert!(state.apply_format(FormatAction::Bold, &mut tx));
    assert_eq!(state.block_edit.text, "支持任务列表 继续");
    assert_eq!(state.editing_block, Some(10));
}

#[test]
fn setext_heading_conversion_preserves_body_and_removes_underline() {
    for live in [false, true] {
        let mut state = init();
        let mut tx = Tx::default();
        state.doc_mut().text = TextEdit::new("标题\r\n====\r\n\r\nTail");
        state.select(3, 3);
        if live { assert!(state.begin_block(0)); state.block_edit.set_selection(3, 3); }
        else { state.view_mode = ViewMode::Source; }
        assert_eq!(state.heading_at_caret(), Some(1));
        assert!(state.apply_format(FormatAction::Heading(2), &mut tx));
        state.commit_block();
        assert_eq!(state.doc().text.text, "## 标题\r\n\r\nTail");
        assert!(state.undo(&mut tx));
        assert_eq!(state.doc().text.text, "标题\r\n====\r\n\r\nTail");
    }
}

#[test]
fn heading_and_line_prefix_commands_stay_inside_active_block_editor() {
    let mut state = init();
    let mut tx = Tx::default();
    assert!(state.begin_block(10));
    state.block_edit.text = "新标题段落".into();
    state.block_edit.anchor = 0;
    state.block_edit.focus = state.block_edit.text.len();
    assert!(state.apply_format(FormatAction::Heading(2), &mut tx));
    assert_eq!(state.block_edit.text, "## 新标题段落");
    assert_eq!(state.editing_block, Some(10));
    assert!(
        !state.doc().dirty,
        "heading change stays in the block editor"
    );
    assert!(state.status.contains("块内格式"));
    // Same level toggles back to a paragraph.
    assert!(state.apply_format(FormatAction::Heading(2), &mut tx));
    assert_eq!(state.block_edit.text, "新标题段落");
    // Line prefixes are applied/toggled in place too.
    assert!(state.apply_format(FormatAction::BulletList, &mut tx));
    assert_eq!(state.block_edit.text, "- 新标题段落");
    assert!(state.apply_format(FormatAction::BulletList, &mut tx));
    assert_eq!(state.block_edit.text, "新标题段落");
    assert!(state.apply_format(FormatAction::TaskList, &mut tx));
    assert_eq!(state.block_edit.text, "- [ ] 新标题段落");
    assert_eq!(state.editing_block, Some(10));
    state.finish_block(&mut tx);
    assert!(state.doc().dirty);
    assert!(state.doc().text.text.contains("- [ ] 新标题段落"));
}

#[test]
fn inline_format_at_caret_targets_current_word() {
    let mut state = init();
    state.doc_mut().text.text = "hello 世界".into();
    state.doc_mut().text.anchor = 2;
    state.doc_mut().text.focus = 2;
    let mut tx = Tx::default();
    assert!(state.apply_format(FormatAction::Italic, &mut tx));
    assert_eq!(state.doc().text.text, "*hello* 世界");
}

#[test]
fn repeated_inline_shortcuts_toggle_the_same_current_word_span() {
    let actions = [
        (FormatAction::Bold, "**hello** world"),
        (FormatAction::Italic, "*hello* world"),
        (FormatAction::Underline, "<u>hello</u> world"),
        (FormatAction::Strikethrough, "~~hello~~ world"),
        (FormatAction::InlineCode, "`hello` world"),
        (FormatAction::InlineMath, "$hello$ world"),
        (FormatAction::Comment, "<!-- hello --> world"),
    ];
    for (action, wrapped) in actions {
        let mut state = init();
        let mut tx = Tx::default();
        state.doc_mut().text.text = "hello world".into();
        state.doc_mut().text.anchor = 2;
        state.doc_mut().text.focus = 2;
        assert!(state.apply_format(action, &mut tx));
        assert_eq!(state.doc().text.text, wrapped, "first shortcut: {action:?}");
        // The caret is inside the visible word.
        assert!(state.doc().text.anchor > 0);
        assert!(state.apply_format(action, &mut tx));
        assert_eq!(state.doc().text.text, "hello world", "second shortcut: {action:?}");
    }
}

#[test]
fn existing_inline_spans_toggle_off_at_the_caret_for_every_shortcut() {
    let cases = [
        (FormatAction::Bold, "**hello** 世界", 3),
        (FormatAction::Italic, "*hello* 世界", 3),
        (FormatAction::Underline, "<u>hello</u> 世界", 3),
        (FormatAction::Strikethrough, "~~hello~~ 世界", 3),
        (FormatAction::InlineCode, "`hello` 世界", 3),
        (FormatAction::InlineMath, "$hello$ 世界", 3),
        (FormatAction::Comment, "<!-- hello --> 世界", 7),
    ];
    for (action, source, caret) in cases {
        let mut state = init();
        let mut tx = Tx::default();
        state.doc_mut().text.text = source.into();
        state.doc_mut().text.anchor = caret;
        state.doc_mut().text.focus = caret;
        assert!(state.apply_format(action, &mut tx), "toggle {action:?}");
        assert_eq!(state.doc().text.text, "hello 世界", "toggle {action:?}");
    }
}

#[test]
fn inline_span_resolution_covers_caret_and_selection_inside_existing_markup() {
    let text = "before **hello 世界** after";
    let prefix = "**";
    let suffix = "**";
    for caret in [9, 12, 15, 18, 21, 23] {
        let span = State::find_inline_span(text, caret..caret, prefix, suffix)
            .expect("caret inside the visible span should resolve");
        assert_eq!(&text[span.full], "**hello 世界**");
        assert_eq!(&text[span.content], "hello 世界");
    }
    let selected_start = text.find("hello").unwrap();
    let selected_end = selected_start + "hello 世界".len();
    let span = State::find_inline_span(text, selected_start..selected_end, prefix, suffix)
        .expect("selection inside the visible span should resolve");
    assert_eq!(&text[span.content], "hello 世界");
}

#[test]
fn inline_span_resolution_prefers_nearest_valid_pair_for_adjacent_spans() {
    let text = "**one** and *two*";
    let second = text.find("two").unwrap() + 1;
    let span = State::find_inline_span(text, second..second, "*", "*")
        .expect("caret should resolve the italic span");
    assert_eq!(&text[span.full], "*two*");
}

#[test]
fn inline_span_resolution_accepts_selection_that_includes_markers() {
    let text = "before **hello** after";
    let start = text.find("**").unwrap();
    let end = start + "**hello**".len();
    let span = State::find_inline_span(text, start..end, "**", "**")
        .expect("a source selection including delimiters should resolve");
    assert_eq!(&text[span.full], "**hello**");
    assert_eq!(&text[span.content], "hello");
}

#[test]
fn inline_span_resolution_does_not_misread_bold_as_italic() {
    let text = "**hello** world";
    assert!(State::find_inline_span(text, 4..4, "*", "*").is_none());
    let bold = State::find_inline_span(text, 4..4, "**", "**")
        .expect("bold delimiter pair should resolve");
    assert_eq!(&text[bold.content], "hello");
}

#[test]
fn markdown_to_rich_edit_tracks_visible_text_and_inline_marks() {
    let edit = markdown_to_rich_edit("前 **粗体** 与 *斜体* 后");
    assert_eq!(edit.text, "前 粗体 与 斜体 后");
    assert_eq!(edit.marks().len(), 2);
    assert!(edit.marks().iter().any(|mark| mark.mark == Mark::Bold));
    assert!(edit.marks().iter().any(|mark| mark.mark == Mark::Italic));
}

#[test]
fn rich_paragraph_round_trip_serializes_supported_marks() {
    let edit = markdown_to_rich_edit("前 **粗体** 与 *斜体* 后");
    assert_eq!(markdown_from_rich_edit(&edit), "前 **粗体** 与 *斜体* 后");
}

#[test]
fn rich_paragraph_round_trip_preserves_nested_marks() {
    for source in ["***粗斜体***", "<u>**下划线粗体**</u>"] {
        let edit = markdown_to_rich_edit(source);
        assert_eq!(markdown_from_rich_edit(&edit), source);
    }
}

#[test]
fn code_block_insertion_preserves_selected_fence_text_and_crlf() {
    let mut state = init();
    state.doc_mut().text = TextEdit::new("first\r\n```\r\nlast");
    state.select(0, state.doc().text.text.len());
    assert!(state.insert_code_block());
    assert_eq!(state.doc().text.text, "````\r\nfirst\r\n```\r\nlast\r\n````");
    let source = &state.doc().text.text;
    assert_eq!(markdown_blocks(source), vec![0..source.len()]);
    assert_eq!(&source[state.selection_range()], "first\r\n```\r\nlast");
}

#[test]
fn rich_inline_code_preserves_literal_backticks_and_space() {
    for (visible, expected) in [("a`b", "``a`b``"), ("`literal`", "`` `literal` ``"), (" code ", "`  code  `"), ("   ", "`   `")] {
        let edit = TextEdit::from_parts(visible.to_owned(), vec![rune::MarkRange::new(0..visible.len(), Mark::Code)], Vec::new()).rich();
        assert_eq!(markdown_from_rich_edit(&edit), expected);
        let decoded = markdown_to_rich_edit(expected);
        assert_eq!(decoded.text, visible);
        assert_eq!(markdown_from_rich_edit(&decoded), expected);
    }
}

#[test]
fn crossing_inline_marks_keep_visible_text_and_semantics() {
    for (first, second) in [(Mark::Bold, Mark::Italic), (Mark::Italic, Mark::Bold), (Mark::Strike, Mark::Bold), (Mark::Bold, Mark::Strike)] {
        let edit = TextEdit::from_parts("abcde", vec![rune::MarkRange::new(0..3, first.clone()), rune::MarkRange::new(2..5, second.clone())], Vec::new()).rich();
        let source = markdown_from_rich_edit(&edit);
        let decoded = markdown_to_rich_edit(&source);
        assert_eq!(decoded.text, "abcde", "{source}");
        assert!(can_edit_as_rich(&source), "{source}");
        for i in 0..5 {
            for mark in [&first, &second] {
                let has = |e: &TextEdit| e.marks().iter().any(|m| &m.mark == mark && m.start <= i && i < m.end);
                assert_eq!(has(&decoded), has(&edit), "{source}, {mark:?}, {i}");
            }
        }
    }
}

#[test]
fn rune_single_tildes_survive_preview_rich_edit_find_and_export() {
    let source = "~原文~ 与 ~~删除~~ **强调**";
    let mut state = empty_session();
    state.doc_mut().text = TextEdit::new(source);
    let preview = rune_kit::markdown::Rendered::new_with(source, state.markdown_dialect());
    let visible = "~原文~ 与 删除 强调";
    assert_eq!(preview.texts().next(), Some(visible));
    state.open_find(&mut Tx::default(), false);
    state.find_query = TextEdit::new("~原文~");
    assert_eq!(state.find_matches(), vec![vec![0.."~原文~".len()]]);
    assert!(can_edit_as_rich(source));
    let edit = markdown_to_rich_edit(source);
    assert_eq!(edit.text, visible);
    assert_eq!(markdown_from_rich_edit(&edit), source);
    let html = state.current_html_for_export();
    assert!(html.contains("~原文~ 与 <del>删除</del> <strong>强调</strong>"));
    state.view_mode = ViewMode::Source;
    state.doc_mut().text.set_selection(1, 1);
    assert!(!state.has_styled_scope());
    let at = source.find("删除").unwrap();
    state.doc_mut().text.set_selection(at, at);
    assert!(state.has_styled_scope());
    state.select(0, source.len());
    assert!(state.apply_format(FormatAction::ClearFormat, &mut Tx::default()));
    assert_eq!(state.doc().text.text, visible);
    assert_eq!(plain_outline_title("~原文~ 和 `~~代码~~`"), "~原文~ 和 ~~代码~~");
}

#[test]
fn rune_inline_breaks_keep_visible_text_and_source_offsets_in_tables() {
    for tag in ["<br>", "<br/>", "<br />", "<BR>", "<bR  />"] {
        let source = format!("| 标题 |\n| --- |\n| 甲{tag}乙 |");
        let mut state = empty_session();
        state.doc_mut().text = TextEdit::new(&source);
        let preview = rune_kit::markdown::Rendered::new_with(&source, state.markdown_dialect());
        assert!(preview.texts().any(|s| s == "甲\n乙"), "{tag}");
        assert!(state.current_html_for_export().contains("甲<br>乙"), "{tag}");
        state.open_find(&mut Tx::default(), true);
        state.find_query = TextEdit::new("乙");
        let at = source.find('乙').unwrap();
        assert_eq!(state.find_matches(), vec![vec![at..at + '乙'.len_utf8()]]);
        state.replace_query = TextEdit::new("丙");
        assert_eq!(state.replace_all(&mut Tx::default()), 1);
        assert_eq!(state.doc().text.text, source.replace('乙', "丙"));
    }
    let html = crate::export::markdown_to_html_fragment("甲<br class=x>乙 `<br>`", None);
    assert!(html.contains("甲&lt;br class=x&gt;乙 <code>&lt;br&gt;</code>"));
    let mut state = empty_session();
    state.doc_mut().text = TextEdit::new("# 甲<br>乙");
    assert_eq!(state.outline()[0].title, "甲 乙");
    assert!(state.current_html_for_export().contains("<title>甲 乙</title>"));
}

#[test]
fn rune_table_after_prose_uses_the_same_block_for_edit_and_export() {
    let source = "说明\n列名 | 值\n--- | ---\n甲 | 乙";
    let mut state = empty_session();
    state.doc_mut().text = TextEdit::new(source);
    let at = source.find('乙').unwrap();
    state.doc_mut().text.set_selection(at, at);
    let blocks = state.blocks();
    assert_eq!(blocks.len(), 2);
    assert_eq!(block_kind(&source[blocks[1].clone()]), BlockKind::Table);
    assert!(state.has_table_at_caret());
    assert!(state.current_html_for_export().contains("<p>说明</p>\n<table>"));
    assert!(state.edit_table(TableAction::InsertBelow, &mut Tx::default()));
    assert!(state.doc().text.text.starts_with(source));
}

#[test]
fn rich_parser_requires_semantic_and_source_roundtrip() {
    for (source, visible) in [("~~**删除粗体**~~", "删除粗体"), ("前 *outer **inner** end* 后", "前 outer inner end 后"), ("a * b * c", "a * b * c"), ("<u>**粗体**</u>", "粗体")] {
        assert!(can_edit_as_rich(source), "{source}");
        let edit = markdown_to_rich_edit(source);
        assert_eq!(edit.text, visible, "{source}");
        assert_eq!(markdown_from_rich_edit(&edit), source, "{source}");
    }
}

#[test]
fn complex_inline_syntax_stays_in_source_mode() {
    for source in ["[链接](https://example.com \"title\")", "$x^2$", "<!-- comment -->"] {
        assert!(!can_edit_as_rich(source));
    }
}

#[test]
fn italic_without_selection_formats_current_word_and_undo_redo_restores_block() {
    let mut state = init();
    let mut tx = Tx::default();
    assert!(state.begin_block(10));
    state.block_edit.text = "更多内容".into();
    state.block_edit.anchor = state.block_edit.text.len();
    state.block_edit.focus = state.block_edit.text.len();
    let before = state.block_edit.text.clone();
    assert!(state.apply_format(FormatAction::Italic, &mut tx));
    assert_eq!(state.block_edit.text, "*更多内容*");
    assert!(!state.block_edit.text.contains("斜体文字"));
    assert_eq!(state.block_edit.anchor, 1);
    assert_eq!(state.block_edit.focus, 13);
    assert!(state.undo(&mut tx));
    assert_eq!(state.block_edit.text, before);
    assert_eq!(state.editing_block, Some(10));
    assert!(state.status.contains("已撤销"));
    assert!(state.redo(&mut tx));
    assert_eq!(state.block_edit.text, "*更多内容*");
    assert!(state.status.contains("已重做"));
    // Typing after the markers then undoing restores each observed state.
    state.block_edit.text = "更多内容*重点*".into();
    state.record_history_change();
    assert!(state.undo(&mut tx));
    assert_eq!(state.block_edit.text, "*更多内容*");
}

#[test]
fn italic_empty_span_toggles_off_in_block_and_source_editors() {
    let mut state = init();
    let mut tx = Tx::default();
    assert!(state.begin_block(10));
    state.block_edit.text = "更多内容 ".into();
    state.block_edit.anchor = state.block_edit.text.len();
    state.block_edit.focus = state.block_edit.text.len();

    assert!(state.apply_format(FormatAction::Italic, &mut tx));
    assert_eq!(state.block_edit.text, "更多内容 **");
    assert_eq!(state.block_edit.anchor, "更多内容 *".len());
    assert!(state.apply_format(FormatAction::Italic, &mut tx));
    assert_eq!(state.block_edit.text, "更多内容 ");
    assert_eq!(state.block_edit.anchor, "更多内容 ".len());
    assert_eq!(state.block_edit.focus, state.block_edit.anchor);
    assert!(state.editing_block.is_some());

    let mut source = init();
    source.view_mode = ViewMode::Source;
    source.doc_mut().text.text = "更多内容 ".into();
    source.doc_mut().text.anchor = source.doc().text.text.len();
    source.doc_mut().text.focus = source.doc().text.text.len();

    assert!(source.apply_format(FormatAction::Italic, &mut tx));
    assert_eq!(source.doc().text.text, "更多内容 **");
    assert_eq!(source.doc().text.anchor, "更多内容 *".len());
    assert!(source.apply_format(FormatAction::Italic, &mut tx));
    assert_eq!(source.doc().text.text, "更多内容 ");
    assert_eq!(source.doc().text.anchor, "更多内容 ".len());
    assert_eq!(source.doc().text.focus, source.doc().text.anchor);
}

#[test]
fn outline_handles_setext_headings_and_strips_inline_markup() {
    let mut state = init();
    let md = "# Top\n\nSetext One\n===\n\n## **Bold** and `code` [link](https://example.com)\n\nSetext Two\n---\n\n```md\n# not a heading\n```\n";
    state.doc_mut().text.text = md.to_string();
    let entries = state.outline();
    assert_eq!(
        entries
            .iter()
            .map(|e| (e.level, e.title.as_str()))
            .collect::<Vec<_>>(),
        vec![
            (1, "Top"),
            (1, "Setext One"),
            (2, "Bold and code link"),
            (2, "Setext Two"),
        ]
    );
    assert_eq!(entries[1].offset, md.find("Setext One").unwrap());
    assert_eq!(entries[3].offset, md.find("Setext Two").unwrap());
    assert!(entries.iter().all(|e| !e.title.contains("not a heading")));
}

#[test]
fn image_folder_date_placeholders_follow_utc_year_rollover() {
    let template = "${filename}/${year}/${month}/${day}/${date}/${time}";
    let path = Path::new("notes.md");
    assert_eq!(expand_path_at(template, path, 1_798_761_599), "notes/2026/12/31/2026-12-31/23-59-59");
    assert_eq!(expand_path_at(template, path, 1_798_761_600), "notes/2027/01/01/2027-01-01/00-00-00");
}

#[test]
fn image_preferences_and_insertion_respect_modes_placeholders_and_folder_creation() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("typora-rune-img-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let doc_path = dir.join("notes.md");
    std::fs::write(&doc_path, "# Notes\n\nHello ").unwrap();
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/assets/river-at-dawn.png");
    let mut state = init();
    let mut tx = Tx::default();
    state.open_path(doc_path.clone(), &mut tx);
    let len = state.doc().text.text.len();
    state.doc_mut().text.anchor = len;
    state.doc_mut().text.focus = len;

    assert_eq!(state.image_mode, ImageInsertMode::Assets);
    let rel = state
        .insert_image_path(&source, &mut tx)
        .expect("insert assets image");
    assert_eq!(rel, "assets/river-at-dawn.png");
    assert!(dir.join("assets/river-at-dawn.png").is_file());
    assert!(
        state
            .doc()
            .text
            .text
            .contains("![river-at-dawn](assets/river-at-dawn.png)")
    );
    assert!(state.doc().dirty);
    assert!(state.images.get(&rel).is_some_and(|img| img.is_ready()));

    state.image_mode = ImageInsertMode::FilenameAssets;
    let len = state.doc().text.text.len();
    state.doc_mut().text.anchor = len;
    state.doc_mut().text.focus = len;
    let rel = state
        .insert_image_path(&source, &mut tx)
        .expect("insert filename assets image");
    assert_eq!(rel, "notes.assets/river-at-dawn.png");
    assert!(dir.join("notes.assets/river-at-dawn.png").is_file());

    state.image_mode = ImageInsertMode::Custom;
    state.image_custom_folder = TextEdit::new("./${filename}-media/${title}");
    let resolved = state.resolved_image_folder().unwrap();
    assert!(resolved.ends_with(Path::new("notes-media").join("notes")));
    let rel = state
        .insert_image_path(&source, &mut tx)
        .expect("insert custom template image");
    assert_eq!(rel, "notes-media/notes/river-at-dawn.png");
    assert!(
        dir.join("notes-media/notes/river-at-dawn.png")
            .is_file()
    );

    state.image_mode = ImageInsertMode::Assets;
    let rel = state
        .insert_image_path(&source, &mut tx)
        .expect("insert duplicate image");
    assert_ne!(rel, "assets/river-at-dawn.png");
    assert!(dir.join(&rel).is_file());

    let spaced = dir.join("my image.png");
    std::fs::copy(&source, &spaced).unwrap();
    state.image_auto_escape = true;
    let rel = state
        .insert_image_path(&spaced, &mut tx)
        .expect("insert spaced image");
    assert_eq!(rel, "assets/my image.png");
    assert!(
        state
            .doc()
            .text
            .text
            .contains("![my image](<assets/my image.png>)")
    );

    state.image_mode = ImageInsertMode::Custom;
    state.image_custom_folder = TextEdit::new("./missing-folder");
    state.image_auto_create_folder = false;
    let err = state.insert_image_path(&source, &mut tx).unwrap_err();
    assert!(err.contains("目标文件夹不存在"));
    assert!(!dir.join("missing-folder").exists());
    state.image_auto_create_folder = true;

    state.image_custom_folder = TextEdit::new("./${filename}.media");
    state.image_auto_escape = false;
    state.restore_workspace = false;
    state.draft_autosave = false;
    state.editor_font_size = 18.0;
    state.editor_line_spacing = 1.3;
    state.export_paper = "Letter".into();
    state.export_margin = "wide".into();
    assert!(
        state
            .current_html_for_export()
            .contains("@page{size:Letter;margin:25mm 20mm}")
    );
    std::fs::create_dir_all(dir.join("exports")).unwrap();
    state.export_default_dir = TextEdit::new("./exports");
    assert!(
        state
            .resolved_export_directory()
            .is_some_and(|p| p.ends_with("exports"))
    );
    state.export_default_dir = TextEdit::new("./missing-export-folder");
    assert!(state.resolved_export_directory().is_none());
    assert!(!dir.join("missing-export-folder").exists());
    state.export_auto_create_dir = true;
    assert!(
        state
            .resolved_export_directory()
            .is_some_and(|p| p.ends_with("missing-export-folder"))
    );
    assert!(dir.join("missing-export-folder").is_dir());
    state.export_default_dir = TextEdit::new("./exports");
    let prefs_dir = dir.join("prefs");
    save_prefs_to(&prefs_dir, &state).unwrap();
    let parsed = load_prefs_from(&prefs_dir).unwrap();
    assert_eq!(parsed.image_mode, ImageInsertMode::Custom);
    assert_eq!(parsed.image_custom_folder, "./${filename}.media");
    assert!(!parsed.image_auto_escape);
    assert!(!parsed.restore_workspace);
    assert!(!parsed.draft_autosave);
    assert_eq!(parsed.editor_font_size, 18.0);
    assert_eq!(parsed.editor_line_spacing, 1.3);
    assert_eq!(parsed.export_paper, "Letter");
    assert_eq!(parsed.export_margin, "wide");
    assert_eq!(parsed.export_default_dir, "./exports");
    assert!(parsed.export_auto_create_dir);
    let mut restored = init();
    restored.apply_prefs(parsed);
    assert_eq!(restored.image_folder_template(), "./${filename}.media");
    assert_eq!(restored.editor_font_size, 18.0);
    assert_eq!(restored.editor_line_spacing, 1.3);
    assert_eq!(restored.export_paper, "Letter");
    assert_eq!(restored.export_margin, "wide");
    assert_eq!(restored.export_default_dir.text, "./exports");
    assert!(restored.export_auto_create_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn context_file_actions_create_duplicate_rename_and_delete_real_files() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "typora-rune-context-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.md"), "# A\n\nalpha").unwrap();
    std::fs::write(dir.join("b.md"), "# B\n\nbeta").unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_folder(dir.clone(), &mut tx);
    assert_eq!(state.docs.len(), 2);
    assert_eq!(state.docs[0].title, "a.md");

    // New file / new folder through a folder context target.
    state.open_context_menu(None, dir.clone(), 80.0, 80.0);
    state.context_new_file(&mut tx);
    assert_eq!(state.docs.len(), 3);
    assert!(dir.join("未命名.md").is_file());
    assert_eq!(state.doc().title, "未命名.md");
    state.open_context_menu(None, dir.clone(), 80.0, 80.0);
    state.context_new_folder(&mut tx);
    assert!(dir.join("新建文件夹").is_dir());

    // Duplicate original a.md.
    state.open_context_menu(Some(state.docs[0].id), dir.clone(), 80.0, 80.0);
    state.context_duplicate(&mut tx);
    let copy_title = state.docs.last().unwrap().title.clone();
    assert_eq!(copy_title, "a - 副本.md");
    assert_eq!(
        std::fs::read_to_string(dir.join(&copy_title)).unwrap(),
        "# A\n\nalpha"
    );

    // Rename original a.md (validation then success).
    state.open_context_menu(Some(state.docs[0].id), dir.clone(), 80.0, 80.0);
    state.begin_rename(&mut tx);
    state.rename_dialog.as_mut().unwrap().name = TextEdit::new("bad/name.md");
    state.confirm_rename(&mut tx);
    assert!(state.rename_dialog.is_some());
    assert!(state.rename_dialog.as_ref().unwrap().error.is_some());
    state.rename_dialog.as_mut().unwrap().name = TextEdit::new("renamed.md");
    state.confirm_rename(&mut tx);
    assert!(state.rename_dialog.is_none());
    assert!(dir.join("renamed.md").is_file());
    assert!(!dir.join("a.md").exists());
    assert!(state.docs.iter().any(|d| d.title == "renamed.md"));

    // Delete the duplicate (confirmation gate then filesystem + docs removal).
    let copy_id = state
        .docs
        .iter()
        .find(|d| d.title == copy_title)
        .unwrap()
        .id;
    let before = state.docs.len();
    state.open_context_menu(Some(copy_id), dir.clone(), 80.0, 80.0);
    state.begin_delete();
    assert_eq!(state.delete_confirm, Some(copy_id));
    assert!(dir.join(&copy_title).exists(), "not removed before confirm");
    state.confirm_delete(&mut tx);
    assert_eq!(state.docs.len(), before - 1);
    assert!(!dir.join(&copy_title).exists());
    assert!(state.status.contains("已删除"));

    // Properties gate uses the right-clicked document id.
    let first_id = state.docs[0].id;
    state.open_context_menu(Some(first_id), dir.clone(), 80.0, 80.0);
    state.open_properties();
    assert_eq!(state.properties_doc, Some(first_id));
    assert!(state.context_menu.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn workspace_search_finds_hits_across_documents_and_opens_with_find_bar() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "typora-rune-wsearch-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("one.md"),
        "# Alpha\n\nsearch token here\nanother SEARCH token\n",
    )
    .unwrap();
    std::fs::write(
        dir.join("two.md"),
        "# Beta\n\nnothing\nsearch token in beta\n",
    )
    .unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_folder(dir.clone(), &mut tx);
    state.open_workspace_search(&mut tx, None);
    assert!(state.workspace_search_open);
    assert!(
        state.workspace_search_hits().is_empty(),
        "empty query => no hits"
    );
    state.workspace_search_query = TextEdit::new("search token");
    let hits = state.workspace_search_hits();
    assert_eq!(hits.len(), 3, "case-insensitive line hits across both docs");
    assert_eq!(hits[0].doc_title, "one.md");
    assert_eq!(hits[0].line, 3);
    assert_eq!(hits[1].doc_title, "one.md");
    assert_eq!(hits[1].line, 4);
    assert_eq!(hits[2].doc_title, "two.md");
    assert_eq!(hits[2].line, 4);
    let target = hits[2].doc_index;
    state.open_workspace_search_hit(target, hits[2].line, &mut tx);
    assert!(!state.workspace_search_open);
    assert_eq!(state.doc().title, "two.md");
    assert!(state.find_bar_open);
    assert_eq!(state.find_query.text, "search token");
    assert_eq!(state.find_matches().len(), 1);
    assert!(state.status.contains("已在工作区中定位：two.md"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn recent_files_reorder_persist_and_quick_open_filters_current_docs() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("typora-rune-recent-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let alpha = dir.join("alpha.md");
    let beta = dir.join("beta.md");
    std::fs::write(&alpha, "# Alpha\n\nfirst").unwrap();
    std::fs::write(&beta, "# Beta\n\nsecond").unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_path(alpha.clone(), &mut tx);
    state.open_path(beta.clone(), &mut tx);
    assert_eq!(state.recent_files.len(), 2);
    assert_eq!(state.recent_files[0].file_name().unwrap(), "beta.md");
    // Reopening an existing recent doc moves it to the front without duplicates.
    state.open_path(alpha.clone(), &mut tx);
    assert_eq!(state.recent_files.len(), 2);
    assert_eq!(state.recent_files[0].file_name().unwrap(), "alpha.md");
    assert_eq!(state.recent_files[1].file_name().unwrap(), "beta.md");

    state.open_quick(&mut tx);
    assert!(state.quick_open);
    // Recent files alpha/beta are already loaded, so no duplicates appear.
    assert_eq!(state.quick_open_results().len(), state.docs.len());
    state.quick_query = TextEdit::new("BETA");
    let hits = state.quick_open_results();
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "beta.md");
    assert!(hits[0].index.is_some());
    let target = hits[0].clone();
    state.open_quick_result(&target, &mut tx);
    assert!(!state.quick_open);
    assert_eq!(state.doc().title, "beta.md");
    state.quick_query = TextEdit::new("no-such-file");
    assert!(state.quick_open_results().is_empty());
    // Subsequence query finds compact initial-style matches (m-g-d).
    state.quick_query = TextEdit::new("mgd");
    let fuzzy = state.quick_open_results();
    assert!(!fuzzy.is_empty());
    assert_eq!(fuzzy[0].title, "markdown-guide.md");
    // Title prefix outranks path-only substring matches.
    assert!(
        quick_match_score("markdown-guide.md", "fixtures/markdown-guide.md", "mark")
            < quick_match_score("x.md", "fixtures/mark.md", "mark")
    );
    state.quick_query = TextEdit::new("");

    let prefs_dir = dir.join("prefs");
    save_prefs_to(&prefs_dir, &state).unwrap();
    let mut parsed = load_prefs_from(&prefs_dir).unwrap();
    assert_eq!(parsed.recent_files.len(), 2);
    assert_eq!(parsed.recent_files[0].file_name().unwrap(), "alpha.md");
    parsed.recent_files.push(dir.join("deleted-since.md"));
    parsed.recent_dirs.push(dir.join("deleted-folder"));
    let mut restored = init();
    restored.apply_prefs(parsed);
    assert_eq!(restored.recent_files.len(), 2);
    assert!(restored.recent_dirs.is_empty());
    // Recent files not currently loaded are offered by Quick Open and opened on activation.
    restored.quick_query = TextEdit::new("alpha");
    let recent_hits = restored.quick_open_results();
    assert_eq!(recent_hits.len(), 1);
    assert!(recent_hits[0].index.is_none());
    assert_eq!(recent_hits[0].title, "alpha.md");
    let recent_hit = recent_hits[0].clone();
    restored.open_quick_result(&recent_hit, &mut tx);
    assert_eq!(restored.doc().title, "alpha.md");
    restored.clear_recent_files();
    assert!(restored.recent_files.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clipboard_png_uses_configured_assets_policy_and_inserts_image() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "typora-rune-paste-test-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let doc_path = dir.join("paste-notes.md");
    std::fs::write(&doc_path, "# Paste\n\n").unwrap();
    let png = std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/assets/river-at-dawn.png"),
    )
    .unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_path(doc_path, &mut tx);
    let rel = state
        .insert_clipboard_png(&png, &mut tx)
        .expect("paste png");
    assert!(
        rel.starts_with("assets/image-") && rel.ends_with(".png"),
        "{rel}"
    );
    assert!(dir.join(&rel).is_file());
    assert!(state.doc().text.text.contains(&format!("]({rel})")));
    assert!(state.images.get(&rel).is_some_and(|image| image.is_ready()));
    assert!(state.doc().dirty);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dropped_image_and_markdown_files_are_inserted_or_opened() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("typora-rune-drop-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source_doc = dir.join("drop-notes.md");
    std::fs::write(&source_doc, "# Drop\n\n").unwrap();
    let other_doc = dir.join("other.md");
    std::fs::write(&other_doc, "# Other\n\nopened by drop").unwrap();
    let dropped_png = dir.join("dropped-banner.png");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/assets/river-at-dawn.png"),
        &dropped_png,
    )
    .unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_path(source_doc, &mut tx);
    assert!(state.handle_dropped_files(&[dropped_png.clone()], &mut tx));
    assert!(dir.join("assets/dropped-banner.png").is_file());
    assert!(
        state
            .doc()
            .text
            .text
            .contains("![dropped-banner](assets/dropped-banner.png)")
    );
    assert!(state.status.contains("已插入 1 张拖入图片"));
    assert!(state.handle_dropped_files(&[other_doc], &mut tx));
    assert!(
        state.close_confirm.is_some(),
        "dirty drop target must ask before switching"
    );
    state.discard_and_close(&mut tx);
    assert_eq!(state.doc().title, "other.md");
    assert!(state.status.contains("已打开") || state.status.contains("拖入文档"));
    let ignored = dir.join("ignored.bin");
    std::fs::write(&ignored, [1u8, 2, 3]).unwrap();
    assert!(!state.handle_dropped_files(&[ignored], &mut tx));
    assert!(state.status.contains("不含受支持"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn revert_requires_confirmation_and_restores_clean_disk_content() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("typora-rune-revert-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let doc_path = dir.join("revert.md");
    std::fs::write(&doc_path, "# Original\n\nDisk content").unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_path(doc_path, &mut tx);
    // Clean document: nothing to revert.
    state.begin_revert_active();
    assert!(state.revert_confirm.is_none());
    assert!(state.status.contains("没有未保存"));
    // Dirty in memory only; disk remains original.
    state.doc_mut().text.text.push_str("\n\nUNSAVED EDIT");
    state.doc_mut().dirty = true;
    state.begin_revert_active();
    assert_eq!(state.revert_confirm, Some(state.doc().id));
    state.cancel_revert();
    assert!(state.revert_confirm.is_none());
    assert!(state.doc().text.text.contains("UNSAVED EDIT"));
    state.begin_revert_active();
    state.confirm_revert(&mut tx);
    assert_eq!(state.doc().text.text, "# Original\n\nDisk content");
    assert!(!state.doc().dirty);
    assert!(state.status.contains("已恢复到磁盘版本"));
    // Unsaved brand-new doc cannot be reverted from disk.
    state.new_doc(&mut tx);
    state.doc_mut().dirty = true;
    state.begin_revert_active();
    assert!(state.revert_confirm.is_none());
    assert!(state.status.contains("尚未保存"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn native_exit_guard_defers_dirty_documents_and_allows_clean_documents() {
    let mut dirty = init();
    let mut tx = Tx::default();
    dirty.doc_mut().dirty = true;
    assert!(!dirty.request_exit(ExitIntent::QuitApp, &mut tx));
    assert!(matches!(dirty.close_confirm.as_ref().map(|c| &c.action), Some(PendingAction::Exit(ExitIntent::QuitApp))));
    assert_eq!(dirty.close_confirm.as_ref().map(|c| c.doc_id), Some(dirty.doc().id));

    let mut clean = init();
    assert!(clean.request_exit(ExitIntent::CloseWindow, &mut tx));
    assert!(clean.close_confirm.is_none());
}

#[test]
fn closing_clean_dirty_saved_and_discarded_documents() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("typora-rune-close-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let a = dir.join("close-a.md");
    let b = dir.join("close-b.md");
    std::fs::write(&a, "# A original").unwrap();
    std::fs::write(&b, "# B original").unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    // Clean document closes immediately without confirmation.
    state.open_path(a.clone(), &mut tx);
    assert_eq!(state.doc().title, "close-a.md");
    state.request_close_active(&mut tx);
    assert!(state.close_confirm.is_none());
    assert_eq!(state.docs.len(), 4, "external clean doc removed");
    assert!(state.status.contains("已关闭"));

    // Dirty document: cancel keeps it; save-and-close writes disk and removes.
    state.open_path(a.clone(), &mut tx);
    state.doc_mut().text.text.push_str("\n\nEDITED");
    state.doc_mut().dirty = true;
    state.request_close_active(&mut tx);
    assert_eq!(state.close_confirm.as_ref().map(|c| c.doc_id), Some(state.doc().id));
    state.cancel_close(&mut tx);
    assert!(state.close_confirm.is_none());
    assert!(state.doc().text.text.contains("EDITED"));
    state.request_close_active(&mut tx);
    state.save_and_close(&mut tx);
    assert_eq!(
        std::fs::read_to_string(&a).unwrap(),
        "# A original\n\nEDITED"
    );
    assert!(state.docs.iter().all(|d| d.title != "close-a.md"));
    assert!(state.status.contains("已保存并关闭"));

    // Dirty document discarded: memory removed, disk untouched.
    state.open_path(b.clone(), &mut tx);
    state.doc_mut().text.text.push_str("\n\nUNSAVED");
    state.doc_mut().dirty = true;
    state.request_close_active(&mut tx);
    assert!(state.close_confirm.is_some());
    state.discard_and_close(&mut tx);
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "# B original");
    assert!(state.docs.iter().all(|d| d.title != "close-b.md"));
    assert!(state.status.contains("已关闭"));

    // An untitled document stays pending until the Save As dialog returns.
    state.new_doc(&mut tx);
    state.doc_mut().dirty = true;
    state.request_close_active(&mut tx);
    assert!(state.close_confirm.is_some());
    state.save_and_close(&mut tx);
    assert!(state.close_confirm.is_some());
    assert!(state.doc().dirty);
    state.discard_and_close(&mut tx);
    assert!(state.close_confirm.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn move_active_document_relocates_file_with_unsaved_edits_and_updates_recent() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir =
        std::env::temp_dir().join(format!("typora-rune-move-{}-{nonce}", std::process::id()));
    let target_dir = dir.join("archive");
    std::fs::create_dir_all(&target_dir).unwrap();
    let old = dir.join("draft-to-move.md");
    let existing = dir.join("occupied.md");
    std::fs::write(&old, "# Move me\n\noriginal").unwrap();
    std::fs::write(&existing, "occupied").unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_path(old.clone(), &mut tx);
    state.doc_mut().text.text.push_str("\n\nunsaved but moved");
    state.doc_mut().dirty = true;
    let new_path = target_dir.join("moved.md");
    state
        .move_active_to(new_path.clone(), &mut tx)
        .expect("move");
    assert!(!old.exists());
    assert_eq!(
        std::fs::read_to_string(&new_path).unwrap(),
        "# Move me\n\noriginal\n\nunsaved but moved"
    );
    assert_eq!(state.doc().title, "moved.md");
    assert_eq!(state.doc().path.as_deref(), Some(new_path.as_path()));
    assert!(!state.doc().dirty);
    assert!(state.status.contains("已移动文件到"));
    assert_eq!(state.recent_files[0].file_name().unwrap(), "moved.md");
    // Existing target is refused without touching old/new files.
    state.move_active_to(existing.clone(), &mut tx).unwrap_err();
    assert!(new_path.is_file());
    assert_eq!(std::fs::read_to_string(&existing).unwrap(), "occupied");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn edit_menu_copy_cut_and_select_all_operate_on_active_block_or_source() {
    let mut state = init();
    let mut tx = Tx::default();
    state.begin_block(10);
    state.block_edit.text = "abcdef".into();
    state.block_edit.anchor = 1;
    state.block_edit.focus = 4;
    assert!(state.edit_copy(&mut tx));
    assert!(state.status.contains("已复制 3 个字符"));
    assert!(state.edit_cut(&mut tx));
    assert_eq!(state.block_edit.text, "aef");
    assert_eq!(state.block_edit.anchor, 1);
    assert!(state.status.contains("已剪切 3 个字符"));
    assert!(state.undo(&mut tx));
    assert_eq!(state.block_edit.text, "abcdef");
    assert!(state.edit_select_all());
    assert_eq!(state.block_edit.anchor, 0);
    assert_eq!(state.block_edit.focus, 6);
    // In live preview without active block, menu reports guidance.
    state.cancel_block();
    assert!(!state.edit_copy(&mut tx));
    assert!(state.status.contains("请先进入"));
    // Source mode: select all and cut updates doc + dirty.
    state.toggle_source(&mut tx);
    assert!(state.edit_select_all());
    assert_eq!(state.doc().text.anchor, 0);
    assert_eq!(state.doc().text.focus, state.doc().text.text.len());
    assert!(state.edit_cut(&mut tx));
    assert!(state.doc().text.text.is_empty());
    assert!(state.doc().dirty);
    assert!(state.undo(&mut tx));
    assert!(!state.doc().text.text.is_empty());
}

#[test]
fn clipboard_plain_text_pastes_into_active_block_or_document_with_undo() {
    let mut state = init();
    let mut tx = Tx::default();
    // Block editor: replace selection and undo restores it.
    state.begin_block(10);
    state.block_edit.text = "abcd".into();
    state.block_edit.anchor = 1;
    state.block_edit.focus = 3;
    let clip = rune::ClipboardContent::new("XY");
    assert!(state.paste_clipboard_content(&clip, &mut tx));
    assert_eq!(state.block_edit.text, "aXYd");
    assert_eq!(state.block_edit.anchor, 3);
    assert_eq!(state.block_edit.focus, 3);
    assert!(state.status.contains("已粘贴 2 个字符"));
    assert!(state.undo(&mut tx));
    assert_eq!(state.block_edit.text, "abcd");
    state.cancel_block();
    // Live document without active block: insert at document selection.
    let original = state.doc().text.text.clone();
    let insert_at = original.find("专注写作").unwrap();
    state.doc_mut().text.anchor = insert_at;
    state.doc_mut().text.focus = insert_at;
    let clip = rune::ClipboardContent::new("【粘贴】");
    assert!(state.paste_clipboard_content(&clip, &mut tx));
    assert!(state.doc().text.text.contains("【粘贴】专注写作"));
    assert!(state.doc().dirty);
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, original);
}

#[test]
fn format_menu_inserts_horizontal_rule_and_clears_inline_styles() {
    let mut state = init();
    let mut tx = Tx::default();
    // Clear formatting on a selected rich inline span in the source document.
    let original = state.doc().text.text.clone();
    let sample = "**粗体** 和 `代码` 以及 ~~删除~~ 和 [链接](https://example.com)";
    let start = original.find("更多内容").unwrap();
    let end = start + original[start..].lines().next().unwrap().len();
    let test_end = start + sample.len();
    state.doc_mut().text.text.replace_range(start..end, sample);
    state.select(start, test_end);
    assert!(state.apply_format(FormatAction::ClearFormat, &mut tx));
    let cleaned = &state.doc().text.text[start..start + "粗体 和 代码 以及 删除 和 链接".len()];
    assert_eq!(cleaned, "粗体 和 代码 以及 删除 和 链接");
    assert_eq!(state.view_mode, ViewMode::Live);

    // Insert a horizontal rule between blocks with blank lines around it.
    let fresh = init();
    state = fresh;
    let pos = state.doc().text.text.find("## 功能清单").unwrap();
    state.select(pos, pos);
    assert!(state.apply_format(FormatAction::HorizontalRule, &mut tx));
    assert!(state.doc().text.text.contains("---\n\n## 功能清单"));
    let blocks = state.blocks();
    assert!(
        blocks
            .iter()
            .any(|r| block_kind(&state.doc().text.text[r.clone()]) == BlockKind::Rule)
    );
}

#[test]
fn heading_level_can_be_increased_and_decreased_with_h1_fallback_to_paragraph() {
    let mut state = init();
    let mut tx = Tx::default();
    let h2 = state.doc().text.text.find("## 功能清单").unwrap();
    state.select(h2 + 3, h2 + 3);
    assert!(state.apply_format(FormatAction::IncreaseHeading, &mut tx));
    assert!(state.doc().text.text.contains("### 功能清单"));
    assert!(!state.doc().text.text.contains("\n## 功能清单"));
    assert!(state.apply_format(FormatAction::DecreaseHeading, &mut tx));
    assert!(state.doc().text.text.contains("\n## 功能清单"));
    assert!(!state.doc().text.text.contains("### 功能清单"));
    // Decrease H1 to plain paragraph text.
    let h1 = state.doc().text.text.find("# Typora Rune").unwrap();
    state.select(h1 + 3, h1 + 3);
    assert!(state.apply_format(FormatAction::DecreaseHeading, &mut tx));
    assert!(state.doc().text.text.starts_with("Typora Rune\n"));
    assert!(!state.doc().text.text.contains("# Typora Rune"));
    // Increase plain paragraph to H1.
    let paragraph = state.doc().text.text.find("更多内容请访问").unwrap();
    state.select(paragraph, paragraph);
    assert!(state.apply_format(FormatAction::IncreaseHeading, &mut tx));
    assert!(state.doc().text.text.contains("# 更多内容请访问"));
    assert!(state.undo(&mut tx));
    assert!(state.doc().text.text.contains("\n更多内容请访问"));
}

#[test]
fn replace_current_and_all_are_undoable_and_redoable() {
    let mut state = init();
    let mut tx = Tx::default();
    let original = state.doc().text.text.clone();
    state.open_find(&mut tx, true);
    state.find_query = TextEdit::new("Typora");
    state.replace_query = TextEdit::new("RuneX");
    state.replace_current(&mut tx);
    let after_one = state.doc().text.text.clone();
    assert_ne!(after_one, original);
    assert!(after_one.contains("RuneX"));
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, original);
    assert!(state.redo(&mut tx));
    assert_eq!(state.doc().text.text, after_one);
    // Reset to original, then replace all matches in one undoable step.
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, original);
    let replaced = state.replace_all(&mut tx);
    assert!(
        replaced >= 2,
        "expected at least two occurrences, got {replaced}"
    );
    let after_all = state.doc().text.text.clone();
    assert!(!after_all.contains("Typora"));
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, original);
    assert!(state.redo(&mut tx));
    assert_eq!(state.doc().text.text, after_all);
}

#[test]
fn missing_image_folder_offers_create_and_continue_confirmation() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "typora-rune-img-prompt-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let doc = dir.join("prompt.md");
    std::fs::write(&doc, "# Prompt\n\n").unwrap();
    let source = dir.join("picture.png");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/assets/river-at-dawn.png"),
        &source,
    )
    .unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_path(doc, &mut tx);
    state.image_mode = ImageInsertMode::Custom;
    state.image_custom_folder = TextEdit::new("./new-media");
    state.image_auto_create_folder = false;
    let err = state.insert_image_path(&source, &mut tx).unwrap_err();
    assert!(err.contains("确认创建目录并继续"));
    assert_eq!(state.image_create_prompt.as_deref(), Some(source.as_path()));
    assert!(!dir.join("new-media").exists());
    state.confirm_image_create(&mut tx);
    assert!(state.image_create_prompt.is_none());
    assert!(dir.join("new-media/picture.png").is_file());
    assert!(
        state
            .doc()
            .text
            .text
            .contains("![picture](new-media/picture.png)")
    );
    // Cancel path never creates a folder or modifies document.
    state.image_custom_folder = TextEdit::new("./cancelled-media");
    let before = state.doc().text.text.clone();
    state.insert_image_path(&source, &mut tx).unwrap_err();
    state.cancel_image_create();
    assert!(state.image_create_prompt.is_none());
    assert!(!dir.join("cancelled-media").exists());
    assert_eq!(state.doc().text.text, before);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn front_matter_copy_images_to_overrides_global_image_folder() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "typora-rune-frontmatter-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let doc = dir.join("article.md");
    std::fs::write(&doc, "---\ntitle: Article\ntypora-copy-images-to: \"./fm-assets/${filename}\"\n---\n\n# Article\n\n").unwrap();
    let source = dir.join("photo.png");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/assets/river-at-dawn.png"),
        &source,
    )
    .unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_path(doc, &mut tx);
    // Global preference is ./assets, but front matter wins for this document.
    assert_eq!(state.image_mode, ImageInsertMode::Assets);
    let folder = state.resolved_image_folder().unwrap();
    assert!(folder.ends_with(Path::new("fm-assets").join("article")));
    let rel = state
        .insert_image_path(&source, &mut tx)
        .expect("insert with front matter folder");
    assert_eq!(rel, "fm-assets/article/photo.png");
    assert!(dir.join("fm-assets/article/photo.png").is_file());
    assert!(
        state
            .doc()
            .text
            .text
            .contains("![photo](fm-assets/article/photo.png)")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn yaml_root_url_resolves_existing_images_and_inserts_root_relative_markdown() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "typora-rune-rooturl-{}-{nonce}",
        std::process::id()
    ));
    std::fs::create_dir_all(dir.join("assets")).unwrap();
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/assets/river-at-dawn.png");
    std::fs::copy(&source, dir.join("assets/hero.png")).unwrap();
    std::fs::copy(&source, dir.join("shot.png")).unwrap();
    let doc = dir.join("root.md");
    std::fs::write(
        &doc,
        "---\ntypora-root-url: ./assets\n---\n\n# Root\n\n![hero](hero.png)\n\n",
    )
    .unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_path(doc, &mut tx);
    // Existing relative image resolves beneath assets root, keyed by Markdown source.
    assert!(
        state
            .images
            .get("hero.png")
            .is_some_and(|img| img.is_ready())
    );
    // Global Assets policy copies into base/assets; Markdown path is relative to root-url.
    let rel = state
        .insert_image_path(&dir.join("shot.png"), &mut tx)
        .expect("insert under root-url");
    assert_eq!(rel, "shot.png");
    assert!(dir.join("assets/shot.png").is_file());
    assert!(state.doc().text.text.contains("![shot](shot.png)"));
    assert!(
        state
            .images
            .get("shot.png")
            .is_some_and(|img| img.is_ready())
    );
    // HTML export resolves local images against the same root-url directory.
    let html = state.current_html_for_export();
    assert!(html.contains("data:image/png;base64,"));
    assert!(!html.contains("src=\"hero.png\""));
    // CLI export helper applies the same front matter root-url resolution.
    let cli_out = dir.join("cli-export.html");
    export_file_to_html(&dir.join("root.md"), &cli_out, false).expect("cli html export");
    let cli_html = std::fs::read_to_string(&cli_out).unwrap();
    assert!(cli_html.contains("data:image/png;base64,"));
    assert!(!cli_html.contains("src=\"hero.png\""));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn copy_as_markdown_and_html_produce_raw_and_rendered_fragment() {
    let mut state = init();
    let mut tx = Tx::default();
    // Whole document when there is no block/source selection.
    assert!(state.edit_copy_as_markdown(&mut tx));
    assert!(state.status.contains("已复制为 Markdown"));
    let original = state.doc().text.text.clone();
    assert!(state.edit_copy_as_html(&mut tx));
    assert!(state.status.contains("已复制为 HTML 代码"));
    // Fragment rendering covers headings, emphasis, code, links and task lists.
    let md = "# Title\n\nA **bold** [link](https://example.com) and `code`.\n\n- [x] done\n\n| A | B |\n|---|---|\n| 1 | 2 |\n";
    let html = crate::services::export::markdown_to_html_fragment(md, None);
    assert!(html.contains("<h1 id=\"title\">Title</h1>"));
    assert!(html.contains("<strong>bold</strong>"));
    assert!(html.contains("<a href=\"https://example.com\">link</a>"));
    assert!(html.contains("<code>code</code>"));
    assert!(html.contains("type=\"checkbox\" disabled checked"));
    assert!(html.contains("<table>"));
    assert!(!html.contains("<!doctype html>"));
    assert!(!html.contains("<style>"));
    // Source selection copies/renders only the selected Markdown slice.
    state.toggle_source(&mut tx);
    let start = original.find("# Typora Rune").unwrap();
    let end = start + "# Typora Rune".len();
    state.select(start, end);
    assert!(state.edit_copy_as_markdown(&mut tx));
    assert!(state.edit_copy_as_html(&mut tx));
    let expected = crate::services::export::markdown_to_html_fragment("# Typora Rune", None).chars().count();
    assert!(state.status.contains(&format!("已复制为 HTML 代码：{expected} 个字符")));
    assert_eq!(
        state.doc().text.text,
        original,
        "copy commands never edit the document"
    );
}

#[test]
fn paragraph_menu_marks_current_task_complete_and_incomplete_with_undo() {
    let mut state = init();
    let mut tx = Tx::default();
    let original = state.doc().text.text.clone();
    let open = original.find("[ ]").unwrap();
    state.select(open + 2, open + 2);
    assert!(state.apply_format(FormatAction::TaskComplete, &mut tx));
    assert_eq!(&state.doc().text.text[open..open + 3], "[x]");
    assert!(state.status.contains("已标记为已完成"));
    // A no-op command must not push a duplicate checkpoint over this change.
    assert!(!state.apply_format(FormatAction::TaskComplete, &mut tx));
    assert!(state.status.contains("已是完成状态"));
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, original);
    // Mark a checked task incomplete.
    let checked = state.doc().text.text.find("[x]").unwrap();
    state.select(checked + 2, checked + 2);
    assert!(state.apply_format(FormatAction::TaskIncomplete, &mut tx));
    assert_eq!(&state.doc().text.text[checked..checked + 3], "[ ]");
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, original);
    // Non-task line gives guidance.
    let heading = state.doc().text.text.find("# Typora Rune").unwrap();
    state.select(heading + 1, heading + 1);
    assert!(!state.apply_format(FormatAction::TaskIncomplete, &mut tx));
    assert!(state.status.contains("不是任务列表项"));
    // Applying complete to an already checked task is a no-op with feedback.
    let already = state.doc().text.text.find("[x]").unwrap();
    state.select(already + 2, already + 2);
    assert!(!state.apply_format(FormatAction::TaskComplete, &mut tx));
    assert!(state.status.contains("已是完成状态"));
}

#[test]
fn importing_markdown_copies_into_workspace_without_overwriting_and_opens() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let root =
        std::env::temp_dir().join(format!("typora-rune-import-{}-{nonce}", std::process::id()));
    let ws = root.join("workspace");
    let external = root.join("external");
    std::fs::create_dir_all(&ws).unwrap();
    std::fs::create_dir_all(&external).unwrap();
    std::fs::write(ws.join("existing.md"), "# Existing\n\nkeep me").unwrap();
    std::fs::write(external.join("imported.md"), "# Imported\n\nfrom outside").unwrap();
    std::fs::write(external.join("notes.txt"), "not markdown").unwrap();
    let mut state = init();
    let mut tx = Tx::default();
    state.open_folder(ws.clone(), &mut tx);
    assert_eq!(
        state.workspace_dir.as_deref(),
        Some(ws.canonicalize().unwrap().as_path())
    );
    let source = external.join("imported.md");
    // Unsupported extension alone is rejected with guidance.
    assert!(
        state
            .import_markdown_paths(&[external.join("notes.txt")], &mut tx)
            .is_err()
    );
    assert_eq!(
        state
            .import_markdown_paths(&[source.clone()], &mut tx)
            .unwrap(),
        1
    );
    let first = ws.join("imported.md");
    assert_eq!(
        std::fs::read_to_string(&first).unwrap(),
        "# Imported\n\nfrom outside"
    );
    assert!(state.status.contains("已导入 1 个 Markdown 文件"));
    assert_eq!(state.doc().title, "imported.md");
    assert!(
        state
            .doc()
            .path
            .as_deref()
            .is_some_and(|p| p.ends_with("imported.md"))
    );
    // Importing the same name again creates a unique copy and does not overwrite.
    assert_eq!(state.import_markdown_paths(&[source], &mut tx).unwrap(), 1);
    assert_eq!(
        std::fs::read_to_string(&first).unwrap(),
        "# Imported\n\nfrom outside"
    );
    let md_count = std::fs::read_dir(&ws)
        .unwrap()
        .filter_map(|e| e.ok())
        .filter(|e| e.path().extension().and_then(|x| x.to_str()) == Some("md"))
        .count();
    assert_eq!(md_count, 3);
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn format_comment_wraps_and_unwraps_selection_or_inserts_empty_comment_markers() {
    let mut state = init();
    let mut tx = Tx::default();
    let original = state.doc().text.text.clone();
    let start = original.find("专注写作").unwrap();
    let end = start + "专注写作".len();
    state.select(start, end);
    assert!(state.apply_format(FormatAction::Comment, &mut tx));
    assert!(state.doc().text.text.contains("<!-- 专注写作 -->"));
    assert!(state.status.contains("已添加注释"));
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, original);
    // Empty selection inside a block enters comment markers with caret inside.
    let mut block = init();
    block.begin_block(10);
    block.block_edit.text = "abc".into();
    block.block_edit.anchor = 1;
    block.block_edit.focus = 1;
    assert!(block.apply_format(FormatAction::Comment, &mut tx));
    assert_eq!(block.block_edit.text, "<!-- abc -->");
    assert_eq!(block.block_edit.anchor, 5);
    assert_eq!(block.block_edit.focus, 8);
    assert!(block.undo(&mut tx));
    assert_eq!(block.block_edit.text, "abc");
    // Second execution on the wrapped selection removes the comment markers.
    block.block_edit.anchor = 1;
    block.block_edit.focus = 3;
    assert!(block.apply_format(FormatAction::Comment, &mut tx));
    assert_eq!(block.block_edit.text, "a<!-- bc -->");
    block.block_edit.anchor = 1 + "<!-- ".len();
    block.block_edit.focus = block.block_edit.anchor + 2;
    assert!(block.apply_format(FormatAction::Comment, &mut tx));
    assert_eq!(block.block_edit.text, "abc");
}

#[test]
fn clear_format_strips_inline_html_tags_but_keeps_content_and_literal_angle_text() {
    assert_eq!(
        strip_inline_html_tags("<mark>高亮</mark> H<sub>2</sub>O x<sup>2</sup> <u>下划线</u>"),
        "高亮 H2O x2 下划线"
    );
    assert_eq!(strip_inline_html_tags("1 < 2 and 3 > 2"), "1 < 2 and 3 > 2");
    let mut state = init();
    let mut tx = Tx::default();
    let sample = "<mark>高亮</mark> H<sub>2</sub>O x<sup>2</sup> <u>下划线</u>";
    let original = state.doc().text.text.clone();
    let at = original.find("专注写作").unwrap();
    state.doc_mut().text.text.insert_str(at, sample);
    let with_markup = state.doc().text.text.clone();
    state.select(at, at + sample.len());
    assert!(state.apply_format(FormatAction::ClearFormat, &mut tx));
    assert!(state.doc().text.text.contains("高亮 H2O x2 下划线专注写作"));
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, with_markup);
}

#[test]
fn view_typography_zoom_clamps_and_actual_size_resets_font_and_spacing() {
    let mut state = init();
    state.editor_font_size = 23.0;
    state.zoom_typography(1.0);
    assert_eq!(state.editor_font_size, 24.0);
    state.zoom_typography(1.0);
    assert_eq!(state.editor_font_size, 24.0);
    state.zoom_typography(-100.0);
    assert_eq!(state.editor_font_size, 12.0);
    state.editor_line_spacing = 1.7;
    state.zoom_typography(4.0);
    assert_eq!(state.editor_font_size, 16.0);
    assert_eq!(
        state.editor_line_spacing, 1.7,
        "font zoom leaves spacing alone"
    );
    state.reset_typography();
    assert_eq!(state.editor_font_size, 16.0);
    assert_eq!(state.editor_line_spacing, 1.0);
    assert!(state.status.contains("实际大小"));
}

#[test]
fn preferences_roundtrip_editor_export_and_image_options() {
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!(
        "typora-rune-prefs-options-{}-{nonce}",
        std::process::id()
    ));
    let mut state = init();
    state.image_mode = ImageInsertMode::Custom;
    state.image_custom_folder = TextEdit::new("./media/${filename}.assets");
    state.image_auto_create_folder = false;
    state.image_auto_escape = false;
    state.restore_workspace = false;
    state.draft_autosave = false;
    state.editor_font_size = 21.0;
    state.editor_line_spacing = 1.8;
    state.export_follow_theme = false;
    state.export_open_after = true;
    state.restore_window_placement = false;
    state.show_status_bar = false;
    state.export_paper = "Letter".into();
    state.export_margin = "wide".into();
    state.export_default_dir = TextEdit::new("./exports");
    state.export_auto_create_dir = true;
    save_prefs_to(&dir, &state).expect("save extended preferences");

    let prefs = load_prefs_from(&dir).expect("load extended preferences");
    assert_eq!(prefs.image_mode, ImageInsertMode::Custom);
    assert_eq!(prefs.image_custom_folder, "./media/${filename}.assets");
    assert!(!prefs.image_auto_create_folder);
    assert!(!prefs.image_auto_escape);
    assert!(!prefs.restore_workspace);
    assert!(!prefs.draft_autosave);
    assert_eq!(prefs.editor_font_size, 21.0);
    assert_eq!(prefs.editor_line_spacing, 1.8);
    assert!(!prefs.export_follow_theme);
    assert!(prefs.export_open_after);
    assert!(!prefs.restore_window_placement);
    assert!(!prefs.show_status_bar);
    assert_eq!(prefs.export_paper, "Letter");
    assert_eq!(prefs.export_margin, "wide");
    assert_eq!(prefs.export_default_dir, "./exports");
    assert!(prefs.export_auto_create_dir);

    let mut restored = init();
    restored.apply_prefs(prefs);
    assert_eq!(restored.image_mode, ImageInsertMode::Custom);
    assert_eq!(
        restored.image_custom_folder.text,
        "./media/${filename}.assets"
    );
    assert!(!restored.image_auto_create_folder);
    assert!(!restored.image_auto_escape);
    assert!(!restored.restore_workspace);
    assert!(!restored.draft_autosave);
    assert_eq!(restored.editor_font_size, 21.0);
    assert_eq!(restored.editor_line_spacing, 1.8);
    assert!(!restored.export_follow_theme);
    assert!(restored.export_open_after);
    assert!(!restored.restore_window_placement);
    assert!(!restored.show_status_bar);
    assert_eq!(restored.export_paper, "Letter");
    assert_eq!(restored.export_margin, "wide");
    assert_eq!(restored.export_default_dir.text, "./exports");
    assert!(restored.export_auto_create_dir);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inline_format_commands_preserve_live_and_source_modes() {
    let actions = [
        FormatAction::Bold,
        FormatAction::Italic,
        FormatAction::Underline,
        FormatAction::Strikethrough,
        FormatAction::InlineCode,
        FormatAction::InlineMath,
        FormatAction::Comment,
    ];
    for action in actions {
        let mut state = init();
        let mut tx = Tx::default();
        state.doc_mut().text.text = "format me".into();
        state.doc_mut().text.anchor = 0;
        state.doc_mut().text.focus = 6;
        assert!(
            state.apply_format(action, &mut tx),
            "{action:?} should change text"
        );
        assert_eq!(
            state.view_mode,
            ViewMode::Live,
            "{action:?} must stay in Live mode"
        );
        assert!(state.doc().dirty);

        let mut source = init();
        let mut source_tx = Tx::default();
        source.toggle_source(&mut source_tx);
        source.doc_mut().text.text = "format me".into();
        source.doc_mut().text.anchor = 0;
        source.doc_mut().text.focus = 6;
        assert!(
            source.apply_format(action, &mut source_tx),
            "{action:?} should change source text"
        );
        assert_eq!(
            source.view_mode,
            ViewMode::Source,
            "{action:?} must stay in Source mode"
        );
    }
}

#[test]
fn workspace_confirmation_includes_current_block_and_cancel_forgets_action() {
    let mut state = init();
    let mut tx = Tx::default();
    let count = state.docs.len();
    assert!(state.begin_block(0));
    state.block_edit.text = "# still editing".into();
    state.new_doc(&mut tx);
    assert!(state.close_confirm.is_some());
    assert_eq!(state.docs.len(), count);
    assert!(state.doc().text.text.starts_with("# still editing"));
    state.cancel_close(&mut tx);
    state.request_close_active(&mut tx);
    state.discard_and_close(&mut tx);
    assert_eq!(state.docs.len(), count - 1);
}

#[test]
fn workspace_confirmation_waits_for_all_documents_before_discarding() {
    let mut state = init();
    let mut tx = Tx::default();
    let count = state.docs.len();
    state.docs[0].dirty = true;
    state.docs[1].dirty = true;
    state.new_doc(&mut tx);
    state.discard_and_close(&mut tx);
    assert!(state.close_confirm.is_some());
    assert_eq!(state.docs.len(), count);
    state.cancel_close(&mut tx);
    assert!(state.docs[0].dirty && state.docs[1].dirty);
}

#[test]
fn exit_confirmation_keeps_discarded_drafts_if_cancelled_later() {
    let mut state = init();
    let mut tx = Tx::default();
    state.docs[0].dirty = true;
    state.docs[1].dirty = true;
    assert!(!state.request_exit(ExitIntent::QuitApp, &mut tx));
    state.discard_and_close(&mut tx);
    assert!(state.close_confirm.is_some());
    state.cancel_close(&mut tx);
    assert!(state.docs[0].dirty && state.docs[1].dirty);
    assert!(state.close_confirm.is_none());
}

#[test]
fn saved_workspace_confirmation_resumes_the_original_operation() {
    let mut state = init();
    let mut tx = Tx::default();
    let file = std::env::temp_dir().join(format!("rune-confirm-save-{}.md", std::process::id()));
    state.docs[1].path = Some(file.clone());
    state.docs[1].text.text = "save the inactive document".into();
    state.docs[1].dirty = true;
    let count = state.docs.len();
    state.new_doc(&mut tx);
    state.save_and_close(&mut tx);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "save the inactive document");
    std::fs::remove_file(file).unwrap();
    assert!(state.close_confirm.is_none());
    assert_eq!(state.docs.len(), count + 1);
    assert!(state.doc().path.is_none());
}

#[test]
fn failed_exit_save_keeps_the_document_and_confirmation() {
    let mut state = init();
    let mut tx = Tx::default();
    state.doc_mut().path = Some(std::env::temp_dir());
    state.doc_mut().dirty = true;
    assert!(!state.request_exit(ExitIntent::CloseWindow, &mut tx));
    state.save_and_close(&mut tx);
    assert!(state.close_confirm.is_some());
    assert!(state.doc().dirty);
    assert!(state.status.contains("保存失败"));
}


#[test]
fn exit_confirmation_requests_the_right_shell_action_only_after_last_answer() {
    for (intent, expected) in [
        (ExitIntent::CloseWindow, rune::Shell::Close),
        (ExitIntent::QuitApp, rune::Shell::Quit),
    ] {
        let mut state = init();
        let mut tx = Tx::default();
        state.docs[0].dirty = true;
        state.docs[1].dirty = true;
        assert!(!state.request_exit(intent, &mut tx));
        assert_eq!(tx.requested().shell(), None);
        state.discard_and_close(&mut tx);
        assert_eq!(tx.requested().shell(), None);
        assert_eq!(state.close_confirm.as_ref().unwrap().doc_id, state.docs[1].id);
        state.discard_and_close(&mut tx);
        assert_eq!(tx.requested().shell(), Some(expected));
        assert!(state.close_confirm.is_none());
        assert!(state.docs.iter().all(|doc| !doc.dirty));
    }
}

#[test]
fn exit_save_as_targets_the_prompted_document_and_ignores_cancelled_answers() {
    let mut state = init();
    let mut tx = Tx::default();
    let id = state.docs[1].id;
    state.docs[1].path = None;
    state.docs[1].dirty = true;
    state.docs[1].text.text = "untitled, not active".into();
    let path = std::env::temp_dir().join(format!("rune-exit-save-as-{}.md", std::process::id()));
    assert!(!state.request_exit(ExitIntent::QuitApp, &mut tx));
    state.save_and_close(&mut tx);
    assert_eq!(tx.requested().shell(), None);
    state.cancel_close(&mut tx);
    state.save_confirmed_document(id, path.clone(), &mut tx);
    assert!(!path.exists());
    assert!(state.docs[1].dirty);

    let mut tx = Tx::default();
    assert!(!state.request_exit(ExitIntent::QuitApp, &mut tx));
    state.save_confirmed_document(id, path.clone(), &mut tx);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "untitled, not active");
    std::fs::remove_file(path).unwrap();
    assert_eq!(tx.requested().shell(), Some(rune::Shell::Quit));
}

#[test]
fn exit_does_not_replace_unsupported_markdown_with_the_rich_buffer() {
    let mut state = init();
    let mut tx = Tx::default();
    let markdown = "see [this](example.md) and $x$";
    state.doc_mut().text.text = markdown.into();
    assert!(state.begin_block(0));
    assert!(!state.active_block_is_rich());
    state.block_visual = TextEdit::new("stale text").rich();
    assert!(state.request_exit(ExitIntent::CloseWindow, &mut tx));
    assert_eq!(state.doc().text.text, markdown);
}

#[test]
fn rich_editor_menu_format_uses_visible_selection_and_preserves_unsaved_text() {
    let mut state = init();
    let mut tx = Tx::default();
    state.doc_mut().text.text = "hello world".into();
    assert!(state.begin_block(0));
    assert!(state.active_block_is_rich());
    state.block_visual.set_selection(6, 11);
    state.block_visual.insert("世界");
    state.block_visual.set_selection(6, 6);
    assert!(state.apply_format(FormatAction::Italic, &mut tx));
    assert!(state.active_block_is_rich());
    assert_eq!(state.block_visual.text, "hello 世界");
    assert_eq!(markdown_from_rich_edit(&state.block_visual), "hello *世界*");
    assert!(state.commit_block());
    assert_eq!(state.doc().text.text, "hello *世界*");
}

#[test]
fn rich_editor_menu_cut_and_paste_use_visible_selection() {
    let mut state = init();
    let mut tx = Tx::default();
    state.doc_mut().text.text = "**hello** world".into();
    assert!(state.begin_block(0));
    state.block_visual.set_selection(6, 11);
    assert!(state.edit_cut(&mut tx));
    assert!(state.insert_plain_text_at_caret("世界", &mut tx));
    assert!(state.active_block_is_rich());
    assert_eq!(state.block_visual.text, "hello 世界");
    assert!(state.commit_block());
    assert_eq!(state.doc().text.text, "**hello** 世界");
}

#[test]
fn rich_editor_commit_maps_utf8_selection_to_markdown_source() {
    let mut state = init();
    state.doc_mut().text.text = "前 **世界** 后".into();
    assert!(state.begin_block(0));
    let start = "前 ".len();
    state.block_visual.set_selection(start, start + "世界".len());
    assert!(!state.commit_block());
    assert_eq!(state.doc().text.selected(), "世界");
}

#[test]
fn rich_editor_structural_command_preserves_live_changes() {
    let mut state = init();
    let mut tx = Tx::default();
    state.doc_mut().text.text = "hello world".into();
    assert!(state.begin_block(0));
    state.block_visual.set_selection(6, 11);
    state.block_visual.insert("世界");
    assert!(state.apply_format(FormatAction::Heading(2), &mut tx));
    assert_eq!(state.doc().text.text, "## hello 世界");
}

#[test]
fn rich_editor_inline_mark_commands_toggle_current_word_without_raw_markers() {
    for (action, expected) in [
        (FormatAction::Bold, "**hello** world"),
        (FormatAction::Italic, "*hello* world"),
        (FormatAction::Underline, "<u>hello</u> world"),
        (FormatAction::Strikethrough, "~~hello~~ world"),
        (FormatAction::InlineCode, "`hello` world"),
    ] {
        let mut state = init();
        let mut tx = Tx::default();
        state.doc_mut().text.text = "hello world".into();
        assert!(state.begin_block(0));
        state.block_visual.set_selection(2, 2);
        assert!(state.apply_format(action, &mut tx));
        assert!(state.active_block_is_rich());
        assert_eq!(state.block_visual.text, "hello world");
        assert_eq!(markdown_from_rich_edit(&state.block_visual), expected);
        assert!(state.apply_format(action, &mut tx));
        assert_eq!(markdown_from_rich_edit(&state.block_visual), "hello world");
    }
}

#[test]
fn rich_editor_shortcut_at_whitespace_arms_typing_style() {
    let mut state = init();
    let mut tx = Tx::default();
    state.doc_mut().text.text = "hello  world".into();
    assert!(state.begin_block(0));
    state.block_visual.set_selection(6, 6);
    assert!(state.apply_format(FormatAction::Italic, &mut tx));
    state.block_visual.insert("新词");
    assert_eq!(state.block_visual.text, "hello 新词 world");
    assert_eq!(markdown_from_rich_edit(&state.block_visual), "hello *新词* world");
}

#[test]
fn rich_editor_saves_new_text_and_marks_to_disk() {
    let mut state = init();
    let mut tx = Tx::default();
    let path = std::env::temp_dir().join(format!("rune-rich-save-{}.md", std::process::id()));
    let original = "前 **世界** 后\n\n[链接](example.md)";
    std::fs::write(&path, original).unwrap();
    state.doc_mut().path = Some(path.clone());
    state.doc_mut().text.text = original.into();
    assert!(state.begin_block(0));
    state.block_visual.set_selection("前 ".len(), "前 世界".len());
    state.block_visual.insert("你好");
    state.save(&mut tx);
    assert!(!state.doc().dirty);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), state.doc().text.text);
    assert!(state.doc().text.text.ends_with("\n\n[链接](example.md)"));
    assert!(state.doc().text.text.contains("你好"));
    std::fs::remove_file(path).unwrap();
}

#[test]
fn rich_editor_clear_format_removes_only_selected_visible_marks() {
    let mut state = init();
    let mut tx = Tx::default();
    state.doc_mut().text.text = "**hello world** and *again*".into();
    assert!(state.begin_block(0));
    state.block_visual.set_selection(0, 5);
    assert!(state.apply_format(FormatAction::ClearFormat, &mut tx));
    assert!(state.active_block_is_rich());
    assert_eq!(state.block_visual.text, "hello world and again");
    assert!(!state.block_visual.marks().iter().any(|mark| mark.start < 5));
    assert!(state.block_visual.marks().iter().any(|mark| mark.mark == Mark::Bold && mark.end == 11));
    assert!(state.block_visual.marks().iter().any(|mark| mark.mark == Mark::Italic));
    assert!(state.undo(&mut tx));
    assert_eq!(markdown_from_rich_edit(&state.block_visual), "**hello world** and *again*");
}

#[test]
fn simple_strike_survives_reopening_as_rich_text() {
    let mut state = init();
    let mut tx = Tx::default();
    state.doc_mut().text.text = "hello world".into();
    assert!(state.begin_block(0));
    state.block_visual.set_selection(0, 5);
    assert!(state.apply_format(FormatAction::Strikethrough, &mut tx));
    assert!(state.commit_block());
    assert_eq!(state.doc().text.text, "~~hello~~ world");
    assert!(state.begin_block(0));
    assert!(state.active_block_is_rich());
    assert_eq!(state.block_visual.text, "hello world");
    assert!(state.block_visual.marks().iter().any(|mark| mark.mark == Mark::Strike));
}

#[test]
fn line_prefix_commands_keep_multibyte_selection_boundaries() {
    for live in [false, true] {
        let mut state = init();
        let mut tx = Tx::default();
        state.doc_mut().text.text = "第一行\n第二行".into();
        if live {
            assert!(state.begin_block(0));
            state.block_edit.text = "第一行\n新一行".into();
            state.block_edit.set_selection(0, state.block_edit.text.len());
        } else {
            state.view_mode = ViewMode::Source;
            let len = state.doc().text.text.len();
            state.select(0, len);
        }
        assert!(state.apply_format(FormatAction::Quote, &mut tx));
        if live { state.commit_block(); }
        assert!(state.doc().text.text.starts_with("> 第一行\n> "));
    }
}

#[test]
fn math_block_command_wraps_selected_content_with_blank_line_boundaries() {
    let mut state = init();
    let mut tx = Tx::default();
    state.doc_mut().text.text = "前文\nx+y\n后文".into();
    let start = "前文\n".len();
    state.select(start, start + 3);
    assert!(state.apply_format(FormatAction::MathBlock, &mut tx));
    assert_eq!(state.doc().text.text, "前文\n\n$$\nx+y\n$$\n\n后文");
    assert_eq!(state.doc().text.selected(), "x+y");
}

#[test]
fn task_status_nested_ordered_and_non_task_lines_preserve_surroundings() {
    let mut state = init();
    let mut tx = Tx::default();
    let original = "- [x] parent\n  1. [ ] 子项\n  - ordinary [x] text\n\nordinary [x] text\n\n```md\n- [ ] example\n```";
    state.doc_mut().text = TextEdit::new(original);
    state.reset_history();
    let child = original.find("子项").unwrap();
    state.select(child, child);
    assert!(state.task_at_caret());
    assert!(state.apply_format(FormatAction::TaskComplete, &mut tx));
    let checked = original.replacen("1. [ ]", "1. [x]", 1);
    assert_eq!(state.doc().text.text, checked);
    assert_eq!(state.doc().text.focus, child);
    assert!(state.apply_format(FormatAction::TaskIncomplete, &mut tx));
    assert_eq!(state.doc().text.text, original);
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, checked);
    assert!(state.undo(&mut tx));
    assert_eq!(state.doc().text.text, original);
}

#[test]
fn task_status_rejects_non_task_lines_and_fenced_examples() {
    let mut state = init();
    let mut tx = Tx::default();
    let original = "- [x] parent\n  - ordinary [x] text\n\nordinary [x] text\n\n```md\n- [x] example\n```";
    state.doc_mut().text = TextEdit::new(original);
    state.reset_history();
    for needle in ["ordinary [x] text", "\nordinary [x] text", "example"] {
        let caret = original.find(needle).unwrap() + needle.len();
        state.select(caret, caret);
        assert!(!state.task_at_caret(), "{needle}");
        assert!(!state.apply_format(FormatAction::TaskIncomplete, &mut tx), "{needle}");
        assert_eq!(state.doc().text.text, original);
    }
}

#[test]
fn task_status_accepts_checked_uppercase_without_editing_and_preserves_selection() {
    let mut state = init();
    let mut tx = Tx::default();
    let original = "* [X] 中文";
    state.doc_mut().text = TextEdit::new(original);
    state.reset_history();
    let start = original.find("中文").unwrap();
    state.select(start, original.len());
    assert!(state.task_at_caret());
    assert!(!state.apply_format(FormatAction::TaskComplete, &mut tx));
    assert_eq!(state.doc().text.text, original);
    assert!(state.apply_format(FormatAction::TaskIncomplete, &mut tx));
    assert_eq!(state.doc().text.text, "* [ ] 中文");
    assert_eq!(state.selection_range(), start..original.len());
}

#[test]
fn task_status_agrees_with_markdown_parser_on_indented_code_and_quoted_tasks() {
    let mut state = init();
    let mut tx = Tx::default();
    for original in ["    - [x] code", "- [x] parent\n\n  ```md\n  - [x] code\n  ```"] {
        state.doc_mut().text = TextEdit::new(original);
        let caret = original.find("code").unwrap();
        state.select(caret, caret);
        assert!(!state.task_at_caret(), "{original}");
        assert!(!state.apply_format(FormatAction::TaskIncomplete, &mut tx));
        assert_eq!(state.doc().text.text, original);
    }
    let original = "> - [ ] 引用中的任务";
    state.doc_mut().text = TextEdit::new(original);
    let caret = original.find("引用").unwrap();
    state.select(caret, caret);
    assert!(state.task_at_caret());
    assert!(state.apply_format(FormatAction::TaskComplete, &mut tx));
    assert_eq!(state.doc().text.text, "> - [x] 引用中的任务");
}

#[test]
fn line_move_respects_multiline_selection_crlf_and_boundaries() {
    let mut s = init();
    let mut tx = Tx::default();
    let original = "一\r\n二\r\n三\r\n四";
    s.doc_mut().text = TextEdit::new(original);
    let a = original.find("二").unwrap();
    let b = original.find("四").unwrap();
    s.select(a,b);
    assert!(s.move_selected_lines(false, &mut tx));
    assert_eq!(s.doc().text.text, "二\r\n三\r\n一\r\n四");
    assert!(!s.move_selected_lines(false, &mut tx));
    assert!(s.undo(&mut tx));
    assert_eq!(s.doc().text.text, original);
    let end = original.len();
    s.select(end,end);
    assert!(!s.move_selected_lines(true, &mut tx));
}

#[test]
fn read_only_blocks_document_mutation_even_through_dispatchers() {
    let mut s = init();
    let mut tx = Tx::default();
    let original = "- [ ] 任务\n正文";
    s.doc_mut().text = TextEdit::new(original);
    s.select(4,4);
    s.toggle_read_only(&mut tx);
    assert!(s.read_only);
    assert!(!s.begin_block(0));
    assert!(!s.apply_format(FormatAction::Bold, &mut tx));
    assert!(!s.insert_plain_text_at_caret("坏", &mut tx));
    assert!(!s.delete_at_caret(&mut tx));
    s.toggle_task(2, true);
    assert_eq!(s.doc().text.text, original);
    s.open_find(&mut tx, true);
    assert!(!s.replace_open);
    assert_eq!(s.replace_all(&mut tx), 0);
    s.toggle_read_only(&mut tx);
    assert!(!s.read_only);
    assert!(s.insert_plain_text_at_caret("好", &mut tx));
}

#[test]
fn edit_menu_delete_and_selection_preserve_unicode_and_undo() {
    let mut s = init();
    let mut tx = Tx::default();
    let original = "甲乙\n丙丁";
    s.doc_mut().text = TextEdit::new(original);
    s.select(0,0);
    assert!(s.delete_at_caret(&mut tx));
    assert_eq!(s.doc().text.text, "乙\n丙丁");
    assert!(s.undo(&mut tx));
    assert_eq!(s.doc().text.text, original);
    s.select("甲乙\n".len(), "甲乙\n".len());
    s.select_current_line();
    assert_eq!(s.doc().text.selected(), "丙丁");
    assert!(s.delete_at_caret(&mut tx));
    assert_eq!(s.doc().text.text, "甲乙\n");
}

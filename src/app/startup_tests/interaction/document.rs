//! Caret, shortcuts and whitespace in the normal editor and the literal source view.
use super::*;

fn sample() -> String {
    format!(
        "\n\n\n\nasdasdd{}asd\n\n\n\nasd{}",
        "\n".repeat(10),
        "\n".repeat(8)
    )
}

fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect
}

fn click_at(rt: &mut Runtime<State>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    frame(rt);
}

#[test]
fn source_temporarily_hides_sidebar_and_highlights_literal_line() {
    for scale in [1.0, 1.25, 2.0] {
        let mut rt = desktop_at((1040.0, 900.0), scale);
        let md = sample();
        let at = md.rfind("asd").unwrap() + 3;
        rt.update(|s, tx| {
            s.sidebar_open = true;
            s.sidebar_tab = SidebarTab::Outline;
            s.doc_mut().text = TextEdit::new(&md);
            s.doc_mut().text.set_selection(at, at);
            s.toggle_source(tx);
        });
        frame(&mut rt);
        assert_eq!(focus(&rt).as_deref(), Some("source-editor"));
        assert!(rt.find("sidebar").is_none() && rt.find("sidebar-resizer").is_none());
        assert!(rt.find("footer-sidebar").is_none());
        let [x, y, w, _] = rect(&rt, "source-editor");
        assert!(x > 45.0 && x + w < 1020.0 && y > 60.0, "{x} {y} {w}");
        let [_, active_y, _, line_h] = rect(&rt, "source-active-line");
        assert!(
            (active_y - y - 18.0 * line_h).abs() < 3.0,
            "{active_y} {y} {line_h}"
        );
        for line in [1, 10, 19, 20, 27] {
            let [_, top, _, height] = rect(&rt, &format!("source-number-{line}"));
            assert!(
                (top + height / 2.0 - y - (line as f32 - 0.5) * line_h).abs() < 3.0,
                "{line}"
            );
        }
        assert!(rt.find("source-number-9").is_none());
        press(&mut rt, Key::Down);
        assert!((rect(&rt, "source-active-line")[1] - active_y - line_h).abs() < 2.0);
        rt.click("footer-source");
        frame(&mut rt);
        assert_eq!(rt.state.view_mode, ViewMode::Live);
        assert!(rt.find("sidebar").is_some());
        assert_eq!(rt.state.sidebar_tab, SidebarTab::Outline);
        assert_eq!(rt.state.doc().text.text, md);
        assert!(!rt.state.doc().dirty);
    }
}

#[test]
fn source_ignores_inline_formatting_but_selects_edits_and_undoes() {
    let mut rt = desktop(1.25);
    let md = "开头\n\n*asd*\n\n尾部";
    rt.update(|s, tx| {
        s.sidebar_open = false;
        s.doc_mut().text = TextEdit::new(md);
        s.doc_mut()
            .text
            .set_selection(1 + "开头\n\n".len(), "开头\n\n*asd".len());
        s.toggle_source(tx);
    });
    frame(&mut rt);
    let selection = rt.state.selection_range();
    for (key, shift) in [
        ('i', false),
        ('b', false),
        ('u', false),
        ('k', false),
        ('m', false),
        ('`', true),
        ('[', true),
        (']', true),
        ('x', true),
        ('=', false),
        ('0', false),
        ('1', false),
    ] {
        shortcut(&mut rt, key, shift);
        assert_eq!(rt.state.doc().text.text, md, "{key}");
        assert_eq!(rt.state.selection_range(), selection);
        assert!(rt.state.undo_stack.is_empty());
        assert!(!rt.state.doc().dirty);
    }
    shortcut(&mut rt, 'a', false);
    assert_eq!(rt.state.selection_range(), 0..md.len());
    type_text(&mut rt, "改写");
    assert_eq!(rt.state.doc().text.text, "改写");
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.doc().text.text, md);
    shortcut(&mut rt, '/', false);
    assert!(rt.find("sidebar").is_none());
}

#[test]
fn live_implicit_italic_preserves_caret_and_enter_preserves_word() {
    let mut rt = edit_paragraph("asd\n\n尾段", 3);
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.current_markdown(), "*asd*\n\n尾段");
    assert_eq!(rt.state.block_visual.range(), (3, 3));
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.current_markdown(), "*asd*\n\n\n\n尾段");
    type_text(&mut rt, "下一段");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.doc().text.text, "*asd*\n\n下一段\n\n尾段");
}

#[test]
fn live_select_all_replaces_every_paragraph_and_undo_restores_pending_text() {
    let mut rt = edit_paragraph("第一段\n\n第二段\n\n第三段", "第一段".len());
    type_text(&mut rt, "！");
    let original = rt.state.current_markdown().into_owned();
    shortcut(&mut rt, 'a', false);
    type_text(&mut rt, "替换全部");
    assert_eq!(rt.state.current_markdown(), "替换全部");
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.current_markdown(), original);
    press(&mut rt, Key::Escape);
    shortcut(&mut rt, 'a', false);
    press(&mut rt, Key::Backspace);
    assert_eq!(rt.state.current_markdown(), "");
    type_text(&mut rt, "重写");
    assert_eq!(rt.state.current_markdown(), "重写");
}

#[test]
fn live_margins_exit_and_clicking_a_different_paragraph_uses_the_hit_offset() {
    let mut rt = edit_paragraph("first\n\nsecond", 5);
    type_text(&mut rt, "!");
    let [x, y, w, _] = rect(&rt, "block-editor");
    click_at(&mut rt, x - 14.0, y + 8.0);
    assert!(rt.state.editing_block.is_none() && rt.state.writing_doc.is_none());
    assert_eq!(rt.state.doc().text.text, "first!\n\nsecond");
    assert!(focus(&rt).is_none());
    let [_, top, _, h] = rect(&rt, "edit-block-1");
    click_at(&mut rt, x + 0.5, top + h / 2.0);
    type_text(&mut rt, "X");
    assert_eq!(rt.state.current_markdown(), "first!\n\nXsecond");
    click_at(&mut rt, x + w + 14.0, top);
    assert!(focus(&rt).is_none());
    assert_eq!(rt.state.doc().text.text, "first!\n\nXsecond");
}

#[test]
fn live_blank_rows_keep_their_hit_coordinates_after_escape_save_and_reopen() {
    let profile = Profile::new();
    let path = profile.0.join("paragraphs.md");
    let md = sample();
    std::fs::write(&path, &md).unwrap();
    for scale in [1.0, 1.25, 2.0] {
        let mut rt = desktop_at((920.0, 940.0), scale);
        rt.update(|s, tx| {
            s.sidebar_open = false;
            s.open_path(path.clone(), tx);
        });
        frame(&mut rt);
        let at = md.find("asdasdd").unwrap() + 7 + 4;
        let [x, y, _, h] = rt.text_line("writing-editor", at).expect("blank line").rect;
        click_at(&mut rt, x + 1.0, y + h / 2.0);
        assert_eq!(focus(&rt).as_deref(), Some("writing-editor"));
        assert_eq!(rt.state.doc().text.focus, at);
        for n in 1..=4 {
            press(&mut rt, Key::Enter);
            assert_eq!(rt.state.doc().text.focus, at + n);
            let next = rt.text_line("writing-editor", at + n).unwrap();
            assert!((next.rect[1] - y - h * n as f32).abs() < 2.0);
        }
        press(&mut rt, Key::Up);
        press(&mut rt, Key::Up);
        assert_eq!(rt.state.doc().text.focus, at + 2);
        type_text(&mut rt, "  中文  ");
        let mut expected = md.clone();
        expected.insert_str(at, "\n\n  中文  \n\n");
        assert_eq!(rt.state.current_markdown(), expected);
        press(&mut rt, Key::Escape);
        assert!(focus(&rt).is_none());
        assert_eq!(rt.state.doc().text.text, expected);
        let actual = rt
            .text_line("writing-editor", expected.rfind("asd").unwrap())
            .unwrap();
        assert!((actual.rect[1] - y - h * 14.0).abs() < 3.0);
        shortcut(&mut rt, 's', false);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
        let restored = restore_session(None, Some(path.clone()));
        assert_eq!(restored.doc().text.text, expected);
        std::fs::write(&path, &md).unwrap();
    }
}

#[test]
fn live_empty_page_allows_repeated_returns_and_silent_italic_on_the_last_duplicate() {
    let mut rt = desktop(1.25);
    for _ in 0..4 {
        press(&mut rt, Key::Enter);
    }
    type_text(&mut rt, "asdasdd");
    for _ in 0..10 {
        press(&mut rt, Key::Enter);
    }
    type_text(&mut rt, "asd");
    for _ in 0..4 {
        press(&mut rt, Key::Enter);
    }
    type_text(&mut rt, "asd");
    for _ in 0..8 {
        press(&mut rt, Key::Enter);
    }
    assert_eq!(rt.state.current_markdown(), sample());
    for _ in 0..8 {
        press(&mut rt, Key::Up);
    }
    press(&mut rt, Key::End);
    shortcut(&mut rt, 'i', false);
    let mut md = sample();
    let start = md.rfind("asd").unwrap();
    md.replace_range(start..start + 3, "*asd*");
    assert_eq!(rt.state.current_markdown(), md);
    assert_eq!(rt.state.doc().text.range(), (start + 5, start + 5));
    shortcut(&mut rt, '/', false);
    assert_eq!(rt.state.selection_range(), start + 5..start + 5);
    shortcut(&mut rt, '/', false);
    assert_eq!(focus(&rt).as_deref(), Some("writing-editor"));
    press(&mut rt, Key::Enter);
    type_text(&mut rt, "继续");
    md.insert_str(start + 5, "\n继续");
    assert_eq!(rt.state.current_markdown(), md);
}

#[test]
fn arrows_cross_an_empty_row_in_both_directions_without_mutating_text() {
    let mut rt = edit_paragraph("前文\n\n后文", 0);
    press(&mut rt, Key::Down);
    assert_eq!(rt.state.block_range, Some(7..7));
    press(&mut rt, Key::Down);
    assert_eq!(rt.state.block_visual.text, "后文");
    press(&mut rt, Key::Up);
    assert_eq!(rt.state.block_range, Some(7..7));
    press(&mut rt, Key::Up);
    assert_eq!(rt.state.block_visual.text, "前文");
    assert_eq!(rt.state.current_markdown(), "前文\n\n后文");
    assert!(!rt.state.doc().dirty);
}

#[test]
fn dragging_a_rendered_word_then_typing_edits_that_occurrence_only() {
    let mut rt = desktop(1.25);
    let original = "# 标题\n\nsame\n\nsame";
    rt.update(|s, _| s.doc_mut().text = TextEdit::new(original));
    frame(&mut rt);
    let [x, y, _, h] = rect(&rt, "edit-block-2");
    let y = y + h * 0.5;
    rt.pointer_move(x + 65.0, y);
    rt.pointer_down(x + 65.0, y);
    rt.pointer_move(x + 22.0, y);
    frame(&mut rt);
    rt.pointer_move(x + 0.25, y);
    frame(&mut rt);
    rt.pointer_up(x + 0.25, y);
    frame(&mut rt);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    assert_eq!(rt.state.block_visual.selected(), "same");
    assert_eq!(rt.state.block_visual.focus, 0);
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.current_markdown(), "# 标题\n\nsame\n\n*same*");
    type_text(&mut rt, "替换");
    assert_eq!(rt.state.current_markdown(), "# 标题\n\nsame\n\n*替换*");
}

#[test]
fn switching_paragraphs_places_caret_at_pointer_even_after_a_pending_split() {
    let mut rt = edit_paragraph("first\n\nsecond", 5);
    type_text(&mut rt, "\n\nextra");
    let [x, y, _, h] = rect(&rt, "block-1");
    click_at(&mut rt, x + 0.5, y + h / 2.0);
    type_text(&mut rt, "新");
    assert_eq!(rt.state.current_markdown(), "first\n\nextra\n\n新second");
}

#[test]
fn source_wraps_keep_numbers_and_active_line_on_the_correct_visual_row() {
    let mut rt = desktop_at((700.0, 640.0), 1.25);
    let raw = format!("{}\r\n下一行\r\n", "中文 wrap ".repeat(28));
    let at = raw.find("下一行").unwrap();
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new(&raw);
        s.doc_mut().text.set_selection(at, at);
        s.toggle_source(tx);
    });
    frame(&mut rt);
    let y = rt.text_line("source-editor", at).unwrap().rect[1];
    assert!((rect(&rt, "source-active-line")[1] - y).abs() < 2.0);
    assert!((rect(&rt, "source-number-2")[1] - y).abs() < 2.0);
    assert!(y - rect(&rt, "source-number-1")[1] > 40.0);
    assert!(rt.find("source-number-4").is_none());
}

#[test]
fn heading_followed_by_multiple_blank_rows_keeps_clickable_space_after_editing() {
    let mut rt = desktop(1.25);
    let md = "# Heading\n\n\n\n\nParagraph\n\n- tail";
    rt.update(|s, _| s.doc_mut().text = TextEdit::new(md));
    frame(&mut rt);
    let [x, y, _, h] = rect(&rt, "block-gap-1");
    assert!(h >= 95.0, "the four blank rows took only {h} points");
    click_at(&mut rt, x + 4.0, y + h * 0.39);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    assert_eq!(rt.state.block_range, Some(11..11));
    type_text(&mut rt, "插入");
    press(&mut rt, Key::Escape);
    assert_eq!(
        rt.state.current_markdown(),
        "# Heading\n\n插入\n\n\nParagraph\n\n- tail"
    );
    assert!(rt.find("heading-0").is_some());
    assert!(rect(&rt, "block-gap-2")[3] > 45.0);
}

#[test]
fn empty_document_can_arm_italic_then_type_without_losing_focus() {
    let mut rt = desktop(1.0);
    shortcut(&mut rt, 'i', false);
    type_text(&mut rt, "中文");
    assert_eq!(rt.state.current_markdown(), "*中文*");
    press(&mut rt, Key::Enter);
    type_text(&mut rt, "下一段");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.current_markdown(), "*中文*\n\n下一段");
}

#[test]
fn live_cross_paragraph_drag_can_replace_the_selected_range() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| s.doc_mut().text = TextEdit::new("first\n\nsecond\n\nthird"));
    frame(&mut rt);
    let [x, y, _, h] = rect(&rt, "edit-block-0");
    let [_, end, _, _] = rect(&rt, "edit-block-1");
    rt.pointer_move(x + 0.25, y + 0.5 * h);
    rt.pointer_down(x + 0.25, y + 0.5 * h);
    rt.pointer_move(x + 30.0, y + h);
    frame(&mut rt);
    rt.pointer_move(x + 72.0, end + 0.5 * h);
    frame(&mut rt);
    rt.pointer_up(x + 72.0, end + 0.5 * h);
    frame(&mut rt);
    type_text(&mut rt, "覆盖");
    assert_eq!(rt.state.current_markdown(), "覆盖\n\nthird");
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.current_markdown(), "first\n\nsecond\n\nthird");
}

#[test]
fn source_long_document_reveals_caret_and_keeps_gutter_in_sync() {
    let mut rt = desktop_at((740.0, 520.0), 1.5);
    let md = (1..=160)
        .map(|n| format!("第 {n} 行"))
        .collect::<Vec<_>>()
        .join("\n");
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new(&md);
        s.doc_mut().text.set_selection(0, 0);
        s.toggle_source(tx);
    });
    frame(&mut rt);
    rt.key(KeyEvent {
        key: Key::End,
        mods: Mods {
            ctrl: true,
            ..Default::default()
        },
    });
    frame(&mut rt);
    assert_eq!(rt.state.doc().text.focus, md.len());
    let line = rt.text_line("source-editor", md.len()).unwrap();
    assert!(
        line.rect[1] > 24.0 && line.rect[1] + line.rect[3] <= 495.0,
        "{line:?}"
    );
    assert!((rect(&rt, "source-number-160")[1] - line.rect[1]).abs() < 2.0);
    assert!((rect(&rt, "source-active-line")[1] - line.rect[1]).abs() < 2.0);
}

#[test]
fn page_emphasis_does_not_pair_stars_across_paragraphs() {
    let mut rt = desktop(1.25);
    type_text(&mut rt, "*before*\n\n中文\n\n*after*");
    let at = "*before*\n\n中文".len();
    rt.update(|s, _| s.doc_mut().text.set_selection(at, at));
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.current_markdown(), "*before*\n\n*中文*\n\n*after*");
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.current_markdown(), "*before*\n\n中文\n\n*after*");
    assert_eq!(rt.state.selection_range(), at..at);
}

#[test]
fn select_all_copy_and_multi_line_emphasis_preserve_authored_spacing() {
    let mut rt = desktop(1.0);
    let original = "\n\nfirst\n\n\n  第二行  \n\n";
    type_text(&mut rt, original);
    shortcut(&mut rt, 'a', false);
    shortcut(&mut rt, 'c', false);
    assert_eq!(rt.take_copy_request().unwrap().content().text(), original);
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.current_markdown(), "\n\n*first*\n\n\n  *第二行*  \n\n");
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.current_markdown(), original);
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.current_markdown(), "\n\n*first*\n\n\n  *第二行*  \n\n");
}

#[test]
fn multi_line_emphasis_does_not_rewrite_structural_markers_or_code() {
    let mut rt = desktop(1.25);
    let original = "# Title\n\nbody\n\n```rust\nfn main() {}\n```\n\n- [ ] task\n";
    type_text(&mut rt, original);
    shortcut(&mut rt, 'a', false);
    shortcut(&mut rt, 'i', false);
    assert_eq!(
        rt.state.current_markdown(),
        "# *Title*\n\n*body*\n\n```rust\nfn main() {}\n```\n\n- [ ] *task*\n"
    );
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.current_markdown(), original);
}

#[test]
fn switching_back_after_source_typing_restores_a_live_caret() {
    let mut rt = desktop(1.25);
    rt.update(|s, _| s.doc_mut().text = TextEdit::new("first\n\nsecond"));
    frame(&mut rt);
    shortcut(&mut rt, '/', false);
    press(&mut rt, Key::End);
    type_text(&mut rt, "中");
    shortcut(&mut rt, '/', false);
    type_text(&mut rt, "文");
    assert_eq!(rt.state.current_markdown(), "first\n\nsecond中文");
}

#[test]
fn live_selection_survives_a_source_round_trip_and_typing_is_undoable() {
    let mut rt = edit_paragraph("首段\n\n尾段", 0);
    shortcut(&mut rt, 'a', false);
    shortcut(&mut rt, '/', false);
    shortcut(&mut rt, '/', false);
    type_text(&mut rt, "替换选区");
    assert_eq!(rt.state.current_markdown(), "替换选区");
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.current_markdown(), "首段\n\n尾段");
}

#[test]
fn implicit_emphasis_keeps_the_caret_after_the_closing_star_in_source() {
    let mut rt = edit_paragraph("asd", 3);
    shortcut(&mut rt, 'i', false);
    shortcut(&mut rt, '/', false);
    assert_eq!(rt.state.selection_range(), 5..5);
    type_text(&mut rt, "!");
    assert_eq!(rt.state.current_markdown(), "*asd*!");
}

#[test]
fn arrow_navigation_retains_the_preferred_column_across_blank_rows() {
    let mut rt = edit_paragraph("ab甲\n\ncd乙", 2);
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Down);
    assert_eq!(rt.state.block_visual.range(), (2, 2));
    type_text(&mut rt, "字");
    assert_eq!(rt.state.current_markdown(), "ab甲\n\ncd字乙");
}

#[test]
fn footer_hints_are_dismissed_and_source_preserves_the_sidebar_preference() {
    let mut rt = desktop(1.25);
    hover(&mut rt, "footer-sidebar");
    assert_eq!(rt.state.footer_hint, Some("显示 / 隐藏侧边栏"));
    hover(&mut rt, "footer-source");
    assert_eq!(rt.state.footer_hint, Some("启用源代码模式"));
    rt.click("footer-source");
    frame(&mut rt);
    assert!(!rt.state.sidebar_visible());
    assert!(rt.state.sidebar_open);
    shortcut(&mut rt, 'l', true);
    shortcut(&mut rt, '/', false);
    move_pointer(&mut rt, 700.0, 150.0);
    assert!(rt.state.sidebar_visible());
    assert_eq!(rt.state.footer_hint, None);
}

#[test]
fn ordinary_paragraph_gap_is_editable_and_top_padding_is_not_a_hit() {
    let mut rt = desktop(1.25);
    rt.update(|s, _| s.doc_mut().text = TextEdit::new("first\n\nsecond"));
    frame(&mut rt);
    let [x, y, _, h] = rect(&rt, "edit-block-0");
    let bottom = rect(&rt, "edit-block-1")[1];
    click_at(&mut rt, x + 3.0, y - 14.0);
    assert!(rt.state.editing_block.is_none());
    click_at(&mut rt, x + 3.0, (y + h + bottom) / 2.0);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    type_text(&mut rt, "middle");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.current_markdown(), "first\nmiddle\nsecond");
    let middle = rt.text_line("writing-editor", 6).unwrap();
    let last = rt.text_line("writing-editor", 13).unwrap();
    assert!((middle.rect[1] + middle.rect[3] - last.rect[1]).abs() < 1.0);
}

#[test]
fn source_edit_after_live_italic_toggles_back_without_eating_an_emoji() {
    let mut rt = edit_paragraph("前 abc 👩‍💻", "前 abc".len());
    shortcut(&mut rt, 'i', false);
    shortcut(&mut rt, 'i', false);
    type_text(&mut rt, "插入");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.doc().text.text, "前 abc插入 👩‍💻");
    shortcut(&mut rt, '/', false);
    shortcut(&mut rt, 'a', false);
    shortcut(&mut rt, 'i', false);
    assert_eq!(rt.state.doc().text.selected(), "前 abc插入 👩‍💻");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn source_menus_match_disabled_shortcuts_and_keep_select_all() {
    let mut rt = desktop_at((1360.0, 1225.0), 1.25);
    type_text(&mut rt, "some text");
    shortcut(&mut rt, '/', false);
    for (group, label, disabled) in [
        (3, "斜体", true),
        (2, "一级标题", true),
        (4, "显示 / 隐藏侧边栏", true),
        (1, "全选", false),
    ] {
        rt.click(&format!("menu-item-{group}"));
        frame(&mut rt);
        if group == 1 {
            rt.click("submenu-select");
            frame(&mut rt);
        }
        let item = rt
            .elements()
            .into_iter()
            .find(|e| e.label.as_deref() == Some(label))
            .unwrap_or_else(|| panic!("missing {label} in menu {:?}", rt.state.menu));
        assert_eq!(item.disabled, disabled, "{label}");
        if disabled {
            press(&mut rt, Key::Escape);
        } else {
            rt.click_by_role("menuitem", label);
            frame(&mut rt);
            assert_eq!(rt.state.doc().text.selected(), "some text");
        }
    }
    assert_eq!(rt.state.doc().text.text, "some text");
    assert_eq!(focus(&rt).as_deref(), Some("source-editor"));
}

#[test]
fn sidebar_find_restores_an_active_block_editor_after_outline_filter() {
    let mut rt = edit_paragraph("first\n\nsecond", "first".len());
    rt.update(|s, tx| {
        s.sidebar_tab = SidebarTab::Outline;
        s.sidebar_scroll_y = 0.0;
        s.begin_sidebar_find(tx);
    });
    frame(&mut rt);
    assert_eq!(focus(&rt).as_deref(), Some("sidebar-find-input"));
    assert!(rt.state.editing_block.is_none());
    type_text(&mut rt, "first");
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    type_text(&mut rt, "!");
    assert_eq!(rt.state.current_markdown(), "first!\n\nsecond");
}

#[test]
fn sidebar_find_restores_the_continuous_writer_after_file_filter() {
    let mut rt = desktop(1.25);
    type_text(&mut rt, "正文");
    rt.update(|s, tx| {
        s.sidebar_tab = SidebarTab::Files;
        s.sidebar_scroll_y = 0.0;
        s.begin_sidebar_find(tx);
    });
    frame(&mut rt);
    assert_eq!(focus(&rt).as_deref(), Some("sidebar-find-input"));
    type_text(&mut rt, "没有");
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt).as_deref(), Some("writing-editor"));
    type_text(&mut rt, "继续");
    assert_eq!(rt.state.current_markdown(), "正文继续");
}

#[test]
fn untitled_file_find_does_not_show_the_file_list_empty_message() {
    let mut rt = desktop(1.25);
    type_text(&mut rt, "正文");
    move_pointer(&mut rt, 80.0, 330.0);
    wheel_at(&mut rt, "sidebar-empty-area", 48.0);
    assert_eq!(rt.state.sidebar_tab, SidebarTab::Find);
    assert!(rt.find("sidebar-find-input").is_some());
    assert!(!rt.elements().iter().any(|e| e.text.as_deref() == Some("文件列表为空")));
    type_text(&mut rt, "正");
    assert_eq!(rt.state.find_matches().len(), 1);
    assert!(!rt.elements().iter().any(|e| e.text.as_deref() == Some("没有匹配")));
    wheel_at(&mut rt, "sidebar-empty-area", -48.0);
    assert_eq!(focus(&rt).as_deref(), Some("writing-editor"));
    type_text(&mut rt, "继续");
    assert_eq!(rt.state.current_markdown(), "正文继续");
}

#[test]
fn sidebar_file_find_keeps_the_line_preserving_writer_mounted() {
    let mut rt = desktop(1.25);
    let raw = sample();
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new(&raw);
        s.writing_doc = Some(s.doc().id);
        s.sidebar_tab = SidebarTab::Files;
        s.sidebar_scroll_y = 0.0;
        s.begin_sidebar_find(tx);
    });
    frame(&mut rt);
    assert_eq!(focus(&rt).as_deref(), Some("sidebar-find-input"));
    assert!(rt.find("writing-editor").is_some());
    assert!(rt.find("typora-markdown").is_none());
    assert_eq!(rt.state.current_markdown(), raw);
}

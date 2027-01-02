//! Drive the editor through Rune's real input handlers. In particular, a
//! dismissed menu has to return the caret, not just keep the old text.
use super::*;
use rune::{Ime, Key, KeyEvent, Mods, Runtime};

mod document;

fn frame(rt: &mut Runtime<State>) {
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

fn press(rt: &mut Runtime<State>, key: Key) {
    rt.key(KeyEvent {
        key,
        mods: Mods::default(),
    });
    frame(rt);
}

fn shortcut(rt: &mut Runtime<State>, key: char, shift: bool) {
    rt.key(KeyEvent {
        key: Key::Command(key),
        mods: Mods {
            ctrl: true,
            shift,
            ..Mods::default()
        },
    });
    frame(rt);
}

fn type_text(rt: &mut Runtime<State>, text: &str) {
    rt.ime(Ime::Commit(text.into()));
    frame(rt);
}

fn focus(rt: &Runtime<State>) -> Option<String> {
    rt.elements()
        .into_iter()
        .find(|e| e.focused)
        .and_then(|e| e.key)
}

fn hover(rt: &mut Runtime<State>, key: &str) {
    let [x, y, w, h] = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .unwrap_or_else(|| panic!("missing {key}"))
        .rect;
    move_pointer(rt, x + w / 2.0, y + h / 2.0);
}

fn click_outside(rt: &mut Runtime<State>) {
    rt.pointer_move(1120.0, 720.0);
    rt.pointer_down(1120.0, 720.0);
    rt.pointer_up(1120.0, 720.0);
    frame(rt);
}

fn switch_away(rt: &mut Runtime<State>) {
    rt.window_focus(false);
    frame(rt);
    assert!(rt.state.menu.is_none());
    assert!(rt.state.menu_submenu.is_none());
    assert!(rt.state.context_menu.is_none());
    assert!(!rt.state.sidebar_menu_open);
    rt.window_focus(true);
    frame(rt);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn menubar_tracks_the_pointer_in_both_directions_only_while_open() {
    let panels = [
        "file",
        "edit",
        "paragraph",
        "format",
        "view",
        "themes",
        "help",
    ];
    for scale in [1.0, 1.25, 1.5] {
        let mut rt = desktop(scale);
        hover(&mut rt, "menu-item-1");
        assert!(rt.state.menu.is_none());
        rt.click("menu-item-0");
        frame(&mut rt);
        rt.click("submenu-export");
        frame(&mut rt);
        assert_eq!(rt.state.menu_submenu, Some("export"));
        for i in (1..7).chain((0..6).rev()).chain([6, 2, 5, 0]) {
            hover(&mut rt, &format!("menu-item-{i}"));
            assert_eq!(rt.state.menu, Some(i), "scale {scale}, trigger {i}");
            assert!(rt.state.menu_submenu.is_none());
            for (idx, name) in panels.iter().enumerate() {
                assert_eq!(rt.find(&format!("{name}-menu")).is_some(), idx == i);
            }
        }
        move_pointer(&mut rt, 1100.0, 400.0);
        assert_eq!(rt.state.menu, Some(0));
        rt.click("menu-item-0");
        frame(&mut rt);
        assert!(rt.state.menu.is_none());
        hover(&mut rt, "menu-item-6");
        assert!(rt.state.menu.is_none());
        assert!(rt.state.is_pristine_session());
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn menu_dismissal_preserves_writing_caret_and_accepts_the_next_ime_commit() {
    for mode in ["escape", "outside", "toggle", "deactivate"] {
        let mut rt = desktop(1.25);
        type_text(&mut rt, "前后");
        press(&mut rt, Key::Left);
        rt.click("menu-item-0");
        frame(&mut rt);
        hover(&mut rt, "menu-item-3");
        match mode {
            "escape" => press(&mut rt, Key::Escape),
            "outside" => click_outside(&mut rt),
            "toggle" => rt.click("menu-item-3"),
            _ => switch_away(&mut rt),
        }
        frame(&mut rt);
        assert!(rt.state.menu.is_none(), "{mode}");
        assert_eq!(focus(&rt).as_deref(), Some("writing-editor"), "{mode}");
        type_text(&mut rt, "中文");
        assert_eq!(rt.state.doc().text.text, "前中文后", "{mode}");
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn blur_dismisses_nested_menus_and_resumes_the_selected_source_text() {
    let mut rt = desktop(1.0);
    shortcut(&mut rt, '/', false);
    type_text(&mut rt, "alpha beta");
    assert_eq!(rt.state.doc().text.text, "alpha beta");
    shortcut(&mut rt, 'a', false);
    rt.click("menu-item-0");
    frame(&mut rt);
    rt.click("submenu-export");
    frame(&mut rt);
    assert!(rt.find("submenu-export-sub-menu").is_some());
    switch_away(&mut rt);
    hover(&mut rt, "menu-item-5");
    assert!(rt.state.menu.is_none());
    assert!(rt.find("submenu-export-sub-menu").is_none());
    assert_eq!(focus(&rt).as_deref(), Some("source-editor"));
    type_text(&mut rt, "替换");
    assert_eq!(rt.state.doc().text.text, "替换");
}

#[test]
fn location_menu_dismissal_returns_to_the_nonempty_editor() {
    let mut rt = desktop(1.25);
    type_text(&mut rt, "笔记");
    for mode in ["escape", "outside", "deactivate"] {
        move_pointer(&mut rt, 55.0, 240.0);
        rt.click("sidebar-location");
        frame(&mut rt);
        assert!(rt.state.sidebar_menu_open);
        match mode {
            "escape" => press(&mut rt, Key::Escape),
            "outside" => click_outside(&mut rt),
            _ => switch_away(&mut rt),
        }
        assert_eq!(focus(&rt).as_deref(), Some("writing-editor"), "{mode}");
        assert!(rt.file_dialog().is_none());
        type_text(&mut rt, "。");
    }
    assert_eq!(rt.state.doc().text.text, "笔记。。。");
}

#[test]
fn escape_from_an_overlay_closes_it_before_the_underlying_block() {
    for (key, shift) in [('p', false), (',', false)] {
        let mut rt = desktop(1.0);
        rt.update(|s, tx| {
            s.doc_mut().text = rune::TextEdit::new("未完成的段落");
            s.begin_block(0);
            tx.focus_when_shown("block-editor", false);
        });
        frame(&mut rt);
        shortcut(&mut rt, key, shift);
        assert!(rt.state.has_blocking_overlay());
        press(&mut rt, Key::Escape);
        assert!(!rt.state.has_blocking_overlay(), "{key}");
        assert_eq!(rt.state.editing_block, Some(0));
        assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    }
}

#[test]
fn quick_open_keyboard_selection_controls_enter_after_filtering() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        for title in ["第一篇", "第二篇", "第三篇"] {
            s.new_doc(tx);
            s.doc_mut().title = title.into();
            s.doc_mut().text = rune::TextEdit::new(title);
        }
    });
    frame(&mut rt);
    shortcut(&mut rt, 'p', false);
    type_text(&mut rt, "第");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert!(!rt.state.quick_open);
    assert_eq!(rt.state.doc().title, "第二篇");
}

#[test]
fn quick_open_filename_does_not_match_unrelated_fragments_in_parent_folders() {
    assert_eq!(
        quick_match_score("alpha.md", "build/recents/tmp/alpha.md", "beta"),
        None
    );
    assert_eq!(quick_match_score("beta.md", "tmp/beta.md", "beta"), Some(0));
    assert_eq!(
        quick_match_score("notes.md", "personal/docs/notes.md", "docs/no"),
        Some(2)
    );
    assert_eq!(
        quick_match_score("markdown-guide.md", "doc", "mgd"),
        Some(3)
    );
}

fn edit_paragraph(text: &str, at: usize) -> Runtime<State> {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new(text);
        s.start_block(0, tx);
        s.block_visual.set_selection(at, at);
    });
    frame(&mut rt);
    rt
}

#[test]
fn inline_math_keeps_the_caret_between_delimiters_and_next_text_in_the_document() {
    let mut rt = edit_paragraph("**中文**。\n\n下一行", "中文。".len());
    shortcut(&mut rt, 'm', false);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    type_text(&mut rt, "E=mc^2");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.doc().text.text, "**中文**。$E=mc^2$\n\n下一行");
    assert!(rt.state.menu.is_none());
}

#[test]
fn paragraph_shortcuts_keep_editing_and_preserve_neighbors() {
    let mut rt = edit_paragraph("章节\n\n保留", "章".len());
    shortcut(&mut rt, '2', false);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    type_text(&mut rt, "一");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.doc().text.text, "## 章一节\n\n保留");
}

#[test]
fn escape_from_find_and_cancelled_file_dialog_do_not_end_editing() {
    for (key, shift) in [('f', false), ('h', false), ('o', false), ('o', true)] {
        let mut rt = edit_paragraph("前后", "前".len());
        shortcut(&mut rt, key, shift);
        if key == 'o' {
            rt.resolve_file_dialog(None).unwrap();
            frame(&mut rt);
        } else {
            type_text(&mut rt, "前");
            press(&mut rt, Key::Escape);
        }
        assert_eq!(focus(&rt).as_deref(), Some("block-editor"), "{key} {shift}");
        type_text(&mut rt, "中");
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.doc().text.text, "前中后");
    }
}

#[test]
fn search_shift_enter_starts_at_last_and_wraps_without_leaving_the_input() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| s.doc_mut().text = TextEdit::new("猫 猫 猫"));
    shortcut(&mut rt, 'f', false);
    type_text(&mut rt, "猫");
    rt.key(KeyEvent {
        key: Key::Enter,
        mods: Mods {
            shift: true,
            ..Default::default()
        },
    });
    frame(&mut rt);
    assert_eq!(rt.state.find_index, 2);
    assert_eq!(focus(&rt).as_deref(), Some("sidebar-find-input"));
    press(&mut rt, Key::Enter);
    assert_eq!(rt.state.find_index, 0);
    assert_eq!(rt.state.find_query.text, "猫");
}

#[test]
fn workspace_search_uses_selected_hit_and_resets_on_query_change() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| s.doc_mut().text = TextEdit::new("日历\n\n日记\n\n日期"));
    shortcut(&mut rt, 'f', true);
    type_text(&mut rt, "日");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    assert!(!rt.state.workspace_search_open);
    assert_eq!(rt.state.find_index, 1);
    assert!(rt.state.status.contains("第 3 行"));
    shortcut(&mut rt, 'f', true);
    press(&mut rt, Key::Down);
    type_text(&mut rt, "期");
    assert_eq!(rt.state.result_index, 0);
    press(&mut rt, Key::Enter);
    assert!(rt.state.status.contains("第 5 行"));
}

#[test]
fn empty_results_and_cancelled_prompts_never_activate_underlying_shortcuts() {
    let mut rt = desktop(1.25);
    type_text(&mut rt, "未保存");
    shortcut(&mut rt, 'p', false);
    type_text(&mut rt, "找不到这个文档");
    press(&mut rt, Key::Down);
    press(&mut rt, Key::Enter);
    shortcut(&mut rt, 'w', false);
    assert!(rt.state.quick_open);
    assert!(rt.state.close_confirm.is_none());
    click_outside(&mut rt);
    assert!(!rt.state.quick_open);
    shortcut(&mut rt, 'w', false);
    assert_eq!(focus(&rt).as_deref(), Some("close-save"));
    click_outside(&mut rt);
    switch_away(&mut rt);
    assert!(rt.state.close_confirm.is_some());
    press(&mut rt, Key::Escape);
    assert!(rt.state.close_confirm.is_none());
    type_text(&mut rt, "继续");
    assert_eq!(rt.state.doc().text.text, "未保存继续");
}

#[test]
fn save_and_cancel_close_preserve_an_active_rich_selection() {
    let profile = Profile::new();
    let path = profile.0.join("文稿.md");
    let mut rt = edit_paragraph("**中文**正文\n\n尾段", 0);
    rt.update(|s, _| {
        s.doc_mut().path = Some(path.clone());
        s.block_visual.set_selection("中文".len(), 0);
    });
    shortcut(&mut rt, 's', false);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "**中文**正文\n\n尾段"
    );
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    assert_eq!(
        (rt.state.block_visual.anchor, rt.state.block_visual.focus),
        (6, 0)
    );
    type_text(&mut rt, "新");
    shortcut(&mut rt, 'w', false);
    assert!(rt.state.close_confirm.is_some());
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    type_text(&mut rt, "稿");
    shortcut(&mut rt, 's', false);
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "**新稿**正文\n\n尾段"
    );
    assert!(!rt.state.doc().dirty);
}

#[test]
fn blank_page_and_find_inputs_resume_after_file_menu_exit() {
    let mut rt = desktop(1.25);
    for expected in ["writing-editor", "sidebar-find-input", "replace-input"] {
        match expected {
            "sidebar-find-input" => shortcut(&mut rt, 'f', false),
            "replace-input" => {
                rt.update(|s, tx| s.open_find(tx, true));
                frame(&mut rt);
                rt.click("replace-input");
            }
            _ => {}
        }
        frame(&mut rt);
        assert_eq!(focus(&rt).as_deref(), Some(expected));
        #[cfg(not(target_os = "macos"))]
        {
            rt.click("menu-item-0");
            frame(&mut rt);
            press(&mut rt, Key::Escape);
            assert_eq!(focus(&rt).as_deref(), Some(expected));
        }
    }
}

#[test]
fn inline_style_undo_disarms_the_next_keystroke_and_redo_rearms_it() {
    for redo in [false, true] {
        let mut rt = edit_paragraph("内容。", "内容。".len());
        shortcut(&mut rt, 'i', false);
        shortcut(&mut rt, 'z', false);
        if redo {
            shortcut(&mut rt, 'y', false);
        }
        press(&mut rt, Key::Text("a".into()));
        press(&mut rt, Key::Escape);
        assert_eq!(
            rt.state.doc().text.text,
            if redo { "内容。*a*" } else { "内容。a" }
        );
    }
}

#[test]
fn compact_replace_keeps_every_control_inside_the_editor() {
    for (width, sidebar) in [(860.0, 420.0), (1200.0, 270.0), (1800.0, 250.0)] {
        let mut rt = desktop_at((width, 560.0), 1.25);
        rt.update(|s, tx| {
            s.set_sidebar_width(sidebar);
            s.doc_mut().text = TextEdit::new("待改 保留");
            s.open_find(tx, true);
        });
        frame(&mut rt);
        for key in [
            "find-input",
            "find-case",
            "find-whole-word",
            "find-regex",
            "find-prev",
            "find-next",
            "replace-input",
            "replace-one",
            "replace-all",
            "find-close",
        ] {
            let rect = rt
                .elements()
                .into_iter()
                .find(|e| e.key.as_deref() == Some(key))
                .unwrap()
                .rect;
            assert!(
                rect[0] >= sidebar && rect[0] + rect[2] <= width + 0.5,
                "{key}: {rect:?}"
            );
            if key.ends_with("input") {
                assert!(rect[2] >= 80.0, "{key}: {rect:?}");
            }
        }
        type_text(&mut rt, "待改");
        rt.click("replace-input");
        type_text(&mut rt, "完成");
        rt.click("replace-all");
        frame(&mut rt);
        assert_eq!(rt.state.doc().text.text, "完成 保留");
        rt.click("find-close");
        frame(&mut rt);
        assert!(!rt.state.find_bar_open);
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn long_menus_are_scrollable_and_disabled_items_do_not_execute() {
    let mut rt = desktop_at((860.0, 560.0), 1.25);
    rt.click("menu-item-0");
    frame(&mut rt);
    let file = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("file-menu"))
        .unwrap();
    assert!(file.rect[0].abs() < 1.0, "left gap: {:?}", file.rect);
    let disabled = rt
        .elements()
        .into_iter()
        .find(|e| e.label.as_deref() == Some("属性…"))
        .unwrap();
    assert!(disabled.disabled);
    let [x, y, _, _] = disabled.rect;
    rt.pointer_move(x + 8.0, y + 8.0);
    rt.pointer_down(x + 8.0, y + 8.0);
    rt.pointer_up(x + 8.0, y + 8.0);
    frame(&mut rt);
    assert_eq!(rt.state.menu, Some(0));
    assert!(rt.state.properties_doc.is_none());
    for _ in 0..6 {
        wheel_at(&mut rt, "file-menu", -120.0);
    }
    let last = rt
        .elements()
        .into_iter()
        .find(|e| e.label.as_deref() == Some("关闭") && e.role == "menuitem")
        .unwrap();
    assert!(last.rect[1] + last.rect[3] <= 560.0, "{:?}", last.rect);
    hover(&mut rt, "menu-item-1");
    assert_eq!(rt.state.menu, Some(1));
    assert!(!rt.state.find_open);
}

#[test]
fn word_count_from_status_bar_includes_pending_edits_and_retains_the_caret() {
    let mut rt = edit_paragraph("one ", 4);
    type_text(&mut rt, "two");
    rt.click("footer-word-count");
    frame(&mut rt);
    assert!(rt.find("word-count-dialog").is_some());
    assert!(rt.elements().iter().any(|e| e.text.as_deref() == Some("2")));
    click_outside(&mut rt);
    assert!(rt.find("word-count-dialog").is_none());
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    type_text(&mut rt, " three");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.doc().text.text, "one two three");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn night_menu_matches_the_reference_and_never_changes_the_current_selection() {
    let mut rt = desktop(1.25);
    type_text(&mut rt, "保留选区");
    shortcut(&mut rt, 'a', false);
    for theme in ["night", "github", "night"] {
        rt.click("menu-item-0");
        frame(&mut rt);
        hover(&mut rt, "menu-item-5");
        rt.click(&format!("theme-choice-{theme}"));
        frame(&mut rt);
        assert_eq!(rt.state.current_theme().id(), theme);
        assert_eq!(focus(&rt).as_deref(), Some("writing-editor"));
        assert_eq!(rt.state.doc().text.selected(), "保留选区");
    }
    rt.click("menu-item-0");
    frame(&mut rt);
    let el = rt.elements();
    let panel = el
        .iter()
        .find(|e| e.key.as_deref() == Some("file-menu"))
        .unwrap();
    for (actual, reference) in panel.rect.into_iter().zip([0., 31., 301.]) {
        assert!((actual * 1.25 - reference).abs() <= 1.0);
    }
    assert_eq!(panel.fill.hex(), "#1f1f1fff");
    let first = el
        .iter()
        .find(|e| e.text.as_deref() == Some("新建"))
        .unwrap();
    let shortcut = el
        .iter()
        .find(|e| e.text.as_deref() == Some("Ctrl+N"))
        .unwrap();
    assert!((first.rect[0] * 1.25 - 24.0).abs() < 1.0);
    assert!(((shortcut.rect[0] + shortcut.rect[2]) * 1.25 - 275.0).abs() <= 1.0);
    switch_away(&mut rt);
    type_text(&mut rt, "替换后");
    assert_eq!(rt.state.doc().text.text, "替换后");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn every_access_key_opens_its_own_group_and_returns_to_the_document() {
    let mut rt = desktop(1.0);
    for (idx, c) in "fepovth".chars().enumerate() {
        rt.key(KeyEvent {
            key: Key::Text(c.to_string()),
            mods: Mods {
                alt: true,
                ..Default::default()
            },
        });
        frame(&mut rt);
        assert_eq!(rt.state.menu, Some(idx), "Alt+{c}");
        press(&mut rt, Key::Escape);
        assert_eq!(focus(&rt).as_deref(), Some("writing-editor"));
        assert!(rt.state.menu.is_none());
    }
    assert!(rt.state.is_pristine_session());
}

#[test]
fn toggling_source_keeps_caret_and_history_in_the_current_view() {
    let mut rt = edit_paragraph("前**中文**后", "前中".len());
    type_text(&mut rt, "一");
    shortcut(&mut rt, '/', false);
    assert_eq!(focus(&rt).as_deref(), Some("source-editor"));
    assert_eq!(rt.state.doc().text.text, "前**中一文**后");
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.view_mode, ViewMode::Source);
    assert_eq!(rt.state.doc().text.text, "前**中文**后");
    shortcut(&mut rt, 'y', false);
    assert_eq!(rt.state.doc().text.text, "前**中一文**后");
    shortcut(&mut rt, '/', false);
    assert_eq!(rt.state.view_mode, ViewMode::Live);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    type_text(&mut rt, "二");
    press(&mut rt, Key::Escape);
    assert_eq!(rt.state.doc().text.text, "前**中一二文**后");
}

#[test]
fn source_mode_and_preview_keep_the_typed_text_in_both_directions() {
    let mut rt = desktop(1.25);
    type_text(&mut rt, "首尾");
    press(&mut rt, Key::Left);
    rt.click("footer-source");
    frame(&mut rt);
    assert_eq!(rt.state.view_mode, ViewMode::Source);
    type_text(&mut rt, "甲");
    assert_eq!(rt.state.doc().text.text, "首甲尾");
    rt.click("footer-source");
    frame(&mut rt);
    type_text(&mut rt, "乙");
    assert_eq!(rt.state.current_markdown(), "首甲乙尾");
    shortcut(&mut rt, 'z', false);
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.view_mode, ViewMode::Live);
    assert_eq!(rt.state.current_markdown(), "首尾");
}

#[test]
fn right_clicking_current_file_then_escaping_leaves_editor_and_undo_intact() {
    let profile = Profile::new();
    let path = profile.0.join("记录.md");
    std::fs::write(&path, "原文").unwrap();
    let mut rt = desktop(1.25);
    rt.update(|s, tx| {
        s.open_path(path.clone(), tx);
        s.start_block(0, tx);
        s.block_visual.set_selection(0, 0);
    });
    frame(&mut rt);
    type_text(&mut rt, "写入");
    let (x, y) = rt.find(&format!("file-{}", rt.state.doc().id)).unwrap();
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    frame(&mut rt);
    assert!(rt.find("context-menu").is_some());
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    assert_eq!(rt.state.current_markdown(), "写入原文");
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.current_markdown(), "原文");
    assert_eq!(std::fs::read_to_string(path).unwrap(), "原文");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn press_and_slide_keeps_menu_open_and_outside_press_is_consumed() {
    let mut rt = desktop(1.25);
    let (x, y) = rt.find("menu-item-0").unwrap();
    rt.pointer_down(x, y);
    frame(&mut rt);
    assert_eq!(rt.state.menu, Some(0));
    let (x, y) = rt.find("menu-item-4").unwrap();
    move_pointer(&mut rt, x, y);
    rt.pointer_up(x, y);
    frame(&mut rt);
    assert_eq!(rt.state.menu, Some(4));
    let (x, y) = rt.find("footer-source").unwrap();
    rt.pointer_move(x, y);
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    frame(&mut rt);
    assert!(rt.state.menu.is_none());
    assert_eq!(rt.state.view_mode, ViewMode::Live);
    rt.click("footer-source");
    frame(&mut rt);
    assert_eq!(rt.state.view_mode, ViewMode::Source);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn every_submenu_opens_by_hover_and_dismisses_one_level_at_a_time() {
    let mut rt = desktop_at((1500.0, 1200.0), 1.25);
    let profile = Profile::new();
    let recent = profile.0.join("最近.md");
    std::fs::write(&recent, "最近").unwrap();
    rt.update(|s, _| s.record_recent_file(&recent));
    for (group, key, sample, caret, label) in [
        (0, "recent", "text", 0, "最近.md"),
        (0, "export", "text", 0, "HTML…"),
        (1, "select", "text", 0, "全选"),
        (1, "delete-range", "text", 0, "删除当前单词"),
        (1, "math-tools", "$a+b$", 2, "复制 LaTeX"),
        (1, "smart-punctuation", "text", 0, "智能引号"),
        (1, "line-endings", "text", 0, "CRLF（Windows）"),
        (1, "whitespace", "text", 0, "在文件末尾添加换行"),
        (1, "find", "text", 0, "查找下一个"),
        (2, "table", "text", 0, "插入表格…"),
        (2, "code-tools", "```rust\nlet a = 1;\n```", 10, "复制代码"),
        (2, "alerts", "text", 0, "Warning"),
        (2, "task", "- [ ] one", 7, "标记为已完成"),
        (2, "list-indent", "- one\n- two", 9, "增加缩进"),
        (3, "link", "[text](https://example.com)", 2, "复制链接地址"),
        (3, "image", "text", 0, "插入图片…"),
        (5, "rune-themes", "text", 0, "深墨"),
    ] {
        rt.update(|s, tx| {
            s.view_mode = ViewMode::Source;
            s.doc_mut().text = TextEdit::new(sample);
            s.doc_mut().text.set_selection(caret, caret);
            tx.focus_when_shown("source-editor", false);
        });
        frame(&mut rt);
        rt.click(&format!("menu-item-{group}"));
        frame(&mut rt);
        hover(&mut rt, &format!("submenu-{key}"));
        for _ in 0..6 {
            rt.frame(0.1);
        }
        assert_eq!(rt.state.menu_submenu, Some(key), "hover {key}");
        assert!(rt.find(&format!("submenu-{key}-sub-menu")).is_some());
        assert!(
            rt.elements()
                .iter()
                .any(|e| e.label.as_deref() == Some(label)),
            "{key}"
        );
        press(&mut rt, Key::Escape);
        assert!(rt.state.menu_submenu.is_none(), "first Escape {key}");
        assert_eq!(rt.state.menu, Some(group), "first Escape {key}");
        press(&mut rt, Key::Escape);
        assert_eq!(rt.state.menu, None, "second Escape {key}");
        assert_eq!(focus(&rt).as_deref(), Some("source-editor"));
        assert_eq!(rt.state.doc().text.text, sample);
        assert!(rt.file_dialog().is_none());
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn menu_keyboard_navigation_opens_and_closes_nested_panels() {
    let mut rt = desktop_at((1360.0, 1000.0), 1.0);
    rt.click("menu-item-2");
    frame(&mut rt);
    press(&mut rt, Key::Home);
    assert_eq!(focus(&rt).as_deref(), Some("paragraph-item0"));
    for _ in 0..9 {
        press(&mut rt, Key::Down);
    }
    assert_eq!(focus(&rt).as_deref(), Some("submenu-table"));
    press(&mut rt, Key::Right);
    assert_eq!(rt.state.menu_submenu, Some("table"));
    press(&mut rt, Key::Left);
    assert_eq!(focus(&rt).as_deref(), Some("submenu-table"));
    assert_eq!(rt.state.menu, Some(2));
    assert!(rt.state.menu_submenu.is_none());
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt).as_deref(), Some("writing-editor"));
}

#[test]
fn reentering_find_selects_the_previous_query_and_resumes_after_escape() {
    let mut rt = desktop(1.0);
    type_text(&mut rt, "第一次 第二次");
    shortcut(&mut rt, 'f', false);
    type_text(&mut rt, "第一次");
    press(&mut rt, Key::Escape);
    shortcut(&mut rt, 'f', false);
    assert_eq!(rt.state.find_query.selected(), "第一次");
    type_text(&mut rt, "第二次");
    assert_eq!(rt.state.find_query.text, "第二次");
    assert_eq!(rt.state.find_matches().len(), 1);
    press(&mut rt, Key::Escape);
    type_text(&mut rt, "。");
    assert_eq!(rt.state.doc().text.text, "第一次 第二次。");
}

#[test]
fn workspace_search_keeps_active_block_edits_and_caret_on_cancel() {
    let mut rt = edit_paragraph("前后", "前".len());
    type_text(&mut rt, "中");
    shortcut(&mut rt, 'f', true);
    type_text(&mut rt, "中");
    assert_eq!(rt.state.workspace_search_hits().len(), 1);
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt).as_deref(), Some("block-editor"));
    type_text(&mut rt, "间");
    assert_eq!(rt.state.current_markdown(), "前中间后");
}

#[test]
fn source_find_searches_literal_markdown_and_returns_to_the_match() {
    let mut rt = desktop(1.25);
    shortcut(&mut rt, '/', false);
    type_text(
        &mut rt,
        "[中文](assets/first.md) 和 [链接](assets/second.md)",
    );
    shortcut(&mut rt, 'f', false);
    assert_eq!(rt.state.view_mode, ViewMode::Source);
    type_text(&mut rt, "assets/");
    assert_eq!(rt.state.find_matches().len(), 2);
    press(&mut rt, Key::Enter);
    press(&mut rt, Key::Enter);
    assert_eq!(focus(&rt).as_deref(), Some("find-input"));
    press(&mut rt, Key::Escape);
    assert_eq!(focus(&rt).as_deref(), Some("source-editor"));
    assert_eq!(rt.state.doc().text.selected(), "assets/");
    type_text(&mut rt, "docs/");
    assert_eq!(
        rt.state.doc().text.text,
        "[中文](assets/first.md) 和 [链接](docs/second.md)"
    );
}

#[test]
fn source_regex_replace_and_undo_never_force_preview() {
    let mut rt = desktop(1.0);
    shortcut(&mut rt, '/', false);
    type_text(&mut rt, "前 **one** 后 **two**");
    rt.update(|s, tx| s.open_find(tx, true));
    frame(&mut rt);
    rt.click("find-regex");
    type_text(&mut rt, r"\*\*(\w+)\*\*");
    rt.click("replace-input");
    type_text(&mut rt, "[$1]");
    rt.click("replace-all");
    frame(&mut rt);
    assert_eq!(rt.state.doc().text.text, "前 [one] 后 [two]");
    press(&mut rt, Key::Escape);
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.view_mode, ViewMode::Source);
    assert_eq!(rt.state.doc().text.text, "前 **one** 后 **two**");
}

fn context_at(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.secondary_down(x, y);
    rt.secondary_up(x, y);
    frame(rt);
    assert!(rt.find("context-menu").is_some());
}

#[test]
fn creating_a_file_from_the_folder_menu_keeps_the_pending_paragraph_in_its_own_doc() {
    let profile = Profile::new();
    let path = profile.0.join("a.md");
    std::fs::write(&path, "原文").unwrap();
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.open_folder(profile.0.clone(), tx);
        s.show_file_view(true);
        s.start_block(0, tx);
        s.block_visual.set_selection(0, 0);
    });
    frame(&mut rt);
    type_text(&mut rt, "未保存");
    context_at(&mut rt, "workspace-root");
    rt.click("ctx-new-file");
    frame(&mut rt);
    assert_eq!(rt.state.doc().title, "未命名.md");
    assert_eq!(focus(&rt).as_deref(), Some("writing-editor"));
    type_text(&mut rt, "新文件");
    assert_eq!(rt.state.doc().text.text, "新文件");
    assert_eq!(rt.state.docs[0].text.text, "未保存原文");
    assert!(rt.state.docs[0].dirty);
    assert_eq!(std::fs::read_to_string(path).unwrap(), "原文");
}

#[test]
fn rename_preserves_the_extension_selection_and_updates_recent_paths() {
    let profile = Profile::new();
    let path = profile.0.join("原始.文档.md");
    std::fs::write(&path, "保留正文").unwrap();
    let mut rt = desktop(1.0);
    rt.update(|s, tx| s.open_path(path.clone(), tx));
    frame(&mut rt);
    let file = format!("file-{}", rt.state.doc().id);
    context_at(&mut rt, &file);
    rt.click("ctx-rename");
    frame(&mut rt);
    assert_eq!(
        rt.state.rename_dialog.as_ref().unwrap().name.selected(),
        "原始.文档"
    );
    type_text(&mut rt, "改名");
    press(&mut rt, Key::Enter);
    let new = profile.0.join("改名.md");
    assert_eq!(std::fs::read_to_string(&new).unwrap(), "保留正文");
    assert_eq!(rt.state.recent_files, vec![new.canonicalize().unwrap()]);
    assert_eq!(rt.state.quick_open_results().len(), 1);
}

#[test]
fn deletion_in_a_disposable_workspace_cannot_undo_into_another_file() {
    let profile = Profile::new();
    let first = profile.0.join("a.md");
    let next = profile.0.join("b.md");
    std::fs::write(&first, "first").unwrap();
    std::fs::write(&next, "next").unwrap();
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.open_folder(profile.0.clone(), tx);
        s.record_recent_file(&first);
        s.start_block(0, tx);
    });
    frame(&mut rt);
    type_text(&mut rt, "写入");
    let file = format!("file-{}", rt.state.doc().id);
    context_at(&mut rt, &file);
    rt.click("ctx-delete");
    frame(&mut rt);
    assert!(first.is_file());
    rt.click("delete-confirm");
    frame(&mut rt);
    assert!(!first.exists());
    assert!(rt.state.recent_files.iter().all(|p| p.is_file()));
    assert!(rt.state.undo_stack.is_empty());
    shortcut(&mut rt, 'z', false);
    assert_eq!(rt.state.current_markdown(), "next");
    assert_eq!(std::fs::read_to_string(next).unwrap(), "next");
}

#[test]
fn nested_tree_groups_with_the_same_name_collapse_independently_and_reveal_the_active_file() {
    let profile = Profile::new();
    for branch in ["a", "b"] {
        let dir = profile.0.join(branch).join("笔记");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("今天.md"), branch).unwrap();
    }
    std::fs::create_dir(profile.0.join("空目录")).unwrap();
    let mut rt = desktop(1.25);
    rt.update(|s, tx| {
        s.open_folder(profile.0.clone(), tx);
        s.show_file_view(true);
    });
    frame(&mut rt);
    let a = format!("file-{}", rt.state.docs[0].id);
    let b = format!("file-{}", rt.state.docs[1].id);
    assert!(rt.find("group-空目录").is_some());
    assert!(rt.find("group-a/笔记").is_some() && rt.find("group-b/笔记").is_some());
    rt.click("group-a/笔记");
    frame(&mut rt);
    assert!(rt.find(&a).is_none() && rt.find(&b).is_some());
    rt.click("group-b");
    frame(&mut rt);
    rt.click("workspace-root");
    frame(&mut rt);
    assert!(rt.find(&b).is_none() && rt.find("group-a").is_none());
    #[cfg(not(target_os = "macos"))]
    {
        rt.click("menu-item-0");
        frame(&mut rt);
        rt.click_by_role("menuitem", "在侧边栏中显示");
        frame(&mut rt);
        assert!(rt.find(&a).is_some() && rt.find(&b).is_none());
        assert!(rt.state.collapsed_groups.iter().any(|name| name == "b"));
    }
    shortcut(&mut rt, '2', true);
    assert!(rt.find("group-b").is_none() && rt.find(&a).is_some() && rt.find(&b).is_some());
    shortcut(&mut rt, '3', true);
    assert!(rt.find("group-b").is_some());
    assert_eq!(rt.state.doc().text.text, "a");
}

#[test]
fn tree_keyboard_navigation_and_creation_use_the_exact_nested_directory() {
    let profile = Profile::new();
    let dir = profile.0.join("docs/子目录");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("记录.md"), "记录").unwrap();
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.open_folder(profile.0.clone(), tx);
        s.show_file_view(true);
        tx.focus_when_shown("group-docs", true);
    });
    frame(&mut rt);
    let key = "group-docs/子目录";
    press(&mut rt, Key::Left);
    assert!(rt.find(key).is_none());
    press(&mut rt, Key::Right);
    assert!(rt.find(key).is_some());
    press(&mut rt, Key::Right);
    assert_eq!(focus(&rt).as_deref(), Some(key));
    press(&mut rt, Key::Left);
    press(&mut rt, Key::Left);
    assert_eq!(focus(&rt).as_deref(), Some("group-docs"));
    context_at(&mut rt, key);
    rt.click("ctx-new-folder");
    frame(&mut rt);
    let created = dir.join("新建文件夹");
    assert!(created.is_dir() && rt.find("group-docs/子目录/新建文件夹").is_some());
    context_at(&mut rt, "group-docs/子目录/新建文件夹");
    rt.click("ctx-new-file");
    frame(&mut rt);
    assert!(created.join("未命名.md").is_file());
    assert_eq!(focus(&rt).as_deref(), Some("writing-editor"));
    assert_eq!(rt.state.doc().title, "docs/子目录/新建文件夹/未命名.md");
}

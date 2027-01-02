//! End-user launches must not inherit the fixture workspace used by editor tests.
use super::*;

mod interaction;

struct Profile(PathBuf);

impl Profile {
    fn new() -> Self {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap();
        static NEXT_PROFILE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let unique = NEXT_PROFILE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "rune-start-{}-{}-{}",
            std::process::id(),
            stamp.as_nanos(),
            unique
        ));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Profile {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn fresh_and_legacy_profiles_open_a_single_clean_untitled_page() {
    let profile = Profile::new();
    for settings in [
        "",
        "sidebar_tab=find\nactive_title=welcome.md\nworkspace=missing-folder\n",
        "restore_workspace=0\nworkspace=fixtures\nactive_title=shortcuts.md\n",
    ] {
        std::fs::write(prefs_file(&profile.0), settings).unwrap();
        let mut state = restore_session(Some(&profile.0), None);
        assert!(state.is_pristine_session());
        assert!(state.workspace_name.is_empty());
        assert!(state.images.is_empty());
        assert_eq!(state.doc().title, "未命名");
        assert_eq!(state.sidebar_tab, SidebarTab::Files);
        assert!(!state.find_open);
        let mut tx = Tx::default();
        state.new_doc(&mut tx);
        assert!(state.is_pristine_session());
        assert!(state.request_exit(ExitIntent::QuitApp, &mut tx));
    }
}

fn desktop(scale: f32) -> rune::Runtime<State> {
    desktop_at((1200.0, 800.0), scale)
}

fn desktop_at(size: (f32, f32), scale: f32) -> rune::Runtime<State> {
    let spec = rune::AppSpec {
        on_key: Some(crate::commands::on_key),
        ..rune::AppSpec::new(
            crate::WINDOW_TITLE,
            size,
            || restore_session(None, None),
            crate::ui::view,
        )
    };
    let mut rt =
        crate::editor_app(spec).headless_runtime_with_on_ready(size, rune::Env::new(true, scale));
    for _ in 0..3 {
        rt.frame(1.0 / 60.0);
    }
    rt
}

fn move_pointer(rt: &mut rune::Runtime<State>, x: f32, y: f32) {
    rt.pointer_move(x, y);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

#[test]
fn first_page_accepts_ime_input_without_a_click_and_prompts_on_exit() {
    let mut rt = desktop(1.25);
    assert!(rt.state.is_pristine_session());
    rt.ime(rune::Ime::Commit("第一行".into()));
    rt.frame(1.0 / 60.0);
    rt.ime(rune::Ime::Commit("，继续写".into()));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "第一行，继续写");
    assert!(rt.state.doc().dirty);
    assert!(
        !rt.state
            .request_exit(ExitIntent::CloseWindow, &mut Tx::default())
    );
}

#[test]
fn explicit_file_replaces_only_the_unused_placeholder() {
    let profile = Profile::new();
    let file = profile.0.join("文档.md");
    std::fs::write(&file, "# real file").unwrap();
    let state = restore_session(None, Some(file.clone()));
    assert_eq!(state.docs.len(), 1);
    assert_eq!(state.doc().path.as_ref(), Some(&file));
    assert_eq!(state.doc().text.text, "# real file");
    let draft = Doc::new(1, "草稿", None, "unfinished");
    save_draft_to(&profile.0, &draft).unwrap();
    let recovered = restore_session(Some(&profile.0), Some(file));
    assert_eq!(recovered.docs.len(), 2);
    assert_eq!(recovered.doc().title, "文档.md");
    assert!(
        recovered
            .docs
            .iter()
            .any(|doc| doc.dirty && doc.text.text == "unfinished")
    );
}

#[test]
fn restoring_a_reordered_folder_matches_drafts_by_path_and_keeps_untitled_edits() {
    let profile = Profile::new();
    let folder = profile.0.join("notes");
    std::fs::create_dir(&folder).unwrap();
    let a = folder.join("a.md");
    let b = folder.join("b.md");
    std::fs::write(&a, "A on disk").unwrap();
    std::fs::write(&b, "B on disk").unwrap();
    std::fs::write(
        prefs_file(&profile.0),
        format!(
            "restore_workspace=true\nworkspace={}\nactive_title=b.md\n",
            folder.display()
        ),
    )
    .unwrap();
    let state = restore_session(Some(&profile.0), None);
    assert_eq!(state.docs.len(), 2);
    assert_eq!(state.doc().title, "b.md");
    let first_id = state.docs[0].id;
    let second_id = state.docs[1].id;
    save_draft_to(
        &profile.0,
        &Doc::new(first_id, "b.md", Some(b.clone()), "B draft"),
    )
    .unwrap();
    save_draft_to(
        &profile.0,
        &Doc::new(second_id, "未命名", None, "another draft"),
    )
    .unwrap();
    let state = restore_session(Some(&profile.0), None);
    assert_eq!(state.docs.len(), 3);
    let ids: std::collections::HashSet<_> = state.docs.iter().map(|d| d.id).collect();
    assert_eq!(ids.len(), state.docs.len());
    assert!(ids.iter().all(|id| *id < state.next_id));
    assert_eq!(state.docs[0].text.text, "A on disk");
    assert!(!state.docs[0].dirty);
    assert_eq!(state.docs[1].text.text, "B draft");
    assert_eq!(state.docs[1].id, first_id);
    assert_eq!(state.docs[2].text.text, "another draft");
    assert_eq!(state.docs[2].id, second_id);
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "B on disk");
}

#[test]
fn help_is_explicit_and_does_not_select_an_unrelated_document() {
    let mut state = empty_session();
    state.docs.push(Doc::new(2, "existing.md", None, "keep me"));
    state.next_id = 3;
    let mut tx = Tx::default();
    state.open_quick_start(&mut tx);
    assert_eq!(state.doc().title, "快速入门");
    assert!(state.doc().text.text.contains("大纲"));
    state.open_markdown_guide(&mut tx);
    assert_eq!(state.doc().title, "Markdown 参考");
    state.open_shortcuts(&mut tx);
    let count = state.docs.len();
    state.open_markdown_guide(&mut tx);
    assert_eq!(state.docs.len(), count);
    assert_eq!(state.docs[1].text.text, "keep me");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn help_menu_uses_project_links_and_local_guides() {
    let mut rt = desktop(1.25);
    let home = "https://github.com/xue-ding-e/typora-rune";
    for (label, suffix) in [("项目主页", ""), ("反馈问题", "/issues"), ("版本与下载", "/releases")] {
        rt.click("menu-item-6");
        rt.frame(1.0 / 60.0);
        rt.click_by_role("menuitem", label);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.take_url_requests(), vec![format!("{home}{suffix}")]);
    }
    for label in ["快速入门", "Markdown 参考", "快捷键"] {
        rt.click("menu-item-6");
        rt.frame(1.0 / 60.0);
        rt.click_by_role("menuitem", label);
        rt.frame(1.0 / 60.0);
        assert!(rt.take_url_requests().is_empty());
        assert_eq!(rt.state.doc().title, label);
        assert!(!rt.state.doc().text.text.is_empty());
    }
}

#[test]
fn theme_preferences_round_trip_without_replacing_the_requested_theme() {
    use crate::theme::ThemeName;
    let profile = Profile::new();
    for name in ThemeName::ALL.into_iter().chain(ThemeName::RUNE) {
        let id = name.id();
        assert_eq!(ThemeName::parse(id), Some(name));
        assert_eq!(ThemeName::parse(&format!("{id}.css")), Some(name));
        std::fs::write(prefs_file(&profile.0), format!("theme={id}\n")).unwrap();
        let state = restore_session(Some(&profile.0), None);
        assert_eq!(state.current_theme(), name);
        save_prefs_to(&profile.0, &state).unwrap();
        assert!(std::fs::read_to_string(prefs_file(&profile.0)).unwrap().lines()
            .any(|line| line == format!("theme={id}")));
    }
}

#[test]
fn fresh_profile_is_github_and_saved_night_uses_its_actual_palette() {
    let profile = Profile::new();
    let fresh = restore_session(None, None);
    assert_eq!(fresh.current_theme().id(), "github");
    assert_eq!(parse_prefs("theme=unknown\n").theme_name.id(), "github");
    for (name, dark, values) in [
        ("github", false, [0xffffff, 0xfafafa, 0x333333, 0x333333, 0x4183c4, 0xf8f8f8, 0xdfe2e5, 0x777777]),
        ("night", true, [0x363b40, 0x2e3033, 0xb8bfc6, 0xdedede, 0xe0e0e0, 0x333333, 0x474d54, 0x9da2a6]),
    ] {
        std::fs::write(prefs_file(&profile.0), format!("theme={name}\n")).unwrap();
        let state = restore_session(Some(&profile.0), None);
        let p = state.palette();
        assert_eq!(p.name.id(), name);
        assert_eq!(p.dark, dark);
        let html = state.current_html_for_export();
        assert!(html.contains(&format!("· {}", p.name.label())));
        assert!(html.contains("@page{background-color:var(--page)}"));
        for (color, expected) in [p.editor_bg, p.sidebar_bg, p.text, p.heading, p.link, p.code_bg,
                                  p.table_border, p.quote_text].into_iter().zip(values) {
            assert_eq!(color, rune::Color::srgb(expected), "{name}");
            if color != p.sidebar_bg {
                assert!(html.contains(&format!("#{expected:06X}")), "{name} {expected:06x}");
            }
        }
    }
}

#[test]
fn blank_sidebar_only_shows_the_hint_and_bottom_control_on_hover() {
    for scale in [1.0, 1.25, 1.5] {
        let mut rt = desktop(scale);
        move_pointer(&mut rt, 705.0, 350.0);
        for key in [
            "sidebar-empty-hint",
            "sidebar-location",
            "sidebar-open-folder",
            "file-1",
            "workspace-root",
        ] {
            assert!(rt.find(key).is_none(), "extra element at rest: {key}");
        }
        assert!(rt.find("tab-文件").is_some() && rt.find("tab-大纲").is_some());
        let page = rt.find("writing-editor");
        move_pointer(&mut rt, 80.0, 330.0);
        let (hx, hy) = rt.find("sidebar-empty-hint").expect("hint when hovering");
        let (fx, fy) = rt.find("sidebar-location").expect("bottom location button");
        assert!(
            (hx - 136.0).abs() < 2.0 && (hy - 423.0).abs() < 6.0,
            "hint at {hx}, {hy}"
        );
        assert!(
            (fx - 136.0).abs() < 2.0 && (fy - 785.0).abs() < 2.0,
            "footer at {fx}, {fy}"
        );
        assert_eq!(page, rt.find("writing-editor"));
        assert!(
            rt.find("sidebar-open-folder").is_none(),
            "menu action must not be in the file list"
        );
        move_pointer(&mut rt, fx, fy);
        assert!(rt.find("sidebar-location").is_some());
        move_pointer(&mut rt, 705.0, 350.0);
        assert!(rt.find("sidebar-location").is_none());
        assert!(rt.find("sidebar-empty-hint").is_none());
        rt.ime(rune::Ime::Commit("继续写作".into()));
        rt.frame(1.0 / 60.0);
        assert_eq!(
            rt.state.doc().text.text,
            "继续写作",
            "hover must preserve focus"
        );
        assert!(rt.find("file-1").is_none(), "a draft is not a disk file");
    }
}

#[test]
fn sidebar_wheel_down_dismisses_find_and_restores_blank_page_focus() {
    for scale in [1.0, 1.25, 1.5] {
        let mut rt = desktop(scale);
        move_pointer(&mut rt, 80.0, 330.0);
        wheel_at(&mut rt, "sidebar-empty-area", 48.0);
        assert_eq!(rt.state.sidebar_tab, SidebarTab::Find);
        assert!(rt.find("sidebar-find-input").is_some());
        rt.ime(rune::Ime::Commit("关键词".into()));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.find_query.text, "关键词");
        wheel_at(&mut rt, "sidebar-empty-area", -48.0);
        assert!(!rt.state.find_open && !rt.state.find_bar_open);
        assert_eq!(rt.state.sidebar_tab, SidebarTab::Files);
        assert!(rt.find("sidebar-find-input").is_none());
        assert!(rt.find("tab-大纲").is_some());
        assert!(rt.state.status.is_empty());
        rt.ime(rune::Ime::Commit("继续写".into()));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.doc().text.text, "继续写");
        assert_eq!(rt.state.find_query.text, "关键词");
    }
}

fn wheel_at(rt: &mut rune::Runtime<State>, key: &str, dy: f32) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing {key}"));
    rt.wheel_event(rune::WheelEvent::new(0.0, dy).at(x, y).notch(true));
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
}

#[test]
fn sidebar_wheel_searches_the_selected_outline_and_restores_all_headings() {
    let mut rt = desktop(1.25);
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new("# 简介\n\n## 第二节\n\n## 结尾");
        s.writing_doc = None;
        s.find_query = TextEdit::new("正文查找");
    });
    rt.frame(1.0 / 60.0);
    rt.click("tab-大纲");
    rt.frame(1.0 / 60.0);
    wheel_at(&mut rt, "outline-1", 48.0);
    assert!(rt.find("sidebar-find-input").is_some());
    assert_eq!(rt.state.sidebar_tab, SidebarTab::Outline);
    assert!(rt.find("outline-0").is_some());
    rt.ime(rune::Ime::Commit("第二".into()));
    rt.frame(1.0 / 60.0);
    assert!(rt.find("outline-0").is_none() && rt.find("outline-1").is_some());
    wheel_at(&mut rt, "outline-1", -48.0);
    assert_eq!(rt.state.sidebar_tab, SidebarTab::Outline);
    assert!(rt.find("sidebar-find-input").is_none());
    assert!(rt.find("outline-0").is_some() && rt.find("outline-2").is_some());
    assert_eq!(rt.state.find_query.text, "正文查找");
    assert!(!rt.state.doc().dirty);

    wheel_at(&mut rt, "outline-0", 48.0);
    rt.ime(rune::Ime::Commit("找不到的标题".into()));
    rt.frame(1.0 / 60.0);
    assert!(rt.find("sidebar-empty-area").is_some());
    rt.click("sidebar-close-filter");
    rt.frame(1.0 / 60.0);
    assert!(rt.find("outline-0").is_some());
    assert!(!rt.state.find_open);
    wheel_at(&mut rt, "tab-大纲", 48.0);
    assert!(rt.find("sidebar-find-input").is_some());
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("sidebar-find-input").is_none());
    assert_eq!(rt.state.sidebar_tab, SidebarTab::Outline);
}

#[test]
fn sidebar_wheel_also_works_over_empty_outline_and_find_field() {
    let mut rt = desktop(1.0);
    rt.click("tab-大纲");
    rt.frame(1.0 / 60.0);
    wheel_at(&mut rt, "sidebar-empty-area", 48.0);
    assert!(rt.find("sidebar-find-input").is_some());
    wheel_at(&mut rt, "sidebar-find-input", -48.0);
    assert!(rt.find("sidebar-find-input").is_none());
    assert_eq!(rt.state.sidebar_tab, SidebarTab::Outline);
    rt.click("tab-文件");
    rt.frame(1.0 / 60.0);
    wheel_at(&mut rt, "sidebar-empty-area", 48.0);
    wheel_at(&mut rt, "sidebar-find-input", -48.0);
    assert_eq!(rt.state.sidebar_tab, SidebarTab::Files);
    assert!(!rt.state.find_open);
}

#[test]
fn sidebar_wheel_respects_long_lists_and_switching_to_an_empty_outline() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| {
        let headings = (0..45).map(|i| format!("## 标题 {i}\n\n")).collect::<String>();
        s.docs = (1..=16)
            .map(|id| Doc::new(id, &format!("note-{id}.md"), None, &headings))
            .collect();
        s.writing_doc = None;
    });
    rt.frame(1.0 / 60.0);
    for (tab, scroller) in [("tab-大纲", "outline-scroll"), ("tab-文件", "sidebar-scroll")] {
        rt.click(tab);
        rt.frame(1.0 / 60.0);
        wheel_at(&mut rt, scroller, -240.0);
        let offset = rt.state.sidebar_scroll_y;
        assert!(offset > 48.0, "{tab} did not scroll: {offset}");
        wheel_at(&mut rt, scroller, 48.0);
        assert!(rt.state.sidebar_scroll_y < offset);
        assert!(!rt.state.find_open);
        wheel_at(&mut rt, scroller, 500.0);
        assert!(!rt.state.find_open, "the first event only reaches the top");
        wheel_at(&mut rt, scroller, 48.0);
        assert!(rt.find("sidebar-find-input").is_some());
        wheel_at(&mut rt, scroller, -48.0);
        assert!(!rt.state.find_open);
        assert!(rt.state.sidebar_scroll_y <= 0.5, "dismissing also scrolled the list");
    }

    wheel_at(&mut rt, "sidebar-scroll", -200.0);
    assert!(rt.state.sidebar_scroll_y > 0.5);
    rt.update(|s, _| s.doc_mut().text = TextEdit::new("只有正文"));
    rt.click("tab-大纲");
    rt.frame(1.0 / 60.0);
    wheel_at(&mut rt, "sidebar-empty-area", 48.0);
    assert!(rt.find("sidebar-find-input").is_some());
}

#[test]
fn sidebar_wheel_ignores_modifiers_momentum_overlays_and_editor_replace() {
    let mut rt = desktop(1.0);
    let (x, y) = rt.find("sidebar-empty-area").unwrap();
    for dy in [48.0, -48.0] {
        let ev = rune::WheelEvent::new(0.0, dy).at(x, y);
        for ignored in [
            ev.mods(rune::Mods { ctrl: true, ..Default::default() }),
            ev.momentum(true),
            ev.cancelled(true),
            rune::WheelEvent::new(dy, 0.0).at(x, y),
            ev.at(680.0, 320.0),
        ] {
            rt.wheel_ended();
            rt.wheel_event(ignored);
            rt.frame(1.0 / 60.0);
            assert_eq!(rt.state.find_open, dy < 0.0);
        }
        rt.update(|s, _| s.about_open = true);
        rt.frame(1.0 / 60.0);
        rt.wheel_event(ev);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.find_open, dy < 0.0);
        rt.update(|s, _| s.about_open = false);
        rt.frame(1.0 / 60.0);
        rt.wheel_ended();
        rt.frame(0.4);
        wheel_at(&mut rt, "sidebar-empty-area", dy);
        assert_eq!(rt.state.find_open, dy > 0.0);
    }
    rt.update(|s, tx| s.open_find(tx, true));
    rt.frame(1.0 / 60.0);
    wheel_at(&mut rt, "sidebar-empty-area", -48.0);
    wheel_at(&mut rt, "sidebar-empty-area", 48.0);
    assert!(rt.state.replace_open && rt.state.find_bar_open && !rt.state.find_open);
}

#[test]
fn sidebar_location_menu_opens_folder_picker_and_preserves_cancelled_page() {
    let mut rt = desktop(1.25);
    let profile = Profile::new();
    let folder = profile.0.join("笔记");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("真实文件.md"), "# 标题").unwrap();
    move_pointer(&mut rt, 100.0, 300.0);
    rt.click("sidebar-location");
    assert!(rt.state.sidebar_menu_open);
    assert!(rt.file_dialog().is_none());
    assert!(rt.find("sidebar-location-menu").is_some());
    assert!(rt.find("sidebar-new").is_none());
    rt.click("sidebar-open-folder");
    assert!(!rt.state.sidebar_menu_open);
    assert_eq!(
        rt.file_dialog().map(|(kind, _)| kind),
        Some(rune::FileDialogKind::Folder)
    );
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(1.0 / 60.0);
    assert!(rt.state.is_pristine_session());
    assert!(rt.state.status.is_empty());
    move_pointer(&mut rt, 100.0, 300.0);
    rt.click("sidebar-location");
    rt.click("sidebar-open-folder");
    rt.resolve_file_dialog(Some(folder)).unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.workspace_name, "笔记");
    assert_eq!(rt.state.doc().title, "真实文件.md");
    move_pointer(&mut rt, 700.0, 500.0);
    assert!(rt.find("sidebar-empty-hint").is_none());
    assert!(rt.find("sidebar-location").is_none());
    assert!(rt.find(&format!("file-{}", rt.state.doc().id)).is_some());
}

#[test]
fn dismiss_sidebar_menu_without_editing_or_accidentally_opening_a_picker() {
    let mut rt = desktop(1.0);
    move_pointer(&mut rt, 50.0, 300.0);
    rt.click("sidebar-location");
    rt.key(rune::KeyEvent {
        key: rune::Key::Escape,
        mods: rune::Mods::default(),
    });
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.sidebar_menu_open);
    move_pointer(&mut rt, 70.0, 320.0);
    rt.click("sidebar-location");
    rt.pointer_move(720.0, 300.0);
    rt.pointer_down(720.0, 300.0);
    rt.pointer_up(720.0, 300.0);
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.sidebar_menu_open);
    assert!(rt.file_dialog().is_none());
    assert!(rt.state.is_pristine_session());
}

#[test]
fn native_backend_is_enabled_and_open_save_as_and_folder_requests_are_distinct() {
    // This API is compiled out without native-file-dialog. Simulated answers
    // alone still work with the stub and would miss the v62 packaging bug.
    let _native = rune::FileDialogs::native();
    let mut rt = desktop(1.25);
    let profile = Profile::new();
    let original = profile.0.join("文档.md");
    let copy = profile.0.join("副本.md");
    std::fs::write(&original, "# 文件内容").unwrap();
    rt.update(|state, tx| state.open_dialog(tx));
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.file_dialog().map(|(kind, _)| kind),
        Some(rune::FileDialogKind::Open)
    );
    assert!(rt.file_dialog_multiple());
    rt.resolve_file_dialog_files(Some(vec![original.clone()]))
        .unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().path.as_ref(), Some(&original));
    rt.update(|state, tx| state.save_as(tx));
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.file_dialog().map(|(kind, _)| kind),
        Some(rune::FileDialogKind::Save)
    );
    rt.resolve_file_dialog(Some(copy.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(std::fs::read_to_string(&copy).unwrap(), "# 文件内容");
    assert_eq!(rt.state.doc().path.as_ref(), Some(&copy));
    let mut mods = rune::Mods::default();
    mods.cmd = true;
    mods.ctrl = true;
    mods.shift = true;
    rt.key(rune::KeyEvent {
        key: rune::Key::Command('o'),
        mods,
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(
        rt.file_dialog().map(|(kind, _)| kind),
        Some(rune::FileDialogKind::Folder)
    );
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().path.as_ref(), Some(&copy));
}

#[test]
fn autosave_recovers_an_uncommitted_rich_block_and_clears_a_cancelled_edit() {
    let profile = Profile::new();
    let mut state = restore_session(None, None);
    state.doc_mut().text.text = "hello **world**".into();
    assert!(state.begin_block(0));
    state.block_visual.set_selection(0, 5);
    state.block_visual.insert("你好");
    state.autosave_active_draft_to(&profile.0).unwrap();
    let drafts = load_drafts_from(&profile.0);
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].text, "你好 **world**");
    let recovered = restore_session(Some(&profile.0), None);
    assert_eq!(recovered.doc().text.text, "你好 **world**");
    assert!(recovered.doc().dirty);
    assert_eq!(state.doc().text.text, "hello **world**");
    assert!(state.editing_block.is_some());
    state.cancel_block();
    state.autosave_active_draft_to(&profile.0).unwrap();
    assert!(load_drafts_from(&profile.0).is_empty());
}

#[cfg(not(target_os = "macos"))]
#[test]
fn window_deactivation_dismisses_menu_and_preserves_document() {
    let mut rt = desktop(1.25);
    rt.ime(rune::Ime::Commit("未保存的内容".into()));
    rt.click("menu-item-0");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menu, Some(0));
    rt.window_focus(false);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menu, None);
    assert!(rt.find("file-menu").is_none());
    assert_eq!(rt.state.doc().text.text, "未保存的内容");
    assert!(rt.state.doc().dirty);
    rt.window_focus(true);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menu, None);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn paragraph_list_keys_and_heading_keys_do_not_conflict_with_zoom() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.writing_doc = Some(s.doc().id);
        s.doc_mut().text.text = "你好 world".into();
        s.doc_mut().text.anchor = 0;
        s.doc_mut().text.focus = 0;
        tx.focus_when_shown("writing-editor", false);
    });
    rt.frame(1.0 / 60.0);
    let mut mods = rune::Mods::default();
    mods.cmd = true;
    mods.ctrl = true;
    let mut shifted = mods;
    shifted.shift = true;
    let initial_size = rt.state.editor_font_size;
    rt.key(rune::KeyEvent { key: rune::Key::Command('['), mods: shifted });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "1. 你好 world");
    rt.key(rune::KeyEvent { key: rune::Key::Command(']'), mods: shifted });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "- 你好 world");
    rt.key(rune::KeyEvent { key: rune::Key::Command('x'), mods: shifted });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "- [ ] 你好 world");
    rt.update(|s, _| {
        s.doc_mut().text.text = "你好 world".into();
        s.doc_mut().text.anchor = 0;
        s.doc_mut().text.focus = 0;
    });
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent { key: rune::Key::Command('='), mods });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "# 你好 world");
    assert_eq!(rt.state.editor_font_size, initial_size);
    rt.key(rune::KeyEvent { key: rune::Key::Command('0'), mods });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "你好 world");
    rt.key(rune::KeyEvent { key: rune::Key::Command('='), mods: shifted });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.editor_font_size > initial_size);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn all_menu_panels_are_distinct_and_file_actions_are_real() {
    let mut rt = desktop(1.25);
    let profile = Profile::new();
    let path = profile.0.join("菜单.md");
    std::fs::write(&path, "原始文件").unwrap();
    let widths = [241.0, 231.0, 264.0, 193.0, 246.0, 128.0, 242.0];
    for (idx, expected) in widths.into_iter().enumerate() {
        rt.update(move |s, _| { s.menu = Some(idx); s.menu_submenu = None; });
        rt.frame(1.0 / 60.0);
        rt.settle_all();
        let key = ["file-menu", "edit-menu", "paragraph-menu", "format-menu", "view-menu", "themes-menu", "help-menu"][idx];
        let panel = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
        assert!(panel.rect[2] >= expected - 1.0 && panel.rect[2] <= expected + 49.0, "{idx}: {:?}", panel.rect);
        assert_eq!(panel.fill, rt.state.palette().menu_panel);
        assert!(panel.radius >= 11.0);
        rt.window_focus(false);
        rt.frame(1.0 / 60.0);
        assert!(rt.state.menu.is_none());
        rt.window_focus(true);
        rt.frame(1.0 / 60.0);
    }
    rt.update(|s, _| s.menu = Some(0));
    rt.frame(1.0 / 60.0);
    let props = rt.elements().into_iter().find(|e| e.label.as_deref() == Some("属性…")).unwrap();
    assert!(props.disabled);
    rt.update(|s, tx| {
        s.dismiss_transient_menus();
        s.open_path(path.clone(), tx);
        s.menu = Some(0);
    });
    rt.frame(1.0 / 60.0);
    let props = rt.elements().into_iter().find(|e| e.label.as_deref() == Some("属性…")).unwrap();
    assert!(!props.disabled);
    rt.click("submenu-export");
    rt.frame(1.0 / 60.0);
    assert!(rt.find("submenu-export-sub-menu").is_some());
    rt.window_focus(false);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.menu_submenu.is_none());
    assert!(rt.find("submenu-export-sub-menu").is_none());
    rt.window_focus(true);
    rt.frame(1.0 / 60.0);
    std::fs::write(&path, "磁盘更新").unwrap();
    rt.update(|s, tx| s.reload_active(tx));
    assert_eq!(rt.state.doc().text.text, "磁盘更新");
    rt.update(|s, tx| {
        s.doc_mut().text.text = "未保存".into();
        s.doc_mut().dirty = true;
        s.reload_active(tx);
    });
    assert!(rt.state.revert_confirm.is_some());
    assert_eq!(rt.state.doc().text.text, "未保存");
    rt.update(|s, tx| { s.cancel_revert(); s.save_all_open(tx); });
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "未保存");
    assert!(!rt.state.doc().dirty);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn all_five_theme_menu_entries_apply_distinct_palettes_and_persist() {
    use crate::theme::ThemeName;
    let mut rt = desktop(1.25);
    let profile = Profile::new();
    let mut palettes = Vec::new();
    for name in ThemeName::ALL {
        rt.update(|s, _| s.menu = Some(5));
        rt.frame(1.0 / 60.0);
        rt.click(&format!("theme-choice-{}", name.id()));
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.current_theme(), name);
        assert_eq!(rt.state.palette().dark, name.dark());
        assert!(rt.state.menu.is_none());
        let palette = rt.state.palette();
        let tuple = (palette.editor_bg, palette.text, palette.heading, palette.link);
        assert!(!palettes.contains(&tuple), "duplicate theme {:?}", name);
        palettes.push(tuple);
        save_prefs_to(&profile.0, &rt.state).unwrap();
        let recovered = restore_session(Some(&profile.0), None);
        assert_eq!(recovered.current_theme(), name);
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn view_word_count_window_is_dismissible_and_does_not_edit_content() {
    let mut rt = desktop(1.0);
    rt.ime(rune::Ime::Commit("hello 世界".into()));
    rt.click("menu-item-4");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "字数统计窗口");
    rt.frame(1.0 / 60.0);
    assert!(rt.find("word-count-dialog").is_some());
    assert_eq!(rt.state.doc().text.text, "hello 世界");
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.word_count_open);
    assert!(rt.find("word-count-dialog").is_none());
    assert_eq!(rt.state.doc().text.text, "hello 世界");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn paragraph_task_menu_updates_nested_child_and_saves_without_changing_siblings() {
    let mut rt = desktop(1.0);
    let profile = Profile::new();
    let path = profile.0.join("nested-tasks.md");
    let original = "- [x] parent\n  - [ ] 子项\n  - ordinary [x] text";
    std::fs::write(&path, original).unwrap();
    rt.update(|s, tx| {
        s.open_path(path.clone(), tx);
        s.view_mode = ViewMode::Source;
        let child = s.doc().text.text.find("子项").unwrap();
        s.select(child, child);
    });
    rt.frame(1.0 / 60.0);
    for (label, expected) in [
        ("标记为已完成", original.replacen("- [ ] 子项", "- [x] 子项", 1)),
        ("标记为未完成", original.to_owned()),
    ] {
        rt.click("menu-item-2");
        rt.frame(1.0 / 60.0);
        rt.click("submenu-task");
        rt.frame(1.0 / 60.0);
        assert!(rt.find("submenu-task-sub-menu").is_some());
        rt.click_by_role("menuitem", label);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.doc().text.text, expected);
        assert!(rt.state.menu.is_none());
        rt.update(|s, tx| s.save(tx));
        assert_eq!(std::fs::read_to_string(&path).unwrap(), expected);
    }
    rt.update(|s, tx| { assert!(s.undo(tx)); s.save(tx); });
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        original.replacen("- [ ] 子项", "- [x] 子项", 1),
    );
    rt.update(|s, tx| s.reload_active(tx));
    assert_eq!(rt.state.doc().text.text, std::fs::read_to_string(path).unwrap());
}

#[cfg(not(target_os = "macos"))]
#[test]
fn menubar_hover_keyboard_and_submenu_escape_preserve_editor() {
    let mut rt = desktop(1.0);
    rt.ime(rune::Ime::Commit("未保存".into()));
    rt.click("menu-item-0");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menu, Some(0));
    let edit = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("menu-item-1")).unwrap();
    move_pointer(&mut rt, edit.rect[0] + edit.rect[2] / 2.0, edit.rect[1] + edit.rect[3] / 2.0);
    assert_eq!(rt.state.menu, Some(1));
    rt.key(rune::KeyEvent { key: rune::Key::Right, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menu, Some(2));
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menu, None);
    assert_eq!(rt.state.doc().text.text, "未保存");
    rt.click("menu-item-0");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-export");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menu_submenu, Some("export"));
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menu_submenu, None);
    assert_eq!(rt.state.menu, Some(0));
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: rune::Mods::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.menu, None);
    assert_eq!(rt.state.doc().text.text, "未保存");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn edit_menu_moves_selected_lines_and_undoes_without_losing_cjk() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("甲\n乙\n丙");
        s.view_mode = ViewMode::Source;
        s.select("甲\n".len(), "甲\n乙".len());
        s.reset_history();
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-1");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "上移该行");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "乙\n甲\n丙");
    assert_eq!(rt.state.doc().text.selected(), "乙");
    rt.key(rune::KeyEvent { key: rune::Key::Down, mods: rune::Mods { alt: true, ..Default::default() } });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "甲\n乙\n丙");
    assert_eq!(rt.state.doc().text.selected(), "乙");
    rt.update(|s, tx| { assert!(s.undo(tx)); });
    assert_eq!(rt.state.doc().text.text, "乙\n甲\n丙");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn view_read_only_mode_blocks_real_inputs_and_restores_editing() {
    let mut rt = desktop(1.0);
    rt.ime(rune::Ime::Commit("正文".into()));
    rt.click("menu-item-4");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitemcheckbox", "只读模式");
    rt.frame(1.0 / 60.0);
    rt.click("editor-area");
    rt.ime(rune::Ime::Commit("不能插入".into()));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "正文");
    assert!(rt.state.editing_block.is_none());
    rt.click("menu-item-4");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitemcheckbox", "只读模式");
    rt.frame(1.0 / 60.0);
    rt.update(|s, tx| {
        s.view_mode = ViewMode::Source;
        let end = s.doc().text.text.len();
        s.select(end, end);
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.ime(rune::Ime::Commit("继续".into()));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "正文继续");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn edit_menu_copy_variants_have_actual_distinct_clipboard_payloads() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("**中文**");
        s.view_mode = ViewMode::Source;
        let end = s.doc().text.text.len();
        s.select(0, end);
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    for (label, expected) in [
        ("复制为 Markdown", "**中文**"),
        ("复制为纯文本", "中文"),
        ("复制为 HTML 代码", "<p><strong>中文</strong></p>\n"),
    ] {
        rt.click("menu-item-1");
        rt.frame(1.0 / 60.0);
        rt.click_by_role("menuitem", label);
        rt.frame(1.0 / 60.0);
        let clipboard = rt.take_copy_request().expect("menu must produce a clipboard write");
        assert_eq!(clipboard.content().text(), expected, "{label}");
        assert_eq!(rt.state.doc().text.text, "**中文**");
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn paragraph_table_menu_inserts_and_deletes_real_body_rows() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("| A | B |\n| --- | --- |\n| x\\|y | 中文 |\n\n尾部");
        s.view_mode = ViewMode::Source;
        let caret = s.doc().text.text.find("中文").unwrap();
        s.select(caret, caret);
        s.reset_history();
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-2");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-table");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "在下方插入行");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "| A | B |\n| --- | --- |\n| x\\|y | 中文 |\n|  |  |\n\n尾部");
    rt.click("menu-item-2");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-table");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "删除当前行");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "| A | B |\n| --- | --- |\n| x\\|y | 中文 |\n\n尾部");
    rt.update(|s, tx| { assert!(s.undo(tx)); });
    assert!(rt.state.doc().text.text.contains("|  |  |"));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn paragraph_table_menu_inserts_columns_and_aligns_without_losing_source() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("| A | B |\n| --- | --- |\n| x\\|y | 中文 |");
        s.view_mode = ViewMode::Source;
        let caret = s.doc().text.text.find("中文").unwrap();
        s.select(caret, caret);
        s.reset_history();
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    for label in ["在左侧插入列", "居中对齐", "删除当前列"] {
        rt.click("menu-item-2");
        rt.frame(1.0 / 60.0);
        rt.click("submenu-table");
        rt.frame(1.0 / 60.0);
        rt.click_by_role("menuitem", label);
        rt.frame(1.0 / 60.0);
        if label == "居中对齐" {
            assert!(rt.state.doc().text.text.contains("| --- | :---: | --- |"));
        }
    }
    assert_eq!(rt.state.doc().text.text, "| A | B |\n| --- | --- |\n| x\\|y | 中文 |");
}

#[test]
fn menu_delete_uses_graphemes_instead_of_scalars() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("👩‍💻e\u{301}尾");
        s.select(0, 0);
        s.reset_history();
        assert!(s.delete_at_caret(tx));
        assert_eq!(s.doc().text.text, "e\u{301}尾");
        assert!(s.delete_at_caret(tx));
        assert_eq!(s.doc().text.text, "尾");
        assert!(s.undo(tx));
        assert_eq!(s.doc().text.text, "e\u{301}尾");
    });
}

#[cfg(not(target_os = "macos"))]
#[test]
fn paragraph_list_indent_menu_operates_on_live_block_and_undo_restores_it() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        let source = "- parent\n- 中文\n  - child\n- next";
        s.doc_mut().text = TextEdit::new(source);
        s.start_block(0, tx);
        let caret = s.block_edit.text.find("中文").unwrap();
        s.block_edit.set_selection(caret, caret);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-2");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-list-indent");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "增加缩进");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "- parent\n  - 中文\n    - child\n- next");
    assert!(rt.state.editing_block.is_some());
    rt.update(|s, tx| { assert!(s.undo(tx)); });
    assert_eq!(rt.state.doc().text.text, "- parent\n- 中文\n  - child\n- next");
    assert!(rt.state.editing_block.is_some());
}

#[cfg(not(target_os = "macos"))]
#[test]
fn format_link_submenu_copies_url_and_unlinks_with_undo() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        let source = "[**中文**](https://example.org/a_(b))";
        s.doc_mut().text = TextEdit::new(source);
        s.view_mode = ViewMode::Source;
        let caret = source.find("中文").unwrap();
        s.select(caret, caret);
        s.reset_history();
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-3");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-link");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "复制链接地址");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.take_copy_request().unwrap().content().text(), "https://example.org/a_(b)");
    rt.click("menu-item-3");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-link");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "移除链接");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "**中文**");
    rt.update(|s, tx| { assert!(s.undo(tx)); });
    assert_eq!(rt.state.doc().text.text, "[**中文**](https://example.org/a_(b))");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn edit_line_endings_menu_round_trips_without_trimming() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("甲\n乙  \n");
        s.view_mode = ViewMode::Source;
        s.select("甲\n".len(), "甲\n".len());
        s.reset_history();
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-1");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-line-endings");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "CRLF（Windows）");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "甲\r\n乙  \r\n");
    assert_eq!(rt.state.doc().text.focus, "甲\r\n".len());
    rt.update(|s, tx| { assert!(s.undo(tx)); });
    assert_eq!(rt.state.doc().text.text, "甲\n乙  \n");
}

#[cfg(not(target_os = "macos"))]
#[test]
fn smart_punctuation_menu_controls_actual_typing_and_saved_preferences() {
    let mut rt = desktop(1.0);
    rt.click("menu-item-1");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-smart-punctuation");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitemcheckbox", "智能引号");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.smart_quotes);
    rt.click("writing-editor");
    rt.key(rune::KeyEvent { key: rune::Key::Text("\"".into()), mods: Default::default() });
    rt.key(rune::KeyEvent { key: rune::Key::Text("a".into()), mods: Default::default() });
    rt.key(rune::KeyEvent { key: rune::Key::Text("\"".into()), mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "“a”");
    let prefs = parse_prefs("smart_quotes=true\nsmart_dashes=true\nspellcheck=true\n");
    rt.update(|s, _| { s.apply_prefs(prefs); });
    assert!(rt.state.smart_quotes && rt.state.smart_dashes && rt.state.spellcheck);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn view_focus_toolbar_and_typewriter_commands_change_real_layout() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("前段\n\n当前段落\n\n后段");
        s.doc_mut().text.set_selection("前段\n\n".len(), "前段\n\n".len());
        s.start_block(1, tx);
    });
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent { key: rune::Key::Function(8), mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.focus_mode);
    rt.settle_all();
    for _ in 0..20 { rt.frame(1.0 / 60.0); }
    let (_, opacity) = rt.presented("block-0").expect("previous paragraph drawn");
    assert!(opacity < 0.5, "non-active paragraph should be dimmed: {opacity}");
    rt.key(rune::KeyEvent { key: rune::Key::Function(9), mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.typewriter_mode);
    rt.settle_all();
    assert!(rt.state.scroll_y >= 0.0);
    rt.click("menu-item-4");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitemcheckbox", "工具栏");
    rt.frame(1.0 / 60.0);
    assert!(rt.find("toolbar-bold").is_some());
    rt.update(|s, _| {
        s.block_visual.set_selection(0, s.block_visual.text.len());
    });
    rt.frame(1.0 / 60.0);
    rt.click("toolbar-bold");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.block_visual.marks().iter().any(|m| m.mark == rune::Mark::Bold));
    rt.key(rune::KeyEvent { key: rune::Key::Function(8), mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.focus_mode);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn image_menu_writes_a_decodable_image_to_the_clipboard() {
    let mut rt = desktop(1.0);
    let profile = Profile::new();
    let image = profile.0.join("图 片.png");
    std::fs::copy("fixtures/assets/river-at-dawn.png", &image).unwrap();
    rt.update(|s, tx| {
        let source = "![说明](<图 片.png>)";
        s.doc_mut().text = TextEdit::new(source);
        s.doc_mut().path = Some(profile.0.join("doc.md"));
        s.view_mode = ViewMode::Source;
        s.select(2, 2);
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-1");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "拷贝图片");
    rt.frame(1.0 / 60.0);
    let mut payload = rt.take_copy_request().expect("image clipboard request");
    assert!(payload.content().image().is_none(), "PNG encoding is deferred");
    payload.encode_image().unwrap();
    assert!(payload.content().image().is_some());
}

#[test]
fn whitespace_commands_preserve_hard_breaks_and_fenced_code() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("甲   \n乙 \n\n```\ncode   \n```\n尾 ");
        s.view_mode = ViewMode::Source;
        let caret = s.doc().text.text.len();
        s.select(caret, caret);
        s.reset_history();
        assert!(s.trim_line_trailing_spaces(tx));
        assert_eq!(s.doc().text.text, "甲  \n乙\n\n```\ncode   \n```\n尾");
        assert!(s.ensure_final_newline(tx));
        assert!(s.doc().text.text.ends_with("尾\n"));
        assert!(s.undo(tx));
        assert!(s.doc().text.text.ends_with("尾"));
    });
}

#[test]
fn simplified_copy_provides_plain_and_html_clipboard_formats() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("**中文**");
        s.view_mode = ViewMode::Source;
        s.select(0, s.doc().text.text.len());
        assert!(s.edit_copy_simplified(tx));
    });
    let payload = rt.take_copy_request().unwrap();
    assert_eq!(payload.content().text(), "中文");
    assert!(payload.content().html().unwrap().contains("<strong>中文</strong>"));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn paragraph_insert_menu_mounts_empty_live_editor_and_preserves_neighbors() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("第一段\n\n第二段");
        s.start_block(0, tx);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-2");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "在下方插入段落");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.block_range, Some("第一段\n\n".len().."第一段\n\n".len()));
    assert!(rt.find("block-editor").is_some());
    rt.ime(rune::Ime::Commit("新段落".into()));
    rt.frame(1.0 / 60.0);
    rt.update(|s, tx| s.finish_block(tx));
    assert_eq!(rt.state.doc().text.text, "第一段\n\n新段落\n\n第二段");
}

#[test]
fn reference_link_conversion_preserves_label_title_and_existing_definition() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("[**中文**](https://example.org/a_(b) \"标题\")\n\n[ref-1]: https://example.com");
        s.view_mode = ViewMode::Source;
        s.select(3, 3);
        assert!(s.convert_link_to_reference(tx));
        let result = &s.doc().text.text;
        assert!(result.starts_with("[**中文**][ref-2]"));
        assert!(result.contains("[ref-1]: https://example.com"));
        assert!(result.contains("[ref-2]: https://example.org/a_(b) \"标题\""));
        let parser = rune_markdown::Parser::new_ext(result, rune_markdown::Options::all());
        let def = parser.reference_definitions().get("ref-2").unwrap();
        assert_eq!(def.dest, "https://example.org/a_(b)");
        assert_eq!(def.title.as_deref(), Some("标题"));
    });
}

#[cfg(not(target_os = "macos"))]
#[test]
fn toc_and_yaml_menu_preserve_raw_source_and_display_toc() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("# 第一章\n\n正文\n\n## 第二章");
        s.doc_mut().text.set_selection(0, 0);
        s.view_mode = ViewMode::Source;
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-2");
    rt.frame(1.0 / 60.0);
    rt.wheel(240.0, 680.0, -520.0);
    for _ in 0..25 { rt.frame(1.0 / 60.0); }
    rt.click_by_role("menuitem", "YAML Front Matter");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.doc().text.text.starts_with("---\ntitle: \n---\n\n"));
    rt.update(|s, _| {
        let pos = s.doc().text.text.find("# 第一章").unwrap();
        s.select(pos, pos);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-2");
    rt.frame(1.0 / 60.0);
    rt.wheel(240.0, 680.0, -520.0);
    for _ in 0..25 { rt.frame(1.0 / 60.0); }
    rt.click_by_role("menuitem", "内容目录");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.doc().text.text.contains("[TOC]\n\n# 第一章"));
    assert_eq!(rt.state.outline().len(), 2);
    rt.update(|s, tx| {
        s.toggle_source(tx);
        assert!(s.follow_toc_link("#rune-toc-1", tx));
        assert_eq!(s.active_heading, Some(1));
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("heading-1").is_some());
    assert!(rt.state.doc().text.text.contains("[TOC]"));
}

#[test]
fn toc_export_has_current_document_anchors_and_hides_metadata() {
    let html = crate::services::export::markdown_to_html("---\ntitle: Secret metadata\n---\n\n[TOC]\n\n# 第一章\n\n## 第二章", None, false, None);
    assert!(html.contains("class=\"table-of-contents\""));
    assert!(html.contains("href=\"#rune-toc-1\""));
    assert!(html.contains("id=\"rune-toc-1\""));
    assert!(!html.contains("Secret metadata"));
}

#[test]
fn footnote_insertion_and_navigation_preserve_source_and_existing_ids() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("中文[^1]\n\n[^1]: older");
        s.view_mode = ViewMode::Source;
        s.select("中文".len(), "中文".len());
        assert!(s.insert_footnote(tx));
        assert_eq!(s.doc().text.text, "中文[^2][^1]\n\n[^1]: older\n\n[^2]: ");
        let edits = crate::markdown::extensions::footnote_edits(&s.doc().text.text);
        assert!(edits.iter().any(|e| e.replacement.contains("#rune-footnote-1")));
        assert!(s.follow_toc_link("#rune-footnote-1", tx));
    });
}

#[cfg(not(target_os = "macos"))]
#[test]
fn alerts_menu_wraps_paragraph_and_renders_semantic_label() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("警告内容");
        s.view_mode = ViewMode::Source;
        s.select(0, 0);
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-2");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-alerts");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "Warning");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "> [!WARNING]\n> 警告内容");
    rt.update(State::toggle_source);
    rt.frame(1.0 / 60.0);
    let source = &rt.state.doc().text.text;
    let transformed = rune_kit::markdown::Rendered::new_with_transform(source, rune_kit::markdown::Dialect::default(), &crate::markdown::extensions::transform(source));
    let visible = transformed.texts().collect::<Vec<_>>().join("\n");
    assert!(visible.contains("WARNING"));
    assert!(!visible.contains("[!WARNING]"));
    assert!(visible.contains("警告内容"));
}

#[test]
fn math_tools_copy_and_convert_real_parser_formula() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("甲 $x^2$ 乙");
        s.view_mode = ViewMode::Source;
        let caret = s.doc().text.text.find('x').unwrap();
        s.select(caret, caret);
        assert!(s.math_tool(MathTool::CopyLatex, tx));
    });
    assert_eq!(rt.take_copy_request().unwrap().content().text(), "x^2");
    rt.update(|s, tx| {
        assert!(s.math_tool(MathTool::Display, tx));
        assert!(s.doc().text.text.contains("$$\nx^2\n$$"));
        assert!(s.undo(tx));
        assert_eq!(s.doc().text.text, "甲 $x^2$ 乙");
    });
}

#[test]
fn remove_image_reference_does_not_remove_image_file() {
    let mut rt = desktop(1.0);
    let profile = Profile::new();
    let image = profile.0.join("local.png");
    std::fs::copy("fixtures/assets/river-at-dawn.png", &image).unwrap();
    rt.update(|s, tx| {
        s.doc_mut().path = Some(profile.0.join("note.md"));
        s.doc_mut().text = TextEdit::new("文本 ![说明](local.png) 继续");
        let caret = s.doc().text.text.find("说明").unwrap();
        s.select(caret, caret);
        assert!(s.remove_image_reference(tx));
        assert_eq!(s.doc().text.text, "文本  继续");
        assert!(image.is_file());
        assert!(s.undo(tx));
        assert!(s.doc().text.text.contains("![说明](local.png)"));
    });
}

#[test]
fn named_theme_export_follows_current_palette_and_can_be_turned_off() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new("# 标题");
        s.export_follow_theme = true;
        s.set_theme(theme::ThemeName::Parchment);
        let parchment = s.current_html_for_export();
        assert!(parchment.contains("#FCF5E8"));
        assert!(parchment.contains("· 暖纸"));
        s.set_theme(theme::ThemeName::Sky);
        let sky = s.current_html_for_export();
        assert!(sky.contains("#F1F6FC"));
        assert_ne!(parchment, sky);
        s.export_follow_theme = false;
        assert!(!s.current_html_for_export().contains("· 浅蓝"));
    });
}

#[cfg(not(target_os = "macos"))]
#[test]
fn edit_menu_disables_cut_copy_for_empty_selection() {
    let mut rt = desktop(1.0);
    rt.click("menu-item-1");
    rt.frame(1.0 / 60.0);
    for label in ["剪切", "复制", "复制为纯文本", "复制为 Markdown", "复制为 HTML 代码", "复制内容并简化格式", "删除"] {
        let item = rt.elements().into_iter().find(|e| e.label.as_deref() == Some(label) && e.role == "menuitem").unwrap();
        assert!(item.disabled, "{label} should be disabled");
    }
}

#[test]
fn shared_word_target_preserves_combining_marks_and_apostrophes() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("cafe\u{301} don't");
        s.view_mode = ViewMode::Source;
        s.select(2, 2);
        assert!(s.apply_format(FormatAction::Italic, tx));
        assert_eq!(s.doc().text.text, "*cafe\u{301}* don't");
        let at = s.doc().text.text.find("don't").unwrap() + 1;
        s.select(at, at);
        assert!(s.select_current_word());
        assert_eq!(s.doc().text.selected(), "don't");
    });
}

#[cfg(not(target_os = "macos"))]
#[test]
fn pandoc_menu_import_export_reads_and_writes_real_documents() {
    if std::process::Command::new("pandoc").arg("--version").output().is_err() { return; }
    let mut rt = desktop(1.0);
    let profile = Profile::new();
    let workspace = profile.0.join("workspace");
    std::fs::create_dir(&workspace).unwrap();
    let original = profile.0.join("external.html");
    std::fs::write(&original, "<h1>中文</h1><p><strong>内容</strong></p>").unwrap();
    let target = workspace.join("external.md");
    std::fs::write(&target, "keep").unwrap();
    rt.update(|s, tx| { s.open_folder(workspace.clone(), tx); });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-0");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "导入…");
    rt.frame(1.0 / 60.0);
    rt.resolve_file_dialog_files(Some(vec![original])).unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "keep");
    assert!(rt.state.doc().text.text.contains("# 中文"));
    assert!(rt.state.doc().text.text.contains("**内容**"));
    let exported = profile.0.join("export.rst");
    rt.click("menu-item-0");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-export");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "reStructuredText…");
    rt.frame(1.0 / 60.0);
    rt.resolve_file_dialog(Some(exported.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    let output = std::fs::read_to_string(&exported).unwrap();
    assert!(output.contains("中文") && output.contains("**内容**"));
    // The export menu must pass real documents through the native save
    // callback. Require the embedded-data Pandoc build in full acceptance.
    for (label, extension) in [("Word (.docx)…", "docx"), ("EPUB…", "epub")] {
        let exported = profile.0.join(format!("export.{extension}"));
        rt.click("menu-item-0");
        rt.frame(1.0 / 60.0);
        rt.click("submenu-export");
        rt.frame(1.0 / 60.0);
        rt.click_by_role("menuitem", label);
        rt.frame(1.0 / 60.0);
        rt.resolve_file_dialog(Some(exported.clone())).unwrap();
        rt.frame(1.0 / 60.0);
        if exported.is_file() {
            assert!(std::fs::read(&exported).unwrap().starts_with(b"PK\x03\x04"));
        } else {
            assert!(rt.state.status.contains("Could not find data file"), "{}", rt.state.status);
            assert!(std::env::var_os("TYPORA_RUNE_REQUIRE_BINARY_EXPORT").is_none(), "{}", rt.state.status);
        }
    }
}

#[test]
fn extensions_export_alert_and_footnote_targets_as_html() {
    let html = crate::services::export::markdown_to_html("正文[^note]\n\n> [!WARNING]\n> 谨慎\n\n[^note]: 中文脚注", None, false, None);
    assert!(html.contains("class=\"alert alert-warning\""));
    assert!(html.contains("谨慎"));
    assert!(html.contains("href=\"#rune-footnote-1\""));
    assert!(html.contains("id=\"rune-footnote-1\""));
    assert!(html.contains("中文脚注"));
}

#[test]
fn reference_link_export_preserves_balanced_url_and_hides_definition() {
    let html = crate::services::export::markdown_to_html("[**中文**][ref]\n\n[ref]: https://example.org/a_(b) \"标题\"", None, false, None);
    assert!(html.contains("href=\"https://example.org/a_(b)\" title=\"标题\""));
    assert!(html.contains("<strong>中文</strong>"));
    assert!(!html.contains("[ref]:"));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn preview_menu_copy_uses_actual_rendered_selection() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("# 标题\n\n**正文**");
        s.view_mode = ViewMode::Live;
        s.writing_doc = None;
        tx.select_all_text("typora-markdown");
    });
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.has_copy_selection());
    rt.click("menu-item-1");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "复制");
    rt.frame(1.0 / 60.0);
    let copy = rt.take_copy_request().unwrap();
    assert!(copy.content().text().contains("正文"));
    assert!(!copy.content().text().contains("**"));
}

#[test]
fn preview_copy_markdown_does_not_copy_unselected_document() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new("# Unselected\n\n**选中**\n\n尾部");
        s.view_mode = ViewMode::Live;
        s.writing_doc = None;
        s.preview_selection = Some((s.doc().id, "选中".into()));
        assert_eq!(s.copy_source_text(), "**选中**");
        s.preview_selection = Some((s.doc().id, "尾".into()));
        assert_eq!(s.copy_source_text(), "尾");
    });
}

#[cfg(not(target_os = "macos"))]
#[test]
fn preview_markdown_menu_preserves_selected_block_and_not_neighbors() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new("# Unselected\n\n**选中**\n\n尾部");
        s.view_mode = ViewMode::Live;
        s.writing_doc = None;
    });
    rt.frame(1.0 / 60.0);
    let node = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("选中")).expect("rendered text");
    let path = node.key.unwrap_or(node.path);
    rt.update(|_, tx| { tx.select_text(path, 0.."选中".len()); });
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.has_copy_selection());
    rt.click("menu-item-1");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "复制为 Markdown");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.take_copy_request().unwrap().content().text(), "**选中**");
}

#[test]
fn image_discovery_uses_parser_not_string_matching() {
    let source = "![a](<a (1).png>)\n\n![b][ref]\n\n[ref]: b.png\n\n~~~\n![fake](no.png)\n~~~";
    assert_eq!(image_sources(source), vec!["a (1).png", "b.png"]);
}

#[test]
fn document_switch_reloads_same_relative_image_from_correct_folder() {
    let mut rt = desktop(1.0);
    let profile = Profile::new();
    let a = profile.0.join("a");
    let b = profile.0.join("b");
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&b).unwrap();
    std::fs::copy("fixtures/assets/river-at-dawn.png", a.join("same.png")).unwrap();
    std::fs::write(a.join("a.md"), "![a](same.png)").unwrap();
    std::fs::write(b.join("b.md"), "![b](same.png)").unwrap();
    rt.update(|s, tx| {
        s.open_folder(profile.0.clone(), tx);
        let a_index = s.docs.iter().position(|d| d.title.ends_with("a.md")).unwrap();
        let b_index = s.docs.iter().position(|d| d.title.ends_with("b.md")).unwrap();
        s.select_doc(a_index, tx);
        assert!(s.images.contains_key("same.png"));
        s.select_doc(b_index, tx);
        assert!(!s.images.contains_key("same.png"), "must not show image from a different folder");
        s.select_doc(a_index, tx);
        assert!(s.images.contains_key("same.png"));
    });
}

#[cfg(not(target_os = "macos"))]
#[test]
fn image_replace_menu_preserves_metadata_and_original_files() {
    let mut rt = desktop(1.0);
    let profile = Profile::new();
    let old = profile.0.join("old.png");
    let new = profile.0.join("新 图 (2).png");
    for path in [&old, &new] { std::fs::copy("fixtures/assets/river-at-dawn.png", path).unwrap(); }
    rt.update(|s, tx| {
        s.doc_mut().path = Some(profile.0.join("doc.md"));
        s.doc_mut().text = TextEdit::new("![替代文字](old.png \"标题\")");
        s.view_mode = ViewMode::Source;
        s.select(2, 2);
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-3");
    rt.frame(1.0 / 60.0);
    rt.click("submenu-image");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "替换图片…");
    rt.frame(1.0 / 60.0);
    rt.resolve_file_dialog(Some(new.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "![替代文字](<新 图 (2).png> \"标题\")");
    assert!(old.is_file() && new.is_file());
    rt.update(|s, tx| {
        assert!(s.convert_image_path(true, tx));
        let absolute = new.to_string_lossy().replace('\\', "/");
        assert_eq!(s.doc().text.text, format!("![替代文字](<{absolute}> \"标题\")"));
        assert!(s.convert_image_path(false, tx));
        assert_eq!(s.doc().text.text, "![替代文字](<新 图 (2).png> \"标题\")");
    });
}

#[test]
fn body_font_preference_updates_editor_and_export_and_persists() {
    use crate::theme::BodyFont;
    let profile = Profile::new();
    let mut rt = desktop(1.0);
    rt.update(|s, _| s.open_settings(SettingsTab::Editor));
    rt.frame(1.0 / 60.0);
    rt.click("settings-body-font-mono");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.body_font, BodyFont::Mono);
    assert_eq!(rt.state.palette().body_font.family(rt.state.current_theme()), rune::tok::Family::SystemMono);
    save_prefs_to(&profile.0, &rt.state).unwrap();
    let mut restored = restore_session(Some(&profile.0), None);
    assert_eq!(restored.body_font, BodyFont::Mono);
    assert!(restored.current_html_for_export().contains("html,body{font-family:monospace}"));
    restored.export_follow_theme = false;
    assert!(!restored.current_html_for_export().contains("html,body{font-family:monospace}"));
}

#[test]
fn editor_preferences_control_shared_settings_and_restore_from_disk() {
    let profile = Profile::new();
    let mut rt = desktop(1.0);
    rt.update(|s, _| s.open_settings(SettingsTab::Editor));
    rt.frame(1.0 / 60.0);
    for key in ["settings-smart-quotes", "settings-smart-dashes", "settings-spellcheck", "settings-wrap-code", "settings-hard-breaks"] {
        rt.click(key);
        rt.frame(1.0 / 60.0);
        let checked = rt.elements().into_iter().find(|e| e.key.as_deref() == Some(key)).unwrap();
        assert!(checked.label.unwrap().starts_with("已选择"), "{key}");
    }
    assert!(rt.state.smart_quotes && rt.state.smart_dashes && rt.state.spellcheck && rt.state.wrap_code && rt.state.hard_breaks);
    save_prefs_to(&profile.0, &rt.state).unwrap();
    let mut restored = restore_session(Some(&profile.0), None);
    assert!(restored.smart_quotes && restored.smart_dashes && restored.spellcheck && restored.wrap_code && restored.hard_breaks);
    restored.doc_mut().text = TextEdit::new("首行\n次行\n\n```text\nlong line\n```\n");
    assert!(restored.current_html_for_export().contains("首行<br>\n次行"));
    restored.hard_breaks = false;
    assert!(restored.current_html_for_export().contains("首行 次行"));
    assert!(restored.current_html_for_export().contains("pre{white-space:pre-wrap;overflow-wrap:anywhere}"));
    restored.wrap_code = false;
    assert!(!restored.current_html_for_export().contains("pre{white-space:pre-wrap;overflow-wrap:anywhere}"));
}

#[test]
fn clicking_rendered_paragraph_uses_real_block_and_caret_geometry() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new("# 标题\n\n```text\nlong code\nsecond line\nthird line\n```\n\nfirst paragraph\n\n**target phrase**");
        s.view_mode = ViewMode::Live;
        s.writing_doc = None;
    });
    rt.frame(1.0 / 60.0);
    let node = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("target phrase")).expect("target paragraph");
    let [x, y, _, h] = node.rect;
    rt.pointer_down(x + 2.0, y + h / 2.0);
    rt.pointer_up(x + 2.0, y + h / 2.0);
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.editing_block, Some(3));
    assert_eq!(rt.state.block_visual.text, "target phrase");
    assert!(rt.state.block_visual.focus <= 1);
}

#[test]
fn switching_live_blocks_does_not_discard_document_undo_history() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("first\n\nsecond");
        s.start_block(0, tx);
        s.block_visual.set_selection(0, 5);
        assert!(s.apply_format(FormatAction::Bold, tx));
        s.finish_block(tx);
        s.start_block(1, tx);
        s.block_visual.set_selection(0, 6);
        assert!(s.apply_format(FormatAction::Italic, tx));
        s.finish_block(tx);
        assert_eq!(s.doc().text.text, "**first**\n\n*second*");
        for _ in 0..5 {
            if !s.undo(tx) { break; }
        }
        s.commit_block();
        assert_eq!(s.doc().text.text, "first\n\nsecond");
    });
}

#[cfg(not(target_os = "macos"))]
#[test]
fn identical_preview_paragraphs_copy_the_selected_marks_only() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new("**same word**\n\n*same word*");
        s.view_mode = ViewMode::Live;
        s.writing_doc = None;
    });
    rt.frame(1.0 / 60.0);
    let nodes: Vec<_> = rt.elements().into_iter().filter(|e| e.text.as_deref() == Some("same word")).collect();
    assert_eq!(nodes.len(), 2);
    let path = nodes[1].path.clone();
    rt.update(|_, tx| { tx.select_text(path, 0..4); });
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
    assert!(rt.state.has_copy_selection());
    rt.click("menu-item-1");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "复制为 Markdown");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.take_copy_request().unwrap().content().text(), "*same*");
}

#[test]
fn empty_workspace_can_create_and_restore_a_blank_markdown_file() {
    let profile = Profile::new();
    let root = profile.0.join("empty");
    std::fs::create_dir(&root).unwrap();
    let mut rt = desktop(1.0);
    rt.update(|s, tx| { s.open_folder(root.clone(), tx); s.show_file_view(true); });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.workspace_dir.as_ref(), Some(&root.canonicalize().unwrap()));
    assert!(rt.state.doc().text.text.is_empty());
    assert!(rt.state.doc().path.is_none());
    assert!(rt.elements().iter().any(|e| e.key.as_deref() == Some("workspace-root")));
    rt.update(|s, tx| {
        s.open_context_menu(None, root.clone(), 100.0, 100.0);
        s.context_new_file(tx);
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.docs.len(), 1);
    let path = rt.state.doc().path.clone().unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "");
    rt.ime(rune::Ime::Commit("中文".into()));
    rt.frame(1.0 / 60.0);
    rt.update(|s, tx| s.save(tx));
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "中文");
    save_prefs_to(&profile.0, &rt.state).unwrap();
    let restored = restore_session(Some(&profile.0), None);
    assert_eq!(restored.doc().text.text, "中文");
}

#[test]
fn restoring_selected_document_resolves_its_images_not_first_documents_images() {
    let profile = Profile::new();
    let root = profile.0.join("work");
    std::fs::create_dir_all(root.join("a")).unwrap();
    std::fs::create_dir_all(root.join("b")).unwrap();
    std::fs::copy("fixtures/assets/river-at-dawn.png", root.join("a/same.png")).unwrap();
    std::fs::write(root.join("a/doc.md"), "![first](same.png)").unwrap();
    std::fs::write(root.join("b/doc.md"), "![second](same.png)").unwrap();
    std::fs::write(prefs_file(&profile.0), format!("workspace={}\nactive_title=b/doc.md\n", root.display())).unwrap();
    let state = restore_session(Some(&profile.0), None);
    assert_eq!(state.doc().title, "b/doc.md");
    assert!(!state.images.contains_key("same.png"));
}

#[test]
fn save_all_prompts_for_every_untitled_document_without_switching_or_discarding() {
    let mut rt = desktop(1.0);
    let profile = Profile::new();
    let named = profile.0.join("named.md");
    let first = profile.0.join("first.md");
    let second = profile.0.join("second.md");
    rt.update(|s, tx| {
        s.docs = vec![Doc::new(10, "named.md", Some(named.clone()), "named"), Doc::new(11, "first", None, "甲"), Doc::new(12, "second", None, "乙")];
        s.active = 0;
        for doc in &mut s.docs { doc.dirty = true; }
        s.save_all_open(tx);
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(std::fs::read_to_string(&named).unwrap(), "named");
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(Some(first.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(std::fs::read_to_string(&first).unwrap(), "甲");
    assert!(rt.file_dialog().is_some());
    rt.resolve_file_dialog(None).unwrap();
    rt.frame(1.0 / 60.0);
    assert!(rt.state.docs[2].dirty);
    assert!(rt.state.docs[2].path.is_none());
    rt.update(|s, tx| s.save_all_open(tx));
    rt.frame(1.0 / 60.0);
    rt.resolve_file_dialog(Some(second.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(std::fs::read_to_string(&second).unwrap(), "乙");
    assert!(rt.state.docs.iter().all(|doc| !doc.dirty));
    assert_eq!(rt.state.active, 0);
}

#[test]
fn new_window_starts_blank_and_preserves_view_preferences() {
    let profile = Profile::new();
    let folder = profile.0.join("workspace");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("old.md"), "previous").unwrap();
    let prefs = format!("workspace={}\nshow_toolbar=true\nfile_view_tree=true\nshow_status_bar=false\n", folder.display());
    std::fs::write(prefs_file(&profile.0), prefs).unwrap();
    let existing = restore_session(Some(&profile.0), None);
    assert_eq!(existing.doc().text.text, "previous");
    let fresh = restore_session_mode(Some(&profile.0), None, true);
    assert!(fresh.is_pristine_session());
    assert!(fresh.show_toolbar && fresh.file_view_tree && !fresh.show_status_bar);
}

#[test]
fn rich_link_dialog_edits_url_without_exposing_markdown_and_cancels_safely() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("前 [**链接**](https://example.org) 后");
        s.start_block(0, tx);
        assert!(s.active_block_is_rich());
        assert_eq!(s.block_visual.text, "前 链接 后");
        let at = "前 ".len();
        s.block_visual.set_selection(at, at);
        assert!(s.apply_format(FormatAction::Link, tx));
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("link-url").is_some());
    assert_eq!(rt.state.link_dialog.as_ref().unwrap().url.text, "https://example.org");
    rt.update(|s, _| s.link_dialog.as_mut().unwrap().url = TextEdit::new("javascript:alert(1)"));
    rt.click("link-confirm");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.link_dialog.as_ref().unwrap().error.is_some());
    rt.update(|s, _| s.link_dialog.as_mut().unwrap().url = TextEdit::new("https://example.net/new"));
    rt.click("link-confirm");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.link_dialog.is_none());
    assert!(rt.state.active_block_is_rich());
    assert_eq!(markdown_from_rich_edit(&rt.state.block_visual), "前 [**链接**](https://example.net/new) 后");
    rt.update(|s, tx| { assert!(s.apply_format(FormatAction::Link, tx)); });
    rt.frame(1.0 / 60.0);
    rt.click("link-cancel");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.link_dialog.is_none());
    assert_eq!(markdown_from_rich_edit(&rt.state.block_visual), "前 [**链接**](https://example.net/new) 后");
    rt.update(|s, tx| s.finish_block(tx));
    assert_eq!(rt.state.doc().text.text, "前 [**链接**](https://example.net/new) 后");
}

#[test]
fn rich_link_shortcut_creates_link_on_current_word_and_undoes() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("hello world");
        s.start_block(0, tx);
        s.block_visual.set_selection(2, 2);
    });
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent { key: rune::Key::Command('k'), mods: rune::Mods { ctrl: true, ..Default::default() } });
    rt.frame(1.0 / 60.0);
    assert!(rt.find("link-url").is_some());
    rt.update(|s, _| s.link_dialog.as_mut().unwrap().url = TextEdit::new("https://example.org"));
    rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.link_dialog.is_none());
    assert_eq!(markdown_from_rich_edit(&rt.state.block_visual), "[hello](https://example.org) world");
    rt.update(|s, tx| { assert!(s.undo(tx)); });
    assert_eq!(markdown_from_rich_edit(&rt.state.block_visual), "hello world");
}

#[test]
fn rich_link_accepts_balanced_parentheses_and_literal_brackets() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("see [draft] today");
        s.start_block(0, tx);
        s.block_visual.set_selection(4, 11);
        assert!(s.apply_format(FormatAction::Link, tx));
    });
    rt.frame(1.0 / 60.0);
    rt.update(|s, _| s.link_dialog.as_mut().unwrap().url = TextEdit::new("https://example.org/a_(b)"));
    rt.click("link-confirm");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.link_dialog.is_none());
    let expected = r"see [\[draft\]](https://example.org/a_(b)) today";
    assert_eq!(markdown_from_rich_edit(&rt.state.block_visual), expected);
    rt.update(|s, tx| { s.finish_block(tx); s.start_block(0, tx); });
    assert!(rt.state.active_block_is_rich());
    assert_eq!(rt.state.block_visual.text, "see [draft] today");
    assert_eq!(markdown_from_rich_edit(&rt.state.block_visual), expected);
}

#[test]
fn rich_paragraph_edit_keeps_theme_body_geometry_without_a_source_box() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| { s.doc_mut().text = TextEdit::new("plain paragraph\n\nsecond paragraph"); s.writing_doc = None; });
    rt.frame(1.0 / 60.0);
    let before = rt.elements().into_iter().find(|e| e.text.as_deref() == Some("plain paragraph")).unwrap();
    rt.update(|s, tx| s.start_block(0, tx));
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    let after = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("block-editor")).unwrap();
    assert!((after.rect[3] - before.rect[3]).abs() < 5.0, "before={:?}, after={:?}", before.rect, after.rect);
    assert_eq!(after.fill, rt.state.palette().editor_bg);
    assert!(after.border_color.is_none());
    rt.update(|s, _| s.block_visual.set_selection(0, 0));
    rt.ime(rune::Ime::Commit("新段落\n第二行\n".into()));
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    let grown = rt.elements().into_iter().find(|e| e.key.as_deref() == Some("block-editor")).unwrap();
    assert!(grown.rect[3] > after.rect[3] + 20.0, "{grown:?}");
}

#[test]
fn document_navigation_shortcuts_scroll_preview_without_losing_selection() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new((0..80).map(|i| format!("Paragraph {i}")).collect::<Vec<_>>().join("\n\n"));
        s.writing_doc = None;
    });
    rt.frame(1.0 / 60.0);
    let ctrl = rune::Mods { ctrl: true, ..Default::default() };
    rt.key(rune::KeyEvent { key: rune::Key::End, mods: ctrl });
    rt.frame(1.0 / 60.0); rt.settle_all(); rt.frame(1.0 / 60.0);
    assert!(rt.state.scroll_y > 100.0, "{}", rt.state.scroll_y);
    rt.key(rune::KeyEvent { key: rune::Key::Home, mods: ctrl });
    rt.frame(1.0 / 60.0); rt.settle_all(); rt.frame(1.0 / 60.0);
    assert!(rt.state.scroll_y <= 1.0, "{}", rt.state.scroll_y);
}

#[test]
fn escape_leaves_live_editor_without_discarding_typed_text() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("hello world");
        s.start_block(0, tx);
        s.block_visual.set_selection(11, 11);
    });
    rt.frame(1.0 / 60.0);
    rt.ime(rune::Ime::Commit(" changed".into()));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.block_visual.text, "hello world changed");
    rt.key(rune::KeyEvent { key: rune::Key::Escape, mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "hello world changed");
    assert!(rt.state.doc().dirty);
    assert!(rt.state.editing_block.is_none());
}

#[test]
fn first_document_enter_and_shift_enter_have_distinct_markdown_semantics() {
    let mut rt = desktop(1.0);
    rt.ime(rune::Ime::Commit("first".into()));
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "first\n\n");
    rt.ime(rune::Ime::Commit("second".into()));
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: rune::Mods { shift: true, ..Default::default() } });
    rt.frame(1.0 / 60.0);
    rt.ime(rune::Ime::Commit("line".into()));
    rt.frame(1.0 / 60.0);
    rt.update(|s, tx| s.finish_block(tx));
    assert_eq!(rt.state.doc().text.text, "first\n\nsecond  \nline");
}

#[test]
fn enter_splits_live_paragraph_and_preserves_marks_on_both_sides() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("**helloworld**\n\nTail");
        s.start_block(0, tx);
        s.block_visual.set_selection(5, 5);
    });
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent { key: rune::Key::Enter, mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "**hello**\n\n**world**\n\nTail");
    assert_eq!(rt.state.block_visual.text, "world");
    assert_eq!(rt.state.block_visual.focus, 0);
    rt.ime(rune::Ime::Commit("new ".into()));
    rt.frame(1.0 / 60.0);
    assert!(rt.state.block_visual.text.starts_with("new "));
}

#[test]
fn reopen_closed_file_shortcut_restores_named_file_without_discarding_other_edits() {
    let profile = Profile::new();
    let path = profile.0.join("closed.md");
    std::fs::write(&path, "saved file").unwrap();
    let canonical = path.canonicalize().unwrap();
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.open_path(path.clone(), tx);
        s.request_close_active(tx);
        assert!(s.doc().path.is_none());
        save_prefs_to(&profile.0, s).unwrap();
        assert_eq!(restore_session(Some(&profile.0), None).closed_files, vec![canonical.clone()]);
        s.doc_mut().text = TextEdit::new("unsaved neighbor");
        s.doc_mut().dirty = true;
    });
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent { key: rune::Key::Command('t'), mods: rune::Mods { ctrl: true, shift: true, ..Default::default() } });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().path.as_ref(), Some(&canonical));
    assert_eq!(rt.state.doc().text.text, "saved file");
    assert!(rt.state.docs.iter().any(|d| d.dirty && d.text.text == "unsaved neighbor"));
    assert!(rt.state.close_confirm.is_none());
}

#[test]
fn sentence_selection_and_deletion_keep_other_rich_text() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("First sentence. **第二句。** Third sentence!");
        s.start_block(0, tx);
        let at = s.block_visual.text.find("二").unwrap();
        s.block_visual.set_selection(at, at);
        assert!(s.select_line_or_sentence(tx));
        let (a,b) = s.block_visual.range();
        assert_eq!(&s.block_visual.text[a..b], "第二句。 ");
        assert!(s.delete_range("sentence", tx));
        assert_eq!(markdown_from_rich_edit(&s.block_visual), "First sentence. Third sentence!");
        assert!(s.undo(tx));
        assert_eq!(markdown_from_rich_edit(&s.block_visual), "First sentence. **第二句。** Third sentence!");
    });
}

#[test]
fn delete_range_styled_scope_and_paragraph_preserve_neighbors() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("first\n\nBefore **bold word** after\n\nlast");
        s.start_block(1, tx);
        let at = s.block_visual.text.find("word").unwrap();
        s.block_visual.set_selection(at, at);
        assert!(s.delete_range("styled", tx));
        assert_eq!(s.block_visual.text, "Before  after");
        assert!(s.undo(tx));
        assert_eq!(s.block_visual.text, "Before bold word after");
        assert!(s.delete_range("paragraph", tx));
        assert_eq!(s.doc().text.text, "first\n\nlast");
        assert!(s.undo(tx));
        assert_eq!(s.doc().text.text, "first\n\nBefore **bold word** after\n\nlast");
    });
    rt.update(|s, tx| {
        s.commit_block();
        s.doc_mut().text = TextEdit::new("- one\n  - child\n  - keep\n- last");
        let at = s.doc().text.text.find("child").unwrap();
        s.doc_mut().text.set_selection(at, at);
        assert!(s.delete_range("paragraph", tx));
        assert_eq!(s.doc().text.text, "- one\n  - keep\n- last");
    });
}

#[test]
fn table_selection_and_delete_shortcuts_use_parser_ranges() {
    let mut rt = desktop(1.0);
    let source = "| A | B |\n| --- | --- |\n| x\\|y | 中文 |\n\nTail";
    let at = source.find("中文").unwrap();
    rt.update(|s, tx| {
        s.view_mode = ViewMode::Source;
        s.doc_mut().text = TextEdit::new(source);
        s.doc_mut().text.set_selection(at, at);
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    let ctrl = rune::Mods { ctrl: true, ..Default::default() };
    rt.key(rune::KeyEvent { key: rune::Key::Command('e'), mods: ctrl });
    rt.frame(1.0 / 60.0);
    assert_eq!(&rt.state.doc().text.text[rt.state.selection_range()], "中文");
    rt.key(rune::KeyEvent { key: rune::Key::Command('l'), mods: ctrl });
    rt.frame(1.0 / 60.0);
    assert_eq!(&rt.state.doc().text.text[rt.state.selection_range()], "| x\\|y | 中文 |");
    rt.key(rune::KeyEvent { key: rune::Key::Backspace, mods: rune::Mods { shift: true, ..ctrl } });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "| A | B |\n| --- | --- |\n\nTail");
}

#[test]
fn official_edit_shortcuts_delete_word_and_indent_list() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.view_mode = ViewMode::Source;
        s.doc_mut().text = TextEdit::new("hello world");
        s.doc_mut().text.set_selection(2, 2);
        tx.focus_when_shown("source-editor", false);
    });
    rt.frame(1.0 / 60.0);
    let ctrl = rune::Mods { ctrl: true, ..Default::default() };
    rt.key(rune::KeyEvent { key: rune::Key::Command('d'), mods: rune::Mods { shift: true, ..ctrl } });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, " world");
    rt.update(|s, _| { s.doc_mut().text = TextEdit::new("- one\n- two"); s.doc_mut().text.set_selection(9, 9); });
    rt.frame(1.0 / 60.0);
    rt.key(rune::KeyEvent { key: rune::Key::Command('['), mods: ctrl });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "- one\n  - two");
    rt.key(rune::KeyEvent { key: rune::Key::Command(']'), mods: ctrl });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "- one\n- two");
}

#[test]
fn view_zoom_scales_headings_with_body_text() {
    let mut rt = desktop(1.0);
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new("# Heading\n\nBody text\n\n```text\ncode sample\n```");
        s.writing_doc = None;
    });
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    let height = |rt: &rune::Runtime<State>, label: &str| rt.elements().into_iter().find(|e| e.text.as_deref() == Some(label)).unwrap().rect[3];
    let h1 = height(&rt, "Heading");
    let body = height(&rt, "Body text");
    rt.update(|s, _| s.zoom_typography(8.0));
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!(height(&rt, "Heading") > h1 * 1.3);
    assert!(height(&rt, "Body text") > body * 1.3);
    rt.update(|s, _| s.reset_typography());
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    assert!((height(&rt, "Heading") - h1).abs() < 2.0);
}

#[test]
fn first_page_inline_shortcut_promotes_typing_to_rich_editor() {
    let mut rt = desktop(1.0);
    rt.ime(rune::Ime::Commit("hello world".into()));
    rt.frame(1.0 / 60.0);
    rt.update(|s, _| s.doc_mut().text.set_selection(2, 2));
    rt.key(rune::KeyEvent { key: rune::Key::Command('i'), mods: rune::Mods { ctrl: true, ..Default::default() } });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.active_block_is_rich());
    assert_eq!(rt.state.block_visual.text, "hello world");
    assert_eq!(markdown_from_rich_edit(&rt.state.block_visual), "*hello* world");
    assert_eq!(rt.state.doc().text.text, "hello world");
    rt.update(|s, tx| s.finish_block(tx));
    assert_eq!(rt.state.doc().text.text, "*hello* world");
}

#[test]
fn html_and_markdown_copy_keep_pending_live_edits_without_committing_or_leaving_editor() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("original\n\nneighbor");
        s.start_block(0, tx);
        s.block_visual.set_selection(0, "original".len());
        s.block_visual.insert("新内容");
        s.block_visual.set_selection(0, "新内容".len());
        s.block_visual.toggle_mark(rune::Mark::Bold);
        s.block_visual.set_selection(0, 0);
        assert!(s.edit_copy_as_html(tx));
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.take_copy_request().unwrap().content().text(), "<p><strong>新内容</strong></p>\n<p>neighbor</p>\n");
    assert_eq!(rt.state.editing_block, Some(0));
    assert_eq!(rt.state.doc().text.text, "original\n\nneighbor");
    rt.update(|s, tx| { assert!(s.edit_copy_as_markdown(tx)); });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.take_copy_request().unwrap().content().text(), "**新内容**\n\nneighbor");
    assert_eq!(rt.state.editing_block, Some(0));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn edit_menu_emoji_picker_searches_unicode_and_inserts_at_selection() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| { s.doc_mut().text = TextEdit::new("甲乙"); s.start_block(0, tx); s.block_visual.set_selection("甲".len(), "甲".len()); });
    rt.frame(1.0 / 60.0);
    rt.click("menu-item-1");
    rt.frame(1.0 / 60.0);
    rt.wheel(180.0, 680.0, -440.0);
    rt.frame(1.0 / 60.0);
    rt.settle_all();
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "表情与符号");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.emoji_open);
    rt.update(|s, _| s.emoji_query = TextEdit::new("red heart"));
    rt.frame(1.0 / 60.0);
    let found = rt.elements().into_iter().find(|e| e.label.as_deref() == Some("❤️ red heart")).unwrap();
    rt.click(&found.key.unwrap());
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.emoji_open);
    assert_eq!(rt.state.block_visual.text, "甲❤️乙");
    rt.update(|s, tx| { assert!(s.undo(tx)); });
    assert_eq!(rt.state.block_visual.text, "甲乙");
}

#[test]
fn auto_pair_preference_controls_typing_selection_and_undo() {
    let profile = Profile::new();
    let mut rt = desktop(1.0);
    rt.update(|s, _| s.open_settings(SettingsTab::Editor));
    rt.frame(1.0 / 60.0);
    rt.click("settings-auto-pair");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.auto_pair);
    save_prefs_to(&profile.0, &rt.state).unwrap();
    assert!(restore_session(Some(&profile.0), None).auto_pair);
    rt.update(|s, tx| { s.close_settings(); tx.focus_when_shown("writing-editor", false); });
    rt.frame(1.0 / 60.0);
    let key = |c: &str| rune::KeyEvent { key: rune::Key::Text(c.into()), mods: Default::default() };
    rt.key(key("("));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "()");
    assert_eq!(rt.state.doc().text.focus, 1);
    rt.key(rune::KeyEvent { key: rune::Key::Backspace, mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "");
    rt.key(key("["));
    rt.ime(rune::Ime::Commit("中文".into()));
    rt.key(key("]"));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "[中文]");
    assert_eq!(rt.state.doc().text.focus, "[中文]".len());
    rt.update(|s, _| s.doc_mut().text.set_selection("[中文".len(), 1));
    rt.key(key("{"));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "[{中文}]");
    assert_eq!(rt.state.doc().text.selected(), "中文");
    assert!(rt.state.doc().text.anchor > rt.state.doc().text.focus);
    rt.update(|s, tx| { assert!(s.undo(tx)); });
    assert_eq!(rt.state.doc().text.text, "[中文]");
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("**bold** plain");
        s.start_block(0, tx);
        s.block_visual.set_selection(0, 4);
    });
    rt.frame(1.0 / 60.0);
    rt.key(key("("));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.block_visual.text, "(bold) plain");
    assert_eq!(rt.state.block_visual.selected(), "bold");
    rt.update(|s, tx| s.finish_block(tx));
    let parsed = crate::markdown::blocks::markdown_to_rich_edit(&rt.state.doc().text.text);
    assert_eq!(parsed.text, "(bold) plain");
    assert!(parsed.marks().iter().any(|m| m.mark == rune::Mark::Bold && m.range().start <= 1 && m.range().end >= 5));
    rt.update(|s, tx| {
        s.auto_pair = false;
        s.doc_mut().text = TextEdit::new("");
        tx.focus_when_shown("writing-editor", false);
    });
    rt.frame(1.0 / 60.0);
    rt.key(key("("));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "(");
}

#[test]
fn find_regex_and_whole_word_match_visible_text_and_replace_captures_safely() {
    let mut rt = desktop(1.0);
    let original = "cat Cat scatter 中文猫\n\n**cat** [cat](https://example.org/cat)\n\nitem-12 item-345\n\npre**mid**post";
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new(original);
        s.open_find(tx, true);
        s.find_query = TextEdit::new("cat");
        s.find_query_changed();
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.find_matches().len(), 5);
    rt.click("find-whole-word");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.find_matches().len(), 4);
    rt.click("find-case");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.find_matches().len(), 3);
    rt.click("find-whole-word");
    rt.click("find-regex");
    rt.update(|s, _| {
        s.find_query = TextEdit::new(r"item-(\d+)");
        s.replace_query = TextEdit::new("$1号");
        s.find_query_changed();
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.find_matches().len(), 2);
    rt.update(|s, tx| { assert_eq!(s.replace_all(tx), 2); });
    assert!(rt.state.doc().text.text.contains("12号 345号"));
    assert!(rt.state.doc().text.text.contains("https://example.org/cat"));
    rt.update(|s, tx| { assert!(s.undo(tx)); });
    assert_eq!(rt.state.doc().text.text, original);
    rt.update(|s, tx| {
        s.find_query = TextEdit::new("[");
        s.find_query_changed();
        assert!(s.status.contains("无效正则表达式"));
        assert_eq!(s.replace_all(tx), 0);
        s.find_query = TextEdit::new("premid");
        s.find_query_changed();
        assert_eq!(s.find_matches().len(), 1);
        assert_eq!(s.replace_all(tx), 0);
        assert!(s.status.contains("不能安全替换"));
    });
    assert_eq!(rt.state.doc().text.text, original);
}

#[test]
fn workspace_search_applies_options_and_jumps_to_clicked_occurrence() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("cat\n\nscatter\n\nCat\n\ncat\n\nitem-12\n\nitem-345");
        s.open_workspace_search(tx, Some("cat"));
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.workspace_search_hits().len(), 4);
    rt.click("workspace-search-word");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.workspace_search_hits().len(), 3);
    rt.click("workspace-search-case");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.workspace_search_hits().len(), 2);
    rt.click("search-hit-1");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.find_whole_word && rt.state.find_case_sensitive);
    assert_eq!(rt.state.find_index, 1);
    assert!(rt.state.status.contains("第 7 行"));
    rt.update(|s, tx| s.open_workspace_search(tx, Some(r"item-\d+")));
    rt.frame(1.0 / 60.0);
    rt.click("workspace-search-regex");
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.workspace_search_hits().len(), 2);
    rt.click("search-hit-1");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.find_regex);
    assert_eq!(rt.state.find_index, 1);
    assert!(rt.state.status.contains("第 11 行"));
}

#[test]
fn markdown_preferences_persist_and_control_bare_links_and_new_code_fences() {
    let profile = Profile::new();
    let mut rt = desktop(1.0);
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new("https://example.org/bare [explicit](https://example.org/link) <https://example.org/angle>");
        s.open_settings(SettingsTab::General);
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.current_html_for_export().contains("href=\"https://example.org/bare\""));
    rt.click("settings-tab-markdown");
    rt.frame(1.0 / 60.0);
    rt.click("settings-auto-links");
    rt.click("settings-default-code-language");
    rt.ime(rune::Ime::Commit("rust".into()));
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.auto_links);
    assert_eq!(rt.state.default_code_language.text, "rust");
    let exported = rt.state.current_html_for_export();
    assert!(!exported.contains("href=\"https://example.org/bare\""));
    assert!(exported.contains("href=\"https://example.org/link\""));
    assert!(exported.contains("href=\"https://example.org/angle\""));
    save_prefs_to(&profile.0, &rt.state).unwrap();
    let mut restored = restore_session(Some(&profile.0), None);
    assert!(!restored.auto_links && restored.default_code_language.text == "rust");
    restored.doc_mut().text = TextEdit::new("中文");
    restored.doc_mut().text.set_selection(0, "中文".len());
    assert!(restored.insert_code_block());
    assert_eq!(restored.doc().text.text, "```rust\n中文\n```");
    assert_eq!(restored.doc().text.selected(), "中文");
    restored.default_code_language = TextEdit::new("rust\n```evil");
    restored.doc_mut().text = TextEdit::new("");
    assert!(restored.insert_code_block());
    assert_eq!(restored.doc().text.text, "```\n\n```");
}

#[test]
fn copy_default_preference_keeps_plain_and_html_payloads_distinct() {
    let profile = Profile::new();
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("**中文** then");
        s.start_block(0, tx);
        s.block_visual.set_selection(0, "中文".len());
    });
    rt.frame(1.0 / 60.0);
    let copy = rune::KeyEvent { key: rune::Key::Command('c'), mods: rune::Mods { ctrl: true, ..Default::default() } };
    rt.update(|s, _| s.block_visual.set_selection(0, "中文".len()));
    rt.key(copy.clone());
    rt.frame(1.0 / 60.0);
    let payload = rt.take_copy_request().unwrap();
    assert_eq!(payload.content().text(), "中文");
    assert!(payload.content().html().unwrap().contains("<strong>中文</strong>"));
    rt.update(|s, _| { s.open_settings(SettingsTab::Markdown); });
    rt.frame(1.0 / 60.0);
    rt.click("settings-copy-markdown-default");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.copy_markdown_by_default);
    save_prefs_to(&profile.0, &rt.state).unwrap();
    assert!(restore_session(Some(&profile.0), None).copy_markdown_by_default);
    rt.update(|s, tx| { s.close_settings(); tx.focus_when_shown("block-editor", false); s.block_visual.set_selection(0, "中文".len()); });
    rt.frame(1.0 / 60.0);
    rt.update(|s, _| s.block_visual.set_selection(0, "中文".len()));
    rt.key(copy);
    rt.frame(1.0 / 60.0);
    let payload = rt.take_copy_request().unwrap();
    assert_eq!(payload.content().text(), "**中文**");
    assert!(payload.content().html().unwrap().contains("<strong>中文</strong>"));
}

#[test]
fn markdown_symbol_pairing_preserves_bold_fences_and_rich_selection() {
    let profile = Profile::new();
    let mut rt = desktop(1.0);
    rt.update(|s, _| s.open_settings(SettingsTab::Markdown));
    rt.frame(1.0 / 60.0);
    rt.click("settings-auto-pair-markdown");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.auto_pair_markdown && !rt.state.auto_pair);
    save_prefs_to(&profile.0, &rt.state).unwrap();
    assert!(restore_session(Some(&profile.0), None).auto_pair_markdown);
    rt.update(|s, tx| { s.close_settings(); tx.focus_when_shown("writing-editor", false); });
    rt.frame(1.0 / 60.0);
    let key = |c: &str| rune::KeyEvent { key: rune::Key::Text(c.into()), mods: Default::default() };
    rt.key(key("*")); rt.key(key("*"));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "****");
    assert_eq!(rt.state.doc().text.focus, 2);
    rt.ime(rune::Ime::Commit("中文".into()));
    rt.key(key("*")); rt.key(key("*"));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "**中文**");
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("plain");
        s.start_block(0, tx);
    });
    rt.frame(1.0 / 60.0);
    rt.update(|s, _| s.block_visual.set_selection(0, 5));
    rt.key(key("_"));
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.block_visual.text, "plain");
    assert!(rt.state.block_visual.marks().iter().any(|m| m.mark == rune::Mark::Italic));
    rt.update(|s, tx| s.finish_block(tx));
    assert_eq!(rt.state.doc().text.text, "*plain*");
}

#[test]
fn markdown_highlight_preference_hides_delimiters_preserves_source_and_exports() {
    let profile = Profile::new();
    let mut rt = desktop(1.0);
    let raw = "==中文== and `==code==`";
    rt.update(|s, _| {
        s.doc_mut().text = TextEdit::new(raw);
        s.writing_doc = None;
        s.open_settings(SettingsTab::Markdown);
    });
    rt.frame(1.0 / 60.0);
    rt.click("settings-markdown-highlight");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.markdown_highlight);
    save_prefs_to(&profile.0, &rt.state).unwrap();
    assert!(restore_session(Some(&profile.0), None).markdown_highlight);
    rt.update(|s, tx| { s.close_settings(); s.open_find(tx, false); s.find_query = TextEdit::new("中文"); s.find_query_changed(); });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.find_matches(), vec![vec![2..8]]);
    rt.update(|s, _| s.close_find());
    rt.frame(1.0 / 60.0);
    assert!(rt.elements().iter().any(|e| e.role == "mark" && e.key.as_deref() == Some("syntax-highlight-2")));
    assert!(rt.elements().iter().any(|e| e.text.as_deref().is_some_and(|v| v.contains("中文") && !v.contains("==中文=="))));
    let html = rt.state.current_html_for_export();
    assert!(html.contains("<mark>中文</mark>"));
    assert!(html.contains("<code>==code==</code>"));
    assert_eq!(rt.state.doc().text.text, raw);
    rt.update(|s, tx| { s.start_block(0, tx); });
    assert!(!rt.state.active_block_is_rich());
    rt.update(|s, tx| s.finish_block(tx));
    assert_eq!(rt.state.doc().text.text, raw);
    rt.update(|s, _| { s.markdown_highlight = false; });
    rt.frame(1.0 / 60.0);
    assert!(!rt.elements().iter().any(|e| e.key.as_deref() == Some("syntax-highlight-2")));
    assert!(rt.state.current_html_for_export().contains("==中文=="));
}

#[test]
fn markdown_nested_highlight_renders_independent_of_bold_and_italic() {
    let mut rt = desktop(1.0);
    let raw = "==**bold** and *italic*==, **before ==inside== after**.";
    rt.update(|s, _| { s.doc_mut().text = TextEdit::new(raw); s.writing_doc = None; s.markdown_highlight = true; });
    rt.frame(1.0 / 60.0);
    let html = rt.state.current_html_for_export();
    assert!(html.contains("<mark><strong>bold</strong> and <em>italic</em></mark>"), "{html}");
    assert!(html.contains("<strong>before <mark>inside</mark> after</strong>"));
    assert!(rt.elements().iter().any(|e| e.role == "mark" && e.key.as_deref() == Some("syntax-highlight-2")));
    assert_eq!(rt.state.doc().text.text, raw);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn highlight_menu_toggles_selected_word_without_losing_existing_marks() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.doc_mut().text = TextEdit::new("**中文** and tail");
        s.markdown_highlight = true;
        s.start_block(0, tx);
    });
    rt.frame(1.0 / 60.0);
    rt.update(|s, _| s.block_visual.set_selection(0, "中文".len()));
    rt.click("menu-item-3");
    rt.frame(1.0 / 60.0);
    rt.click_by_role("menuitem", "高亮");
    rt.frame(1.0 / 60.0);
    assert!(rt.state.doc().text.text.contains("==中文=="));
    assert!(rt.state.current_html_for_export().contains("<strong><mark>中文</mark></strong>"));
    rt.update(|s, tx| { assert!(s.apply_format(FormatAction::Highlight, tx)); });
    assert_eq!(rt.state.doc().text.text, "**中文** and tail");
}

#[test]
fn save_as_dialog_is_bound_to_original_document_and_rejects_open_target() {
    let mut rt = desktop(1.0);
    let profile = Profile::new();
    let target = profile.0.join("saved.md");
    let other = profile.0.join("other.md");
    std::fs::write(&other, "old other").unwrap();
    rt.update(|s, tx| {
        s.docs = vec![Doc::new(10, "first", None, "甲"), Doc::new(11, "other.md", Some(other.clone()), "乙")];
        s.active = 0;
        for doc in &mut s.docs { doc.dirty = true; }
        s.save_as(tx);
    });
    rt.frame(1.0 / 60.0);
    rt.update(|s, tx| s.select_doc(1, tx));
    rt.resolve_file_dialog(Some(target.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "甲");
    assert_eq!(rt.state.docs[0].path.as_ref(), Some(&target));
    assert!(!rt.state.docs[0].dirty && rt.state.docs[1].dirty);
    assert_eq!(rt.state.doc().id, 11);
    rt.update(|s, tx| { s.select_doc(0, tx); s.save_as(tx); });
    rt.frame(1.0 / 60.0);
    rt.resolve_file_dialog(Some(other.clone())).unwrap();
    rt.frame(1.0 / 60.0);
    assert!(rt.state.status.contains("其他打开的文档"));
    assert_eq!(std::fs::read_to_string(other).unwrap(), "old other");
}

#[test]
fn document_links_resolve_unicode_headings_and_keep_existing_unsaved_tabs() {
    let mut rt = desktop(1.0);
    let profile = Profile::new();
    let first = profile.0.join("first.md");
    let linked = profile.0.join("中文 文件.md");
    std::fs::write(&linked, "# 标题\n\n## Second heading\n\n## Second heading").unwrap();
    rt.update(|s, tx| {
        s.docs = vec![Doc::new(10, "first.md", Some(first), "# Hello World\n\n## 中文标题")];
        s.active = 0; s.next_id = 11; s.doc_mut().dirty = true;
        s.follow_document_link("#%E4%B8%AD%E6%96%87%E6%A0%87%E9%A2%98", tx);
        assert_eq!(s.active_heading, Some(1));
        s.follow_document_link("%E4%B8%AD%E6%96%87%20%E6%96%87%E4%BB%B6.md#second-heading-1", tx);
        assert_eq!(s.doc().path.as_ref(), Some(&linked.canonicalize().unwrap()));
        assert_eq!(s.active_heading, Some(2));
        assert!(s.docs[0].dirty && s.close_confirm.is_none());
        let count = s.docs.len();
        s.follow_document_link("javascript:alert(1)", tx);
        assert_eq!(s.docs.len(), count);
        assert!(s.status.contains("不支持"));
    });
}

#[test]
fn export_heading_anchors_match_live_navigation_and_toc_without_collisions() {
    let raw = "[TOC]\n\n# 中文 标题\n\n[跳转](#中文-标题)\n\n## Duplicate\n\n## Duplicate\n\n## rune-toc-0\n\n[重复](#duplicate-1)";
    let html = crate::services::export::markdown_to_html(raw, None, false, None);
    assert!(html.contains("<h1 id=\"中文-标题\">中文 标题</h1>"));
    assert!(html.contains("href=\"#中文-标题\""));
    assert!(html.contains("<h2 id=\"duplicate-1\">Duplicate</h2>"));
    assert!(html.contains("<h2 id=\"heading-rune-toc-0\">rune-toc-0</h2>"));
    assert_eq!(html.matches("id=\"rune-toc-0\"").count(), 1);
    assert!(html.contains("href=\"#duplicate-1\""));
}

#[test]
fn markdown_highlight_autopair_wraps_selection_only_when_both_options_enabled() {
    let mut rt = desktop(1.0);
    rt.update(|s, tx| {
        s.auto_pair_markdown = true; s.markdown_highlight = true;
        s.doc_mut().text = TextEdit::new("中文"); s.start_block(0, tx);
    });
    rt.frame(1.0 / 60.0);
    rt.update(|s, _| s.block_visual.set_selection(0, "中文".len()));
    rt.key(rune::KeyEvent { key: rune::Key::Text("=".into()), mods: Default::default() });
    rt.frame(1.0 / 60.0);
    assert_eq!(rt.state.doc().text.text, "==中文==");
    rt.update(|s, _| s.select(s.doc().text.text.len(), s.doc().text.text.len()));
    let mut tx = Tx::default();
    let key = rune::KeyEvent { key: rune::Key::Text("=".into()), mods: Default::default() };
    assert!(!rt.state.auto_pair_key(&key, &mut tx));
}

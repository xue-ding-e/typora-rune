//! The file location control belongs at the bottom of the sidebar, outside
//! its scroller. The label and the vertical dots share one menu trigger.
use super::*;

pub(super) fn sidebar_footer(s: &State, t: &Theme, height: f32) -> El {
    let label = if s.workspace_dir.is_some() {
        s.workspace_name.as_str()
    } else {
        "打开文件夹…"
    };
    let mut dots = col().w(20.0).h_full().center().gap(1.6);
    for _ in 0..3 {
        dots = dots.child(el().size(3.2, 3.2).radius(1.6).fill(t.footer_text));
    }
    row()
        .key("sidebar-footer")
        .absolute(0.0, (height - FOOTER_H).max(0.0))
        .w_full()
        .h(FOOTER_H)
        .paint_order(30)
        .fill(t.sidebar_bg)
        .border_sides(
            [1.0, 0.0, 0.0, 0.0],
            if t.dark {
                Color::srgb(0x555555)
            } else {
                t.overlay_border
            },
        )
        .child(
            row()
                .key("sidebar-location")
                .role("button")
                .label(label.to_owned())
                .w_full()
                .h_full()
                .items_center()
                .cursor(Cursor::Pointer)
                .preserve_focus_on_press(true)
                .child(
                    row()
                        .grow(1.0)
                        .min_w(0.0)
                        .justify_center()
                        .items_center()
                        .child(
                            text(label.to_owned())
                                .font(FONT_STATUS)
                                .color(t.footer_text)
                                .truncate(),
                        ),
                )
                .child(dots)
                .on_press(|s: &mut State, tx: &mut Tx| {
                    s.sidebar_menu_open = true;
                    tx.focus_when_shown("sidebar-open-folder", false);
                }),
        )
}

fn dismiss(s: &mut State, tx: &mut Tx) {
    s.sidebar_menu_open = false;
    s.focus_empty_page(tx);
    tx.instant();
}

fn action(t: &Theme, key: &str, label: &str, f: impl Fn(&mut State, &mut Tx) + 'static) -> El {
    row()
        .key(key)
        .role("menuitem")
        .focusable(true)
        .label(label.to_owned())
        .w_full()
        .h(28.0)
        .px(14.0)
        .items_center()
        .cursor(Cursor::Pointer)
        .hover_fill(t.overlay_hover)
        .child(
            text(label.to_owned())
                .font(FONT_OVERLAY)
                .color(t.overlay_text)
                .truncate(),
        )
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.sidebar_menu_open = false;
            f(s, tx);
        })
}

pub(crate) fn sidebar_menu(s: &State, t: &Theme, height: f32) -> El {
    let mut items = Vec::new();
    let header = |title: &'static str| {
        row()
            .h(28.0)
            .w_full()
            .px(14.0)
            .items_center()
            .child(text(title).font(FONT_SMALL).color(t.footer_text))
    };
    if s.workspace_dir.is_some() {
        items.push(action(t, "sidebar-new", "新建文件", State::new_doc));
        items.push(action(t, "sidebar-search", "搜索", |s, tx| {
            s.open_workspace_search(tx, None)
        }));
        items.push(action(
            t,
            "sidebar-switch-view",
            if s.file_view_tree {
                "文档列表"
            } else {
                "文档树"
            },
            |s, _| {
                s.file_view_tree = !s.file_view_tree;
                s.root_collapsed = false;
            },
        ));
        items.push(action(
            t,
            "sidebar-close-folder",
            "关闭文件夹工作区",
            State::close_folder_workspace,
        ));
    }
    let mut recent = s
        .recent_dirs
        .iter()
        .filter(|path| s.workspace_dir.as_ref() != Some(path))
        .take(5)
        .peekable();
    if recent.peek().is_some() {
        items.push(header("最近位置"));
        for (idx, path) in recent.enumerate() {
            let path = path.clone();
            let name = path
                .file_name()
                .unwrap_or(path.as_os_str())
                .to_string_lossy()
                .into_owned();
            items.push(action(
                t,
                &format!("sidebar-recent-{idx}"),
                &name,
                move |s, tx| {
                    s.open_folder(path.clone(), tx);
                },
            ));
        }
    }
    items.push(header("目录"));
    items.push(action(
        t,
        "sidebar-open-folder",
        "打开文件夹…",
        State::open_folder_dialog,
    ));
    let menu_height = items.len() as f32 * 28.0 + 10.0;
    let mut menu = col()
        .key("sidebar-location-menu")
        .role("menu")
        .label("文件夹位置")
        .modal_tx(true, dismiss)
        .modal_secondary_repost(false)
        .transition(rune::Transition::none())
        .absolute(4.0, (height - menu_height - 2.0).max(0.0))
        .w(s.sidebar_width - 8.0)
        .h(menu_height)
        .py(4.0)
        .paint_order(90)
        .hit()
        .fill(t.editor_bg)
        .border(1.0, t.overlay_border)
        .radius(4.0);
    for item in items {
        menu = menu.child(item);
    }
    menu
}

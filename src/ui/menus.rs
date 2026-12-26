use super::*;
use rune_kit::{Menu, MenuCheckPlacement, MenuEntry, MenuItem, Menubar, MenubarMenu, PopupRowMetrics};

#[cfg(not(target_os = "macos"))]
const MENU_WIDTHS: [f32; 7] = [241.0, 231.0, 264.0, 193.0, 246.0, 128.0, 242.0];
#[cfg(not(target_os = "macos"))]
const MENU_KEYS: [&str; 7] = ["file", "edit", "paragraph", "format", "view", "themes", "help"];

/// Desktop menus use Rune's tested menubar, including native-style hover
/// switching, mnemonic access, arrow navigation, submenu aim and dismissal.
#[cfg(not(target_os = "macos"))]
pub(crate) fn menu_bar(s: &State, t: &Theme, layer: &mut Vec<El>) -> El {
    let mut kit = Kit::neutral(t.dark);
    kit.radius.md = 12.0;
    kit.radius.sm = 3.0;
    kit.ty.ui_compact = FONT_MENU;
    kit.ty.small_medium = FONT_MENU;
    kit.c.layer_01 = t.menu_panel;
    kit.c.text_base = t.menu_text;
    kit.c.text_faint = t.menu_text;
    kit.c.text_weak = t.menu_disabled;
    kit.c.icon_base = t.menu_disabled;
    kit.c.hover = t.menu_hover;
    kit.c.border_base = t.menu_separator;
    kit.c.border_muted = t.menu_separator;
    kit.metrics.popup_row = Some(PopupRowMetrics { height: 28.0, radius: 3.0, selected_fill: None });
    let mut bar = Menubar::new("desktop-menubar")
        .label("应用菜单")
        .gap(0.0)
        .open(s.menu.and_then(|idx| MENU_KEYS.get(idx).copied()))
        .on_open_change_tx(|s: &mut State, key, tx| {
            s.dismiss_transient_menus();
            s.menu = key.and_then(|key| MENU_KEYS.iter().position(|item| *item == key));
            // When opening a menu, the runtime drops its selectable-text
            // selection; retain it long enough for the command to consume.
            if s.menu.is_none() && tx.text_selection().is_none() {
                s.clear_preview_selection();
            }
            s.about_open = false;
            tx.instant();
        });
    // Keep the editing selection available to commands and return keyboard
    // focus to the same editor when a menu is dismissed.
    let focus_return = if s.view_mode == ViewMode::Source {
        Some("source-editor")
    } else if s.editing_block.is_some() {
        Some("block-editor")
    } else if s.writing_doc.is_some() {
        Some("writing-editor")
    } else {
        None
    };
    if let Some(key) = focus_return { bar = bar.focus_return(key); }
    for (idx, label) in MENU_LABELS.iter().enumerate() {
        let open = s.menu == Some(idx);
        let trigger = row().key(format!("menu-item-{idx}"))
            .h(MENU_H).px(6.0).items_center()
            .fill(if open { t.menu_hover } else { t.menu_bg })
            .radius(3.0).hover_fill(t.menu_hover)
            .child(text(*label).font(FONT_MENU).color(t.menu_text));
        let mut menu = Menu::new(MENU_KEYS[idx])
            .label(*label).gutter(0.0)
            .min_width(MENU_WIDTHS[idx]).max_width(MENU_WIDTHS[idx] + 48.0)
            .padding(if idx == 5 { 8.0 } else { 6.0 })
            .separator_spacing(8.0, 8.0)
            .inner_border(0.0).surface_fill(t.menu_panel)
            .check_placement(MenuCheckPlacement::Leading)
            .check_color(t.menu_disabled);
        for entry in menu_entries(s, t, idx) {
            menu = match entry {
                MenuEntry::Item(item) => menu.item(*item),
                MenuEntry::Separator => menu.separator(),
                MenuEntry::Label(label) => menu.group_label(label),
                MenuEntry::Custom(el) => menu.custom(el),
            };
        }
        bar = bar.menu(MenubarMenu::new(*label, menu)
            .access_key(['F', 'E', 'P', 'O', 'V', 'T', 'H'][idx])
            .a11y_label(format!("菜单 {label}"))
            .trigger(trigger));
    }
    row().key("menubar").w_full().h(MENU_H).fill(t.menu_bg)
        .items_center().child(bar.build(&kit, layer))
}

#[cfg(not(target_os = "macos"))]
fn dropdown_item<F>(t: &Theme, label: &str, accel: &str, action: F) -> MenuEntry
where F: Fn(&mut State, &mut Tx) + 'static {
    menu_row(t, label, accel, true, action)
}

#[cfg(not(target_os = "macos"))]
fn menu_row<F>(_t: &Theme, label: &str, accel: &str, enabled: bool, action: F) -> MenuEntry
where F: Fn(&mut State, &mut Tx) + 'static {
    let mut item = MenuItem::new(label).disabled(!enabled);
    if accel == "✓" {
        item = item.checked(true);
    } else if !accel.is_empty() {
        item = item.shortcut(accel);
    }
    MenuEntry::item(item.on_select_tx(move |s: &mut State, tx| {
        s.dismiss_transient_menus();
        s.about_open = false;
        action(s, tx);
    }))
}

#[cfg(not(target_os = "macos"))]
fn theme_choice(_t: &Theme, name: theme::ThemeName, checked: bool) -> MenuEntry {
    MenuEntry::item(MenuItem::new(name.label())
        .key(format!("theme-choice-{}", name.id()))
        .checked(checked)
        .on_select(move |s: &mut State| {
            s.dismiss_transient_menus();
            s.set_theme(name);
        }))
}

#[cfg(not(target_os = "macos"))]
fn submenu_row(s: &State, t: &Theme, label: &str, id: &'static str, enabled: bool) -> MenuEntry {
    MenuEntry::item(MenuItem::new(label).key(format!("submenu-{id}"))
        .disabled(!enabled)
        .submenu(submenu_entries(s, t, id), enabled && s.menu_submenu == Some(id))
        .submenu_min_width(220.0)
        .on_submenu(move |s: &mut State, open| {
            if open { s.menu_submenu = Some(id); }
            else if s.menu_submenu == Some(id) { s.menu_submenu = None; }
        }))
}

#[cfg(not(target_os = "macos"))]
fn menu_separator(_t: &Theme) -> MenuEntry { MenuEntry::Separator }

pub(crate) fn context_item<F>(t: &Theme, key: &str, label: &str, action: F) -> El
where
    F: Fn(&mut State, &mut Tx) + 'static,
{
    row()
        .key(key)
        .h(28.0)
        .w_full()
        .px(14.0)
        .items_center()
        .role("button")
        .label(label.to_string())
        .cursor(Cursor::Pointer)
        .hover_fill(t.overlay_hover)
        .child(
            text(label.to_string())
                .font(FONT_OVERLAY)
                .color(t.overlay_text),
        )
        .on_press(move |s: &mut State, tx: &mut Tx| {
            s.menu = None;
            s.about_open = false;
            action(s, tx);
        })
}

pub(crate) fn dd_separator(t: &Theme) -> El {
    row()
        .w_full()
        .py(4.0)
        .px(8.0)
        .child(el().w_full().h(1.0).fill(t.overlay_border))
}

/// Transparent click-catcher behind top-level menus and context menus. A primary
/// or secondary click anywhere outside the menu panel dismisses it.
pub(crate) fn menu_backdrop(window_height: f32) -> El {
    el().key("menu-backdrop")
        .absolute(0.0, MENU_H)
        .w_full()
        .h((window_height - MENU_H).max(0.0))
        .hit()
        .fill(Color::TRANSPARENT)
        .paint_order(60)
        .on_press(|s: &mut State| {
            s.dismiss_transient_menus();
        })
        .on_secondary_press(|s: &mut State, _press: PointerPress, _tx: &mut Tx| {
            s.dismiss_transient_menus();
        })
}

pub(crate) fn context_choice_item<F>(
    t: &Theme,
    key: &str,
    label: &str,
    checked: bool,
    action: F,
) -> El
where
    F: Fn(&mut State, &mut Tx) + 'static,
{
    row()
        .key(key)
        .h(28.0)
        .w_full()
        .px(10.0)
        .gap(6.0)
        .items_center()
        .role("button")
        .label(if checked {
            format!("已选择 {label}")
        } else {
            label.to_string()
        })
        .cursor(Cursor::Pointer)
        .hover_fill(t.overlay_hover)
        .child(
            text(if checked { "✓" } else { " " })
                .font(FONT_OVERLAY)
                .color(t.file_active_border)
                .w(14.0),
        )
        .child(
            text(label.to_string())
                .font(FONT_OVERLAY)
                .color(t.overlay_text),
        )
        .on_press(action)
}

pub(crate) fn context_menu_overlay(s: &State, t: &Theme, width: f32, height: f32) -> El {
    let Some(menu) = s.context_menu.as_ref() else {
        return col();
    };
    let doc_id = menu.doc_id;
    let is_file = doc_id.is_some();
    let mut items: Vec<El> = Vec::new();
    if is_file {
        items.push(context_item(t, "ctx-open", "打开", move |s, tx| {
            if let Some(id) = doc_id {
                if let Some(idx) = s.docs.iter().position(|d| d.id == id) {
                    s.context_menu = None;
                    s.select_doc(idx, tx);
                }
            }
        }));
        items.push(context_item(
            t,
            "ctx-new-window",
            "在新窗口中打开",
            |s, _| {
                s.context_open_in_new_window();
                s.context_menu = None;
            },
        ));
        items.push(dd_separator(t));
    }
    items.push(context_item(t, "ctx-new-file", "新建文件", |s, tx| {
        s.context_new_file(tx)
    }));
    items.push(context_item(
        t,
        "ctx-new-folder",
        "新建文件夹",
        |s, tx| s.context_new_folder(tx),
    ));
    items.push(context_item(t, "ctx-search", "搜索", |s, tx| {
        s.context_menu = None;
        s.open_workspace_search(tx, None);
    }));
    items.push(dd_separator(t));
    items.push(context_choice_item(
        t,
        "ctx-list",
        "文档列表",
        !s.file_view_tree,
        |s, _| {
            s.file_view_tree = false;
            s.save_prefs();
            s.context_menu = None;
            s.status = "文件树视图：文档列表".into();
        },
    ));
    items.push(context_choice_item(
        t,
        "ctx-tree",
        "文档树",
        s.file_view_tree,
        |s, _| {
            s.file_view_tree = true;
            s.save_prefs();
            s.context_menu = None;
            s.status = "文件树视图：文档树".into();
        },
    ));
    if is_file {
        items.push(dd_separator(t));
        items.push(context_item(t, "ctx-rename", "重命名", |s, tx| {
            s.begin_rename(tx)
        }));
        items.push(context_item(t, "ctx-duplicate", "创建副本", |s, tx| {
            s.context_duplicate(tx)
        }));
        items.push(context_item(t, "ctx-delete", "删除", |s, _| {
            s.begin_delete()
        }));
        items.push(dd_separator(t));
        items.push(context_item(t, "ctx-properties", "属性", |s, _| {
            s.open_properties()
        }));
        items.push(context_item(
            t,
            "ctx-copy-path",
            "复制文件路径",
            |s, tx| {
                s.context_copy_path(tx);
                s.context_menu = None;
            },
        ));
        items.push(context_item(
            t,
            "ctx-open-location",
            "打开文件位置",
            |s, tx| {
                s.context_open_location(tx);
                s.context_menu = None;
            },
        ));
    }
    let estimated_height = items.len() as f32 * 30.0 + 16.0;
    let left = menu.x.min((width - 250.0).max(8.0)).max(8.0);
    let top = menu
        .y
        .min((height - estimated_height - 8.0).max(8.0))
        .max(8.0);
    let mut panel = col()
        .key("context-menu")
        .role("menu")
        .label("文件上下文菜单")
        .absolute(left, top)
        .w(242.0)
        .py(5.0)
        .fill(t.overlay_bg)
        .border(1.0, t.overlay_border)
        .radius(4.0)
        .paint_order(90);
    for item in items {
        panel = panel.child(item);
    }
    panel
}

#[cfg(not(target_os = "macos"))]
fn menu_entries(s: &State, t: &Theme, idx: usize) -> Vec<MenuEntry> {
    let mut items = Vec::new();
    match idx {
        0 => {
            let saved = s.doc().path.is_some();
            items.push(dropdown_item(t, "新建", "Ctrl+N", State::new_doc));
            items.push(dropdown_item(t, "新建窗口", "Ctrl+Shift+N", |s, _| s.open_new_window()));
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "打开…", "Ctrl+O", State::open_dialog));
            items.push(dropdown_item(t, "打开文件夹…", "Ctrl+Shift+O", State::open_folder_dialog));
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "快速打开…", "Ctrl+P", State::open_quick));
            items.push(submenu_row(s, t, "打开最近文件", "recent", !s.recent_files.is_empty() || !s.recent_dirs.is_empty()));
            items.push(menu_row(t, "重新打开关闭的文件", "Ctrl+Shift+T", s.can_reopen_closed_file(), State::reopen_closed_file));
            items.push(menu_row(t, "从磁盘重新加载", "", saved, State::reload_active));
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "保存", "Ctrl+S", State::save));
            items.push(dropdown_item(t, "另存为…", "Ctrl+Shift+S", State::save_as));
            items.push(menu_row(t, "移动到…", "", saved, State::move_active_dialog));
            items.push(dropdown_item(t, "保存全部打开的文件…", "", State::save_all_open));
            items.push(menu_separator(t));
            items.push(menu_row(t, "属性…", "", saved, |s, _| s.active_properties()));
            items.push(menu_row(t, "打开文件位置…", "", saved, State::active_open_location));
            items.push(menu_row(t, "在侧边栏中显示", "", saved, |s, _| { let tree = s.file_view_tree; s.show_file_view(tree); }));
            items.push(menu_row(t, "删除…", "", saved, |s, _| s.active_delete()));
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "导入…", "", State::import_markdown_dialog));
            items.push(submenu_row(s, t, "导出", "export", true));
            items.push(dropdown_item(t, "打印…", "Alt+Shift+P", State::print_preview));
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "偏好设置…", "Ctrl+,", |s, _| s.open_settings(crate::app::SettingsTab::General)));
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "关闭", "Ctrl+W", State::request_close_active));
        }
        1 => {
            items.push(menu_row(t, "撤销", "Ctrl+Z", !s.read_only && !s.undo_stack.is_empty(), |s, tx| {
                if !s.undo(tx) {
                    s.status = "没有可撤销的操作".into();
                }
            }));
            items.push(menu_row(t, "重做", "Ctrl+Y", !s.read_only && !s.redo_stack.is_empty(), |s, tx| {
                if !s.redo(tx) {
                    s.status = "没有可重做的操作".into();
                }
            }));
            items.push(menu_separator(t));
            items.push(menu_row(t, "剪切", "Ctrl+X", !s.read_only && s.has_active_selection(), |s, tx| {
                s.edit_cut(tx);
            }));
            items.push(menu_row(t, "复制", "Ctrl+C", s.has_copy_selection(), |s, tx| {
                s.edit_copy(tx);
            }));
            items.push(menu_row(t, "拷贝图片", "", s.can_copy_image(), |s, tx| s.copy_image_at_caret(tx)));
            items.push(menu_row(t, "粘贴", "Ctrl+V", !s.read_only, |s, tx| {
                s.status = "粘贴：正在读取系统剪贴板…".into();
                tx.request_paste();
            }));
            items.push(menu_separator(t));
            items.push(menu_row(t, "复制为纯文本", "", s.has_document_content(), |s, tx| { s.edit_copy_as_plain_text(tx); }));
            items.push(menu_row(t, "复制为 Markdown", "Ctrl+Shift+C", s.has_document_content(), |s, tx| { s.edit_copy_as_markdown(tx); }));
            items.push(menu_row(t, "复制为 HTML 代码", "", s.has_document_content(), |s, tx| { s.edit_copy_as_html(tx); }));
            items.push(menu_row(t, "复制内容并简化格式", "", s.has_document_content(), |s, tx| { s.edit_copy_simplified(tx); }));
            items.push(menu_separator(t));
            items.push(menu_row(t, "粘贴为纯文本", "Ctrl+Shift+V", !s.read_only, State::paste_as_plain_text));
            items.push(menu_separator(t));
            items.push(submenu_row(s, t, "选择", "select", true));
            items.push(menu_row(t, "上移该行", "Alt+↑", !s.read_only && s.has_document_content(), |s, tx| { s.move_selected_lines(false, tx); }));
            items.push(menu_row(t, "下移该行", "Alt+↓", !s.read_only && s.has_document_content(), |s, tx| { s.move_selected_lines(true, tx); }));
            items.push(menu_separator(t));
            items.push(menu_row(t, "删除", "", !s.read_only && s.has_document_content(), |s, tx| { s.delete_at_caret(tx); }));
            items.push(submenu_row(s, t, "删除范围", "delete-range", !s.read_only && s.has_document_content()));
            items.push(menu_separator(t));
            items.push(submenu_row(s, t, "数学工具", "math-tools", s.can_math_tool(crate::app::MathTool::CopyLatex)));
            items.push(menu_separator(t));
            items.push(submenu_row(s, t, "智能标点", "smart-punctuation", true));
            items.push(submenu_row(s, t, "换行符", "line-endings", !s.read_only));
            items.push(submenu_row(s, t, "空格与换行", "whitespace", !s.read_only));
            items.push(MenuEntry::item(MenuItem::new("拼写检查").checked(s.spellcheck)
                .on_select(|s: &mut State| { s.dismiss_transient_menus(); s.spellcheck = !s.spellcheck; s.save_prefs(); })));
            items.push(menu_separator(t));
            items.push(menu_row(t, "跳转到顶部", "Ctrl+Home", s.view_mode == ViewMode::Live, |s, tx| { s.jump_document_edge(false, tx); }));
            items.push(menu_row(t, "跳转到选区", "Ctrl+J", s.view_mode == ViewMode::Live, |s, tx| { s.jump_to_document_selection(tx); }));
            items.push(menu_row(t, "跳转到底部", "Ctrl+End", s.view_mode == ViewMode::Live, |s, tx| { s.jump_document_edge(true, tx); }));
            items.push(menu_separator(t));
            items.push(submenu_row(s, t, "查找和替换", "find", true));
            items.push(menu_separator(t));
            items.push(menu_row(t, "表情与符号", "", !s.read_only, State::open_emoji_picker));
        }
        2 => {
            items.push(MenuEntry::item(MenuItem::new("一级标题").shortcut("Ctrl+1").checked(s.heading_at_caret() == Some(1)).disabled(s.read_only)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.apply_format(FormatAction::Heading(1), tx); })));
            items.push(MenuEntry::item(MenuItem::new("二级标题").shortcut("Ctrl+2").checked(s.heading_at_caret() == Some(2)).disabled(s.read_only)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.apply_format(FormatAction::Heading(2), tx); })));
            items.push(MenuEntry::item(MenuItem::new("三级标题").shortcut("Ctrl+3").checked(s.heading_at_caret() == Some(3)).disabled(s.read_only)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.apply_format(FormatAction::Heading(3), tx); })));
            items.push(MenuEntry::item(MenuItem::new("四级标题").shortcut("Ctrl+4").checked(s.heading_at_caret() == Some(4)).disabled(s.read_only)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.apply_format(FormatAction::Heading(4), tx); })));
            items.push(MenuEntry::item(MenuItem::new("五级标题").shortcut("Ctrl+5").checked(s.heading_at_caret() == Some(5)).disabled(s.read_only)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.apply_format(FormatAction::Heading(5), tx); })));
            items.push(MenuEntry::item(MenuItem::new("六级标题").shortcut("Ctrl+6").checked(s.heading_at_caret() == Some(6)).disabled(s.read_only)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.apply_format(FormatAction::Heading(6), tx); })));
            items.push(menu_separator(t));
            items.push(MenuEntry::item(MenuItem::new("段落").shortcut("Ctrl+0").checked(s.heading_at_caret() == Some(0)).disabled(s.read_only)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.apply_format(FormatAction::Paragraph, tx); })));
            items.push(menu_separator(t));
            items.push(menu_row(t, "提升标题级别", "Ctrl+=", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::IncreaseHeading, tx);
            }));
            items.push(menu_row(t, "降低标题级别", "Ctrl+-", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::DecreaseHeading, tx);
            }));
            items.push(menu_separator(t));
            items.push(submenu_row(s, t, "表格", "table", !s.read_only));
            items.push(menu_row(t, "公式块", "Ctrl+Shift+M", !s.read_only, |s, tx| { s.apply_format(FormatAction::MathBlock, tx); }));
            items.push(menu_row(t, "代码块", "Ctrl+Shift+K", !s.read_only, |s, tx| { s.apply_format(FormatAction::CodeBlock, tx); }));
            items.push(submenu_row(s, t, "代码工具", "code-tools", s.has_code_at_caret()));
            items.push(submenu_row(s, t, "警告框", "alerts", !s.read_only));
            items.push(menu_separator(t));
            items.push(menu_row(t, "引用", "Ctrl+Shift+Q", !s.read_only, |s, tx| { s.apply_format(FormatAction::Quote, tx); }));
            items.push(menu_separator(t));
            items.push(menu_row(t, "有序列表", "Ctrl+Shift+[", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::NumberedList, tx);
            }));
            items.push(menu_row(t, "无序列表", "Ctrl+Shift+]", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::BulletList, tx);
            }));
            items.push(menu_row(t, "任务列表", "Ctrl+Shift+X", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::TaskList, tx);
            }));
            items.push(submenu_row(s, t, "任务状态", "task", s.task_at_caret()));
            items.push(submenu_row(s, t, "列表缩进", "list-indent", s.can_indent_list(true) || s.can_indent_list(false)));
            items.push(menu_separator(t));
            items.push(menu_row(t, "在上方插入段落", "", !s.read_only, |s, tx| { s.insert_adjacent_paragraph(false, tx); }));
            items.push(menu_row(t, "在下方插入段落", "", !s.read_only, |s, tx| { s.insert_adjacent_paragraph(true, tx); }));
            items.push(menu_separator(t));
            items.push(menu_row(t, "链接引用", "", !s.read_only && s.has_inline_object(false), |s, tx| { s.convert_link_to_reference(tx); }));
            items.push(menu_row(t, "脚注", "", !s.read_only, |s, tx| { s.insert_footnote(tx); }));
            items.push(menu_separator(t));
            items.push(menu_row(t, "水平分割线", "", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::HorizontalRule, tx);
            }));
            items.push(menu_row(t, "内容目录", "", !s.read_only, |s, tx| { s.insert_toc(tx); }));
            items.push(menu_row(t, "YAML Front Matter", "", !s.read_only, |s, tx| { s.insert_front_matter(tx); }));
        }
        3 => {
            items.push(menu_row(t, "加粗", "Ctrl+B", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::Bold, tx);
            }));
            items.push(menu_row(t, "斜体", "Ctrl+I", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::Italic, tx);
            }));
            items.push(menu_row(t, "下划线", "Ctrl+U", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::Underline, tx);
            }));
            items.push(menu_row(t, "代码", "Ctrl+Shift+`", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::InlineCode, tx);
            }));
            items.push(menu_separator(t));
            items.push(menu_row(t, "删除线", "Alt+Shift+5", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::Strikethrough, tx);
            }));
            items.push(menu_row(t, "内联公式", "Ctrl+M", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::InlineMath, tx);
            }));
            if s.markdown_highlight { items.push(menu_row(t, "高亮", "", !s.read_only, |s, tx| { s.apply_format(FormatAction::Highlight, tx); })); }
            items.push(menu_row(t, "注释", "", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::Comment, tx);
            }));
            items.push(menu_separator(t));
            items.push(menu_row(t, "超链接", "Ctrl+K", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::Link, tx);
            }));
            items.push(submenu_row(s, t, "链接操作", "link", s.has_inline_object(false)));
            items.push(submenu_row(s, t, "图像", "image", !s.read_only || s.has_inline_object(true)));
            items.push(menu_separator(t));
            items.push(menu_row(t, "清除样式", "Ctrl+\\", !s.read_only, |s, tx| {
                s.apply_format(FormatAction::ClearFormat, tx);
            }));
        }
        4 => {
            items.push(dropdown_item(
                t,
                "显示 / 隐藏侧边栏",
                "Ctrl+Shift+L",
                |s, _| {
                    s.toggle_sidebar();
                },
            ));
            items.push(dropdown_item(t, "大纲", "Ctrl+Shift+1", |s, _| s.show_outline()));
            items.push(dropdown_item(t, "文档列表", "Ctrl+Shift+2", |s, _| s.show_file_view(false)));
            items.push(dropdown_item(t, "文件树", "Ctrl+Shift+3", |s, _| s.show_file_view(true)));
            items.push(dropdown_item(t, "搜索", "Ctrl+Shift+F", |s, tx| s.open_workspace_search(tx, None)));
            items.push(menu_separator(t));
            items.push(MenuEntry::item(MenuItem::new("源码模式").shortcut("Ctrl+/").checked(s.view_mode == ViewMode::Source)
                .on_select(|s: &mut State| { s.dismiss_transient_menus(); s.toggle_source(); })));
            items.push(MenuEntry::item(MenuItem::new("只读模式").checked(s.read_only)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.toggle_read_only(tx); })));
            items.push(menu_separator(t));
            items.push(MenuEntry::item(MenuItem::new("专注模式").shortcut("F8").checked(s.focus_mode)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.toggle_focus_mode(tx); })));
            items.push(MenuEntry::item(MenuItem::new("打字机模式").shortcut("F9").checked(s.typewriter_mode)
                .on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.toggle_typewriter_mode(tx); })));
            items.push(menu_separator(t));
            items.push(MenuEntry::item(MenuItem::new("状态栏").checked(s.show_status_bar)
                .on_select(|s: &mut State| {
                    s.dismiss_transient_menus();
                    s.show_status_bar = !s.show_status_bar;
                    s.save_prefs();
                })));
            items.push(MenuEntry::item(MenuItem::new("工具栏").checked(s.show_toolbar)
                .on_select(|s: &mut State| { s.dismiss_transient_menus(); s.show_toolbar = !s.show_toolbar; s.save_prefs(); })));
            items.push(MenuEntry::item(MenuItem::new("字数统计窗口").key("menu-word-count").on_select_tx(|s: &mut State, tx| { s.dismiss_transient_menus(); s.commit_block(); s.word_count_open = true; tx.focus_when_shown("word-count-close", false); })));
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "切换全屏", "F11", |_, tx| tx.toggle_full_screen()));
            items.push(MenuEntry::item(MenuItem::new("保持窗口在最前端").checked(s.always_on_top).disabled(s.window_handle.is_none())
                .on_select(|s: &mut State| { s.dismiss_transient_menus(); s.toggle_always_on_top(); })));
            items.push(menu_separator(t));
            items.push(MenuEntry::item(MenuItem::new("实际大小").shortcut("Ctrl+Shift+9")
                .checked(s.editor_font_size == 16.0 && s.editor_line_spacing == 1.0)
                .on_select(|s: &mut State| { s.dismiss_transient_menus(); s.reset_typography(); })));
            items.push(dropdown_item(t, "放大", "Ctrl+Shift+=", |s, _| {
                s.zoom_typography(1.0)
            }));
            items.push(dropdown_item(t, "缩小", "Ctrl+Shift+-", |s, _| {
                s.zoom_typography(-1.0)
            }));
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "应用内窗口切换", "Ctrl+Tab", |s, tx| s.next_document(tx)));
        }
        5 => {
            for name in theme::ThemeName::ALL {
                items.push(theme_choice(t, name, s.current_theme() == name));
            }
        }
        6 => {
            items.push(dropdown_item(t, "快速入门", "", State::open_quick_start));
            items.push(dropdown_item(t, "Markdown 参考", "", State::open_markdown_guide));
            items.push(dropdown_item(t, "快捷键", "", State::open_shortcuts));
            items.push(menu_separator(t));
            for (label, url) in [
                ("项目主页", crate::PROJECT_HOME),
                ("反馈问题", crate::PROJECT_ISSUES),
                ("版本与下载", crate::PROJECT_RELEASES),
            ] {
                items.push(dropdown_item(t, label, "", move |_, tx| {
                    let _ = tx.open_url(url);
                }));
            }
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "关于", "", |s, _| s.about_open = true));
        }
        _ => {}
    }
    items
}

#[cfg(not(target_os = "macos"))]
fn submenu_entries(s: &State, t: &Theme, id: &str) -> Vec<MenuEntry> {
    let mut items = Vec::new();
    match id {
        "recent" => {
            for path in s.recent_files.iter().take(10) {
                let target = path.clone();
                let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                items.push(dropdown_item(t, &name, "", move |s, tx| s.open_path(target.clone(), tx)));
            }
            items.push(menu_separator(t));
            items.push(dropdown_item(t, "清除最近文件", "", |s, _| s.clear_recent_files()));
            if !s.recent_dirs.is_empty() {
                items.push(menu_separator(t));
                for dir in s.recent_dirs.iter().take(4) {
                    let target = dir.clone();
                    let name = dir.file_name().unwrap_or(dir.as_os_str()).to_string_lossy();
                    items.push(dropdown_item(t, &format!("目录：{name}"), "", move |s, tx| s.open_folder(target.clone(), tx)));
                }
                items.push(dropdown_item(t, "清除最近目录", "", |s, _| s.clear_recent_dirs()));
            }
        }
        "export" => {
            items.push(dropdown_item(t, "HTML…", "Ctrl+Shift+E", State::export_dialog));
            items.push(dropdown_item(t, "PDF…", "Ctrl+Shift+P", State::export_pdf_dialog));
            for format in [crate::services::pandoc::ExportFormat::Docx, crate::services::pandoc::ExportFormat::Epub, crate::services::pandoc::ExportFormat::Plain, crate::services::pandoc::ExportFormat::Rst, crate::services::pandoc::ExportFormat::Latex] {
                items.push(dropdown_item(t, &format!("{}…", format.label()), "", move |s, tx| s.export_pandoc_dialog(format, tx)));
            }
            items.push(dropdown_item(t, "页面设置…", "", |s, _| s.open_settings(crate::app::SettingsTab::Export)));
            if !s.recent_exports.is_empty() {
                items.push(menu_separator(t));
                for path in s.recent_exports.iter().take(4) {
                    let target = path.clone();
                    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
                    items.push(dropdown_item(t, &name, "", move |s, tx| s.open_recent_export(&target, tx)));
                }
                items.push(dropdown_item(t, "清除最近导出", "", |s, _| s.clear_recent_exports()));
            }
        }
        "table" => {
            items.push(dropdown_item(t, "插入表格…", "Ctrl+T", |s, tx| { s.apply_format(FormatAction::Table, tx); }));
            items.push(menu_separator(t));
            for (label, action) in [
                ("在上方插入行", crate::app::TableAction::InsertAbove),
                ("在下方插入行", crate::app::TableAction::InsertBelow),
                ("删除当前行", crate::app::TableAction::DeleteRow),
                ("在左侧插入列", crate::app::TableAction::InsertLeft),
                ("在右侧插入列", crate::app::TableAction::InsertRight),
                ("删除当前列", crate::app::TableAction::DeleteColumn),
                ("左对齐", crate::app::TableAction::AlignLeft),
                ("居中对齐", crate::app::TableAction::AlignCenter),
                ("右对齐", crate::app::TableAction::AlignRight),
                ("删除表格", crate::app::TableAction::DeleteTable),
            ] {
                items.push(menu_row(t, label, if matches!(action, crate::app::TableAction::DeleteRow) { "Ctrl+Shift+Backspace" } else { "" }, s.can_edit_table(action), move |s, tx| { s.edit_table(action, tx); }));
            }
        }
        "alerts" => {
            for (label, kind) in [("Note", "NOTE"), ("Tip", "TIP"), ("Important", "IMPORTANT"), ("Warning", "WARNING"), ("Caution", "CAUTION")] {
                items.push(menu_row(t, label, "", !s.read_only, move |s, tx| { s.insert_alert(kind, tx); }));
            }
        }
        "code-tools" => {
            items.push(menu_row(t, "复制代码", "", s.has_code_at_caret(), |s, tx| { s.copy_code_at_caret(tx); }));
            items.push(menu_row(t, "移除代码块格式", "", !s.read_only && s.has_code_at_caret(), |s, tx| { s.unwrap_code_at_caret(tx); }));
        }
        "list-indent" => {
            items.push(menu_row(t, "增加缩进", "Ctrl+[ / Tab", s.can_indent_list(true), |s, tx| { s.indent_list(true, tx); }));
            items.push(menu_row(t, "减少缩进", "Ctrl+] / Shift+Tab", s.can_indent_list(false), |s, tx| { s.indent_list(false, tx); }));
        }
        "link" => {
            items.push(menu_row(t, "打开链接", "", s.object_has_web_url(false), |s, tx| s.open_object_url(false, tx)));
            items.push(menu_row(t, "复制链接地址", "", s.has_inline_object(false), |s, tx| s.copy_object_destination(false, tx)));
            items.push(menu_row(t, "移除链接", "", !s.read_only && s.has_inline_object(false), |s, tx| { s.unlink(tx); }));
            items.push(menu_row(t, "转换为链接引用", "", !s.read_only && s.has_inline_object(false), |s, tx| { s.convert_link_to_reference(tx); }));
        }
        "image" => {
            items.push(menu_row(t, "插入图片…", "Ctrl+Shift+I", !s.read_only, State::insert_image_dialog));
            items.push(menu_row(t, "替换图片…", "", !s.read_only && s.has_inline_object(true), State::replace_image_dialog));
            items.push(menu_row(t, "复制图片", "", s.can_copy_image(), State::copy_image_at_caret));
            items.push(menu_row(t, "复制图片地址", "", s.has_inline_object(true), |s, tx| s.copy_object_destination(true, tx)));
            items.push(menu_row(t, "复制图片文件路径", "", s.can_copy_image(), State::copy_image_path_at_caret));
            items.push(menu_row(t, "打开图片链接", "", s.object_has_web_url(true), |s, tx| s.open_object_url(true, tx)));
            items.push(menu_row(t, "打开图片所在文件夹", "", s.can_copy_image(), State::open_image_location_at_caret));
            items.push(menu_row(t, "转换为相对路径", "", !s.read_only && s.can_copy_image(), |s, tx| { s.convert_image_path(false, tx); }));
            items.push(menu_row(t, "转换为绝对路径", "", !s.read_only && s.can_copy_image(), |s, tx| { s.convert_image_path(true, tx); }));
            items.push(menu_row(t, "移除图片引用", "", !s.read_only && s.has_inline_object(true), |s, tx| { s.remove_image_reference(tx); }));
        }
        "math-tools" => {
            for (label, tool) in [("复制 LaTeX", crate::app::MathTool::CopyLatex), ("转换为内联公式", crate::app::MathTool::Inline), ("转换为公式块", crate::app::MathTool::Display)] {
                items.push(menu_row(t, label, "", s.can_math_tool(tool), move |s, tx| { s.math_tool(tool, tx); }));
            }
        }
        "delete-range" => {
            for (label, kind) in [
                ("删除段落 / 块", "paragraph"),
                ("删除样式范围", "styled"),
                ("删除当前单词", "word"),
                ("删除至行首", "line-start"),
                ("删除至行尾", "line-end"),
                ("删除行 / 句子", "sentence"),
                ("删除当前行内容", "line"),
            ] {
                items.push(menu_row(t, label, if kind == "word" { "Ctrl+Shift+D" } else { "" }, !s.read_only && (kind != "styled" || s.has_styled_scope()), move |s, tx| { s.delete_range(kind, tx); }));
            }
        }
        "smart-punctuation" => {
            items.push(MenuEntry::item(MenuItem::new("智能引号").checked(s.smart_quotes)
                .on_select(|s: &mut State| { s.dismiss_transient_menus(); s.smart_quotes = !s.smart_quotes; s.save_prefs(); })));
            items.push(MenuEntry::item(MenuItem::new("智能破折号").checked(s.smart_dashes)
                .on_select(|s: &mut State| { s.dismiss_transient_menus(); s.smart_dashes = !s.smart_dashes; s.save_prefs(); })));
        }
        "whitespace" => {
            items.push(menu_row(t, "删除行尾空格（保留 Markdown 换行）", "", !s.read_only, |s, tx| { s.trim_line_trailing_spaces(tx); }));
            items.push(menu_row(t, "在文件末尾添加换行", "", !s.read_only, |s, tx| { s.ensure_final_newline(tx); }));
        }
        "line-endings" => {
            items.push(menu_row(t, "LF（Unix）", if !s.doc().text.text.contains("\r\n") { "✓" } else { "" }, !s.read_only, |s, tx| { s.convert_line_endings(false, tx); }));
            items.push(menu_row(t, "CRLF（Windows）", if s.doc().text.text.contains("\r\n") { "✓" } else { "" }, !s.read_only, |s, tx| { s.convert_line_endings(true, tx); }));
        }
        "select" => {
            items.push(dropdown_item(t, "全选", "Ctrl+A", State::menu_select_all));
            items.push(dropdown_item(t, "选择单词", "Ctrl+D", |s, _| { s.select_current_word(); }));
            items.push(dropdown_item(t, "选择行 / 句子", "", |s, tx| { s.select_line_or_sentence(tx); }));
            items.push(menu_row(t, "选择样式范围", "", s.has_styled_scope(), |s, _| { s.select_styled_scope(); }));
            items.push(menu_row(t, "选择表格单元格", "Ctrl+E", s.has_table_at_caret(), |s, tx| { s.select_table_range(false, tx); }));
            items.push(menu_row(t, "选择表格行", "Ctrl+L", s.has_table_at_caret(), |s, tx| { s.select_table_range(true, tx); }));
        }
        "find" => {
            items.push(dropdown_item(t, "查找", "Ctrl+F", |s, tx| {
                s.open_find(tx, false);
            }));
            items.push(menu_row(t, "替换", "Ctrl+H", !s.read_only, |s, tx| {
                s.open_find(tx, true);
            }));
            items.push(dropdown_item(t, "查找下一个", "F3", |s, tx| {
                if !s.find_bar_open {
                    s.open_find(tx, false);
                }
                if !s.find_query.text.is_empty() {
                    s.next_match(true, tx);
                }
            }));
            items.push(dropdown_item(t, "查找上一个", "Shift+F3", |s, tx| {
                if !s.find_bar_open {
                    s.open_find(tx, false);
                }
                if !s.find_query.text.is_empty() {
                    s.next_match(false, tx);
                }
            }));
        }
        "task" => {
            items.push(dropdown_item(t, "标记为已完成", "", |s, tx| { s.apply_format(FormatAction::TaskComplete, tx); }));
            items.push(dropdown_item(t, "标记为未完成", "", |s, tx| { s.apply_format(FormatAction::TaskIncomplete, tx); }));
        }
        _ => {}
    }
    items
}

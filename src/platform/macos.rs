//! macOS desktop integration: native top menu bar, localized system labels and
//! the unified titlebar that keeps the traffic lights clear of app content.

use rune::{App, Label, MenuItem, Shortcut, Tx};

use crate::app::{FormatAction, SettingsTab, SidebarTab, State};

/// Height of the in-window custom titlebar band (points). The three macOS
/// traffic lights are centred in this band by Rune's `Titlebar`.
pub const TITLEBAR_H: f32 = 38.0;

pub fn configure(app: App<State>) -> App<State> {
    install_labels();
    let app = app
        .standard_menus()
        .titlebar(rune::Titlebar::new(TITLEBAR_H));
    native_menu_items()
        .into_iter()
        .fold(app, |app, item| app.menu_item(item))
}

fn install_labels() {
    rune::set_labels(|label| {
        Some(match label {
            Label::Menu("File") => "文件".into(),
            Label::Menu("Edit") => "编辑".into(),
            Label::Menu("Paragraph") => "段落".into(),
            Label::Menu("Format") => "格式".into(),
            Label::Menu("View") => "视图".into(),
            Label::Menu("Theme") => "主题".into(),
            Label::Menu("Window") => "窗口".into(),
            Label::Menu("Help") => "帮助".into(),
            Label::Undo => "撤销".into(),
            Label::Redo => "重做".into(),
            Label::Cut => "剪切".into(),
            Label::Copy => "复制".into(),
            Label::Paste => "粘贴".into(),
            Label::SelectAll => "全选".into(),
            Label::Minimize => "最小化".into(),
            Label::Zoom => "缩放".into(),
            Label::Close => "关闭".into(),
            Label::BringAllToFront => "前置全部窗口".into(),
            Label::StartDictation => "开始听写…".into(),
            Label::EmojiAndSymbols => "表情与符号".into(),
            Label::About(app) => format!("关于 {app}"),
            Label::Services => "服务".into(),
            Label::Hide(app) => format!("隐藏 {app}"),
            Label::HideOthers => "隐藏其他".into(),
            Label::ShowAll => "全部显示".into(),
            Label::Quit(app) => format!("退出 {app}"),
            Label::Cancel => "取消".into(),
            Label::Maximize => "最大化".into(),
            Label::Restore => "还原".into(),
            _ => return None,
        })
    });
}

fn with_shortcut(item: MenuItem<State>, accel: &str) -> MenuItem<State> {
    match accel.parse::<Shortcut>() {
        Ok(shortcut) => item.key_equivalent(shortcut),
        Err(err) => panic!("invalid macOS menu shortcut {accel:?}: {err}"),
    }
}

fn item(
    title: &str,
    id: &str,
    menu: &str,
    accel: &str,
    action: fn(&mut State, &mut Tx),
) -> MenuItem<State> {
    // AppKit can dispatch a menu equivalent before the focused field sees
    // the key. Apply the same mode boundary as the editor's key handler.
    let item = if matches!(menu, "Format" | "Paragraph") {
        MenuItem::with_action(title, move |s: &mut State, tx| {
            if s.view_mode == crate::app::ViewMode::Live && !s.read_only {
                action(s, tx);
            }
        })
    } else {
        MenuItem::new(title, action)
    }.id(id).menu(menu);
    if accel.is_empty() {
        item
    } else {
        with_shortcut(item, accel)
    }
}

fn after_item(
    title: &str,
    id: &str,
    menu: &str,
    after: &str,
    accel: &str,
    action: fn(&mut State, &mut Tx),
) -> MenuItem<State> {
    let item = MenuItem::new(title, action)
        .id(id)
        .menu(menu)
        .after(after);
    if accel.is_empty() {
        item
    } else {
        with_shortcut(item, accel)
    }
}

fn sep(menu: &str) -> MenuItem<State> {
    MenuItem::separator().menu(menu)
}

fn sep_after(menu: &str, after: &str) -> MenuItem<State> {
    MenuItem::separator().menu(menu).after(after)
}

fn native_menu_items() -> Vec<MenuItem<State>> {
    vec![
        // ── Application menu ────────────────────────────────────────────
        MenuItem::about("关于 Typora Rune", |s: &mut State, _: &mut Tx| {
            s.about_open = true;
        })
        .id("app-about"),
        with_shortcut(
            MenuItem::new("偏好设置…", |s: &mut State, _: &mut Tx| {
                s.open_settings(SettingsTab::General);
            })
            .id("app-settings"),
            "cmd+comma",
        ),
        // ── File ────────────────────────────────────────────────────────
        item("新建", "file-new", "File", "cmd+n", |s, tx| {
            s.new_doc(tx);
        }),
        item("新建窗口", "file-new-window", "File", "shift+cmd+n", |s, _| {
            s.open_new_window();
        }),
        item("打开…", "file-open", "File", "cmd+o", |s, tx| {
            s.open_dialog(tx);
        }),
        item(
            "打开文件夹…",
            "file-open-folder",
            "File",
            "shift+cmd+o",
            |s, tx| {
                s.open_folder_dialog(tx);
            },
        ),
        item(
            "导入 Markdown 文件…",
            "file-import",
            "File",
            "",
            |s, tx| {
                s.import_markdown_dialog(tx);
            },
        ),
        item(
            "快速打开…",
            "file-quick-open",
            "File",
            "cmd+p",
            |s, tx| {
                s.open_quick(tx);
            },
        ),
        item("重新打开关闭的文件", "file-reopen-closed", "File", "shift+cmd+t", State::reopen_closed_file),
        sep("File"),
        item("保存", "file-save", "File", "cmd+s", |s, tx| {
            s.save(tx);
        }),
        item("另存为…", "file-save-as", "File", "shift+cmd+s", |s, tx| {
            s.save_as(tx);
        }),
        sep("File"),
        item("创建副本", "file-duplicate", "File", "", |s, tx| {
            s.active_duplicate(tx);
        }),
        item("重命名", "file-rename", "File", "", |s, tx| {
            s.active_rename(tx);
        }),
        item("移动到…", "file-move", "File", "", |s, tx| {
            s.move_active_dialog(tx);
        }),
        item("删除", "file-delete", "File", "", |s, _| {
            s.active_delete();
        }),
        item("恢复到已保存版本", "file-revert", "File", "", |s, _| {
            s.begin_revert_active();
        }),
        item("页面设置…", "file-page-setup", "File", "", |s, _| {
            s.open_settings(SettingsTab::Export);
        }),
        item(
            "打印预览（生成 PDF）…",
            "file-print-preview",
            "File",
            "",
            |s, tx| {
                s.print_preview(tx);
            },
        ),
        sep("File"),
        item(
            "导出 HTML…",
            "file-export-html",
            "File",
            "shift+cmd+e",
            |s, tx| {
                s.export_dialog(tx);
            },
        ),
        item(
            "导出 PDF…",
            "file-export-pdf",
            "File",
            "shift+cmd+p",
            |s, tx| {
                s.export_pdf_dialog(tx);
            },
        ),
        sep("File"),
        item(
            "关闭当前文档",
            "file-close",
            "File",
            "cmd+w",
            |s, tx| {
                s.request_close_active(tx);
            },
        ),
        // ── Edit (Undo/Redo/Cut/Copy/Paste/Select All come from standard menus) ──
        sep_after("Edit", "selectAll:"),
        after_item(
            "复制为 Markdown",
            "edit-copy-markdown",
            "Edit",
            "selectAll:",
            "",
            |s, tx| {
                s.edit_copy_as_markdown(tx);
            },
        ),
        after_item(
            "复制为 HTML 代码",
            "edit-copy-html",
            "Edit",
            "selectAll:",
            "",
            |s, tx| {
                s.edit_copy_as_html(tx);
            },
        ),
        sep_after("Edit", "selectAll:"),
        after_item("查找", "edit-find", "Edit", "selectAll:", "cmd+f", |s, tx| {
            s.open_find(tx, false);
        }),
        after_item(
            "替换",
            "edit-replace",
            "Edit",
            "selectAll:",
            "alt+cmd+f",
            |s, tx| {
                s.open_find(tx, true);
            },
        ),
        after_item(
            "查找下一个",
            "edit-find-next",
            "Edit",
            "selectAll:",
            "f3",
            |s, tx| {
                if !s.find_bar_open {
                    s.open_find(tx, false);
                }
                if !s.find_query.text.is_empty() {
                    s.next_match(true, tx);
                }
            },
        ),
        after_item(
            "查找上一个",
            "edit-find-prev",
            "Edit",
            "selectAll:",
            "shift+f3",
            |s, tx| {
                if !s.find_bar_open {
                    s.open_find(tx, false);
                }
                if !s.find_query.text.is_empty() {
                    s.next_match(false, tx);
                }
            },
        ),
        after_item(
            "在工作区中搜索…",
            "edit-workspace-search",
            "Edit",
            "selectAll:",
            "shift+cmd+f",
            |s, tx| {
                if s.workspace_search_open {
                    s.close_workspace_search();
                } else {
                    s.open_workspace_search(tx, None);
                }
            },
        ),
        // ── Paragraph ──────────────────────────────────────────────────
        item("一级标题", "paragraph-h1", "Paragraph", "cmd+1", |s, tx| {
            s.apply_format(FormatAction::Heading(1), tx);
        }),
        item("二级标题", "paragraph-h2", "Paragraph", "cmd+2", |s, tx| {
            s.apply_format(FormatAction::Heading(2), tx);
        }),
        item("三级标题", "paragraph-h3", "Paragraph", "cmd+3", |s, tx| {
            s.apply_format(FormatAction::Heading(3), tx);
        }),
        item("四级标题", "paragraph-h4", "Paragraph", "cmd+4", |s, tx| {
            s.apply_format(FormatAction::Heading(4), tx);
        }),
        item("五级标题", "paragraph-h5", "Paragraph", "cmd+5", |s, tx| {
            s.apply_format(FormatAction::Heading(5), tx);
        }),
        item("六级标题", "paragraph-h6", "Paragraph", "cmd+6", |s, tx| {
            s.apply_format(FormatAction::Heading(6), tx);
        }),
        item(
            "提升标题级别",
            "paragraph-h-promote",
            "Paragraph",
            "",
            |s, tx| {
                s.apply_format(FormatAction::IncreaseHeading, tx);
            },
        ),
        item(
            "降低标题级别",
            "paragraph-h-demote",
            "Paragraph",
            "",
            |s, tx| {
                s.apply_format(FormatAction::DecreaseHeading, tx);
            },
        ),
        sep("Paragraph"),
        item(
            "引用",
            "paragraph-quote",
            "Paragraph",
            "shift+cmd+q",
            |s, tx| {
                s.apply_format(FormatAction::Quote, tx);
            },
        ),
        item(
            "代码块",
            "paragraph-code-block",
            "Paragraph",
            "shift+cmd+k",
            |s, tx| {
                s.apply_format(FormatAction::CodeBlock, tx);
            },
        ),
        item("表格", "paragraph-table", "Paragraph", "", |s, tx| {
            s.apply_format(FormatAction::Table, tx);
        }),
        sep("Paragraph"),
        item(
            "无序列表",
            "paragraph-bullet-list",
            "Paragraph",
            "",
            |s, tx| {
                s.apply_format(FormatAction::BulletList, tx);
            },
        ),
        item(
            "有序列表",
            "paragraph-numbered-list",
            "Paragraph",
            "",
            |s, tx| {
                s.apply_format(FormatAction::NumberedList, tx);
            },
        ),
        item(
            "任务列表",
            "paragraph-task-list",
            "Paragraph",
            "",
            |s, tx| {
                s.apply_format(FormatAction::TaskList, tx);
            },
        ),
        item(
            "标记为已完成",
            "paragraph-task-complete",
            "Paragraph",
            "",
            |s, tx| {
                s.apply_format(FormatAction::TaskComplete, tx);
            },
        ),
        item(
            "标记为未完成",
            "paragraph-task-incomplete",
            "Paragraph",
            "",
            |s, tx| {
                s.apply_format(FormatAction::TaskIncomplete, tx);
            },
        ),
        sep("Paragraph"),
        item(
            "水平分割线",
            "paragraph-hr",
            "Paragraph",
            "",
            |s, tx| {
                s.apply_format(FormatAction::HorizontalRule, tx);
            },
        ),
        // ── Format ─────────────────────────────────────────────────────
        item("加粗", "format-bold", "Format", "cmd+b", |s, tx| {
            s.apply_format(FormatAction::Bold, tx);
        }),
        item("斜体", "format-italic", "Format", "cmd+i", |s, tx| {
            s.apply_format(FormatAction::Italic, tx);
        }),
        item(
            "下划线",
            "format-underline",
            "Format",
            "cmd+u",
            |s, tx| {
                s.apply_format(FormatAction::Underline, tx);
            },
        ),
        item("删除线", "format-strike", "Format", "", |s, tx| {
            s.apply_format(FormatAction::Strikethrough, tx);
        }),
        sep("Format"),
        item(
            "行内代码",
            "format-code",
            "Format",
            "shift+cmd+backquote",
            |s, tx| {
                s.apply_format(FormatAction::InlineCode, tx);
            },
        ),
        item("内联公式", "format-math", "Format", "cmd+m", |s, tx| {
            s.apply_format(FormatAction::InlineMath, tx);
        }),
        item("注释", "format-comment", "Format", "", |s, tx| {
            s.apply_format(FormatAction::Comment, tx);
        }),
        item("超链接", "format-link", "Format", "cmd+k", |s, tx| {
            s.apply_format(FormatAction::Link, tx);
        }),
        item(
            "插入图片…",
            "format-image",
            "Format",
            "shift+cmd+i",
            |s, tx| {
                s.insert_image_dialog(tx);
            },
        ),
        sep("Format"),
        item("清除样式", "format-clear", "Format", "", |s, tx| {
            s.apply_format(FormatAction::ClearFormat, tx);
        }),
        // ── View ───────────────────────────────────────────────────────
        item(
            "切换侧边栏",
            "view-sidebar",
            "View",
            "shift+cmd+l",
            |s, _| {
                s.toggle_sidebar();
            },
        ),
        item(
            "源码模式",
            "view-source",
            "View",
            "cmd+slash",
            |s, tx| {
                s.toggle_source(tx);
            },
        ),
        item(
            "显示 / 隐藏状态栏",
            "view-status-bar",
            "View",
            "",
            |s, _| {
                s.show_status_bar = !s.show_status_bar;
                s.save_prefs();
            },
        ),
        sep("View"),
        item(
            "放大字号",
            "view-zoom-in",
            "View",
            "cmd+equal",
            |s, _| {
                s.zoom_typography(1.0);
            },
        ),
        item(
            "缩小字号",
            "view-zoom-out",
            "View",
            "cmd+minus",
            |s, _| {
                s.zoom_typography(-1.0);
            },
        ),
        item(
            "实际大小（重置字号与行距）",
            "view-zoom-reset",
            "View",
            "cmd+0",
            |s, _| {
                s.reset_typography();
            },
        ),
        sep("View"),
        item(
            "文件列表",
            "view-files",
            "View",
            "",
            |s, _| {
                s.sidebar_open = true;
                s.close_find();
                s.sidebar_tab = SidebarTab::Files;
            },
        ),
        item("大纲", "view-outline", "View", "", |s, _| {
            s.sidebar_open = true;
            s.close_find();
            s.sidebar_tab = SidebarTab::Outline;
        }),
        // ── Theme ──────────────────────────────────────────────────────
        item("GitHub", "theme-github", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::GitHub)),
        item("Newsprint", "theme-newsprint", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::Newsprint)),
        item("Night", "theme-night", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::Night)),
        item("Pixyll", "theme-pixyll", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::Pixyll)),
        item("Whitey", "theme-whitey", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::Whitey)),
        item(crate::theme::ThemeName::Pearl.label(), "theme-pearl", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::Pearl)),
        item(crate::theme::ThemeName::Parchment.label(), "theme-parchment", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::Parchment)),
        item(crate::theme::ThemeName::Ink.label(), "theme-ink", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::Ink)),
        item(crate::theme::ThemeName::Reed.label(), "theme-reed", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::Reed)),
        item(crate::theme::ThemeName::Sky.label(), "theme-sky", "Theme", "", |s, _| s.set_theme(crate::theme::ThemeName::Sky)),
        // ── Help ───────────────────────────────────────────────────────
        item(
            "关于 Typora Rune",
            "help-about",
            "Help",
            "",
            |s, _| {
                s.about_open = true;
            },
        ),
        item(
            "快速入门",
            "help-quick-start",
            "Help",
            "",
            |s, tx| s.open_quick_start(tx),
        ),
        item(
            "Markdown 参考",
            "help-markdown",
            "Help",
            "",
            |s, tx| s.open_markdown_guide(tx),
        ),
        item("快捷键", "help-shortcuts", "Help", "", |s, tx| s.open_shortcuts(tx)),
        sep("Help"),
        item(
            "项目主页",
            "help-homepage",
            "Help",
            "",
            |_, tx: &mut Tx| {
                let _ = tx.open_url(crate::PROJECT_HOME);
            },
        ),
        item("反馈问题", "help-issues", "Help", "", |_, tx| {
            let _ = tx.open_url(crate::PROJECT_ISSUES);
        }),
        item("版本与下载", "help-releases", "Help", "", |_, tx| {
            let _ = tx.open_url(crate::PROJECT_RELEASES);
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const ACCELERATORS: &[&str] = &[
        "cmd+comma",
        "cmd+n",
        "shift+cmd+n",
        "cmd+o",
        "shift+cmd+o",
        "cmd+p",
        "cmd+s",
        "shift+cmd+s",
        "shift+cmd+e",
        "shift+cmd+p",
        "cmd+w",
        "cmd+f",
        "alt+cmd+f",
        "f3",
        "shift+f3",
        "shift+cmd+f",
        "cmd+1",
        "cmd+2",
        "cmd+3",
        "cmd+4",
        "cmd+5",
        "cmd+6",
        "shift+cmd+q",
        "shift+cmd+k",
        "cmd+b",
        "cmd+i",
        "cmd+u",
        "shift+cmd+backquote",
        "cmd+m",
        "cmd+k",
        "shift+cmd+i",
        "shift+cmd+l",
        "cmd+slash",
        "cmd+equal",
        "cmd+minus",
        "cmd+0",
        "shift+cmd+t",
    ];

    #[test]
    fn mac_menu_accelerators_are_valid() {
        for accel in ACCELERATORS {
            assert!(
                accel.parse::<Shortcut>().is_ok(),
                "invalid shortcut: {accel}"
            );
        }
    }

    #[test]
    fn mac_menu_accelerators_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for accel in ACCELERATORS {
            let shortcut: Shortcut = accel.parse().unwrap();
            assert!(seen.insert(shortcut), "duplicate shortcut: {accel}");
        }
    }
}

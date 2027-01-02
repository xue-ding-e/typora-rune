use super::*;

pub(crate) fn settings_radio<F>(t: &Theme, key: &str, label: &str, checked: bool, action: F) -> El
where
    F: Fn(&mut State, &mut Tx) + 'static,
{
    row()
        .key(key)
        .role("radio")
        .label(format!(
            "{} {label}",
            if checked { "已选择" } else { "未选择" }
        ))
        .w_full()
        .h(30.0)
        .px(8.0)
        .gap(8.0)
        .items_center()
        .radius(4.0)
        .cursor(Cursor::Pointer)
        .hover_fill(t.overlay_hover)
        .child(
            text(if checked { "◉" } else { "○" })
                .font(FONT_OVERLAY)
                .color(if checked {
                    t.file_active_border
                } else {
                    t.footer_text
                })
                .w(16.0),
        )
        .child(
            text(label.to_string())
                .font(FONT_OVERLAY)
                .color(t.overlay_text),
        )
        .on_press(action)
}

fn theme_row(s: &State, t: &Theme, names: [theme::ThemeName; 5]) -> El {
    row().w_full().gap(6.0).children(names.into_iter().map(|name| {
        let sample = theme::named_theme(name);
        let active = s.current_theme() == name;
        row().key(format!("settings-theme-{}", name.id()))
            .role("radio").label(name.label()).checked(active).focusable(true)
            .h(32.0).grow(1.0).min_w(0.0).center().radius(4.0)
            .fill(sample.editor_bg)
            .border(if active { 2.0 } else { 1.0 }, if active { t.link } else { t.overlay_border })
            .hover_fill(sample.file_hover_bg).cursor(Cursor::Pointer)
            .child(text(name.label()).font(FONT_OVERLAY).color(sample.text))
            .on_press(move |s: &mut State, tx: &mut Tx| { s.set_theme(name); tx.instant(); })
    }))
}

pub(crate) fn settings_overlay(s: &State, t: &Theme) -> El {
    let mut nav = col()
        .w(148.0)
        .h_full()
        .pt(20.0)
        .pl(14.0)
        .pr(10.0)
        .gap(4.0)
        .fill(t.menu_bg);
    nav = nav.child(
        text("偏好设置")
            .font(TextStyle::new(16.0, 700.0))
            .color(t.overlay_text)
            .mb(12.0),
    );
    for (tab, label, key) in [
        (
            crate::app::SettingsTab::General,
            "通用",
            "settings-tab-general",
        ),
        (
            crate::app::SettingsTab::Editor,
            "编辑器",
            "settings-tab-editor",
        ),
        (crate::app::SettingsTab::Markdown, "Markdown", "settings-tab-markdown"),
        (
            crate::app::SettingsTab::Image,
            "图像",
            "settings-tab-image",
        ),
        (
            crate::app::SettingsTab::Export,
            "导出",
            "settings-tab-export",
        ),
    ] {
        let active = s.settings_tab == tab;
        nav = nav.child(
            row()
                .key(key)
                .role("tab")
                .label(label)
                .w_full()
                .h(32.0)
                .px(10.0)
                .items_center()
                .radius(4.0)
                .cursor(Cursor::Pointer)
                .fill(if active {
                    t.overlay_hover
                } else {
                    Color::TRANSPARENT
                })
                .hover_fill(t.overlay_hover)
                .child(
                    text(label)
                        .font(TextStyle::new(13.4, if active { 700.0 } else { 400.0 }))
                        .color(if active { t.tab_active } else { t.file_text }),
                )
                .on_press(move |s: &mut State| {
                    s.settings_tab = tab;
                }),
        );
    }
    nav = nav
        .child(el().grow(1.0))
        .child(text("更改会即时保存").font(FONT_SMALL).color(t.footer_text));
    let mut content = col().key("settings-content").grow(1.0).min_w(0.0).h_full().padding(24.0).gap(10.0).scroll(ScrollSpec::default());
    match s.settings_tab {
        crate::app::SettingsTab::General => {
            content = content
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text("通用").font(TextStyle::new(20.0, 700.0)).color(t.overlay_text))
                        .child(modal_button(t, "settings-close", "关闭", false, State::dismiss_dialog)),
                )
                .child(text("主题").font(FONT_SMALL).color(t.footer_text))
                .child(theme_row(s, t, theme::ThemeName::ALL))
                .child(text("旧版配色").font(FONT_SMALL).color(t.footer_text))
                .child(theme_row(s, t, theme::ThemeName::RUNE))
                .child(el().w_full().h(1.0).fill(t.overlay_border).my(4.0))
                .child(text("启动与恢复").font(FONT_SMALL).color(t.footer_text))
                .child(settings_radio(
                    t,
                    "settings-restore-workspace",
                    "启动时恢复上次打开的工作区",
                    s.restore_workspace,
                    |s, _| {
                        s.restore_workspace = !s.restore_workspace;
                        s.save_prefs();
                    },
                ))
                .child(settings_radio(
                    t,
                    "settings-draft-autosave",
                    "自动保存未保存草稿（drafts/）",
                    s.draft_autosave,
                    |s, _| {
                        s.draft_autosave = !s.draft_autosave;
                        s.save_prefs();
                    },
                ))
                .child(settings_radio(
                    t,
                    "settings-restore-window",
                    "启动时恢复上次窗口位置与尺寸",
                    s.restore_window_placement,
                    |s, _| {
                        s.restore_window_placement = !s.restore_window_placement;
                        s.save_prefs();
                    },
                ))
                .child(
                    text("关闭自动保存草稿后不再写入新的草稿，已存在的草稿仍会在启动时恢复。")
                        .font(FONT_SMALL)
                        .color(t.footer_text)
                        .wrap()
                        .pt(8.0),
                );
        }
        crate::app::SettingsTab::Editor => {
            content = content
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text("编辑器").font(TextStyle::new(20.0, 700.0)).color(t.overlay_text))
                        .child(modal_button(t, "settings-close", "关闭", false, State::dismiss_dialog)),
                )
                .child(text("正文字体").font(FONT_SMALL).color(t.footer_text))
                .child(row().w_full().gap(4.0).items_center().children(theme::BodyFont::ALL.into_iter().map(|font| {
                    modal_button(t, &format!("settings-body-font-{}", font.id()), font.label(), s.body_font == font, move |s, _| { s.body_font = font; s.save_prefs(); })
                }).collect::<Vec<_>>()))
                .child(text("字号").font(FONT_SMALL).color(t.footer_text))
                .child(
                    row()
                        .gap(10.0)
                        .items_center()
                        .child(modal_button(t, "settings-font-decrease", "−", false, |s, _| {
                            s.editor_font_size = (s.editor_font_size - 1.0).clamp(12.0, 24.0);
                            s.save_prefs();
                        }))
                        .child(
                            text(format!("{:.0} px", s.editor_font_size))
                                .font(TextStyle::new(16.0, 700.0))
                                .color(t.overlay_text)
                                .w(74.0),
                        )
                        .child(modal_button(t, "settings-font-increase", "+", false, |s, _| {
                            s.editor_font_size = (s.editor_font_size + 1.0).clamp(12.0, 24.0);
                            s.save_prefs();
                        })),
                )
                .child(text("行距").font(FONT_SMALL).color(t.footer_text))
                .child(
                    row()
                        .gap(10.0)
                        .items_center()
                        .child(modal_button(t, "settings-spacing-decrease", "−", false, |s, _| {
                            s.editor_line_spacing = ((s.editor_line_spacing * 10.0 - 1.0).round() / 10.0).clamp(1.0, 2.0);
                            s.save_prefs();
                        }))
                        .child(
                            text(format!("{:.1}×", s.editor_line_spacing))
                                .font(TextStyle::new(16.0, 700.0))
                                .color(t.overlay_text)
                                .w(74.0),
                        )
                        .child(modal_button(t, "settings-spacing-increase", "+", false, |s, _| {
                            s.editor_line_spacing = ((s.editor_line_spacing * 10.0 + 1.0).round() / 10.0).clamp(1.0, 2.0);
                            s.save_prefs();
                        })),
                )
                .child(el().w_full().h(1.0).fill(t.overlay_border).my(4.0))
                .child(text("编辑行为").font(FONT_SMALL).color(t.footer_text))
                .child(settings_radio(t, "settings-auto-pair", "自动配对括号和引号", s.auto_pair, |s, _| {
                    s.auto_pair = !s.auto_pair;
                    s.save_prefs();
                }))
                .child(settings_radio(t, "settings-smart-quotes", "智能引号", s.smart_quotes, |s, _| {
                    s.smart_quotes = !s.smart_quotes;
                    s.save_prefs();
                }))
                .child(settings_radio(t, "settings-smart-dashes", "智能破折号", s.smart_dashes, |s, _| {
                    s.smart_dashes = !s.smart_dashes;
                    s.save_prefs();
                }))
                .child(settings_radio(t, "settings-spellcheck", "拼写检查", s.spellcheck, |s, _| {
                    s.spellcheck = !s.spellcheck;
                    s.save_prefs();
                }))
                .child(settings_radio(t, "settings-wrap-code", "代码块自动折行", s.wrap_code, |s, _| {
                    s.wrap_code = !s.wrap_code;
                    s.save_prefs();
                }))
                .child(settings_radio(t, "settings-hard-breaks", "单个换行符视为换行", s.hard_breaks, |s, _| {
                    s.hard_breaks = !s.hard_breaks;
                    s.save_prefs();
                }));
        }
        crate::app::SettingsTab::Markdown => {
            content = content.child(row().w_full().justify_between().items_center()
                .child(text("Markdown").font(TextStyle::new(20.0, 700.0)).color(t.overlay_text))
                .child(modal_button(t, "settings-close", "关闭", false, State::dismiss_dialog)))
                .child(text("语法支持").font(FONT_SMALL).color(t.footer_text))
                .child(settings_radio(t, "settings-auto-pair-markdown", "自动配对常用 Markdown 符号", s.auto_pair_markdown, |s, _| { s.auto_pair_markdown = !s.auto_pair_markdown; s.save_prefs(); }))
                .child(settings_radio(t, "settings-copy-markdown-default", "默认复制 Markdown 源码（保留 HTML 格式）", s.copy_markdown_by_default, |s, _| { s.copy_markdown_by_default = !s.copy_markdown_by_default; s.save_prefs(); }))
                .child(settings_radio(t, "settings-markdown-highlight", "高亮（==文字==）", s.markdown_highlight, |s, _| { s.markdown_highlight = !s.markdown_highlight; s.save_prefs(); }))
                .child(settings_radio(t, "settings-auto-links", "自动识别网址链接", s.auto_links, |s, _| { s.auto_links = !s.auto_links; s.save_prefs(); }))
                .child(settings_radio(t, "settings-markdown-hard-breaks", "单个换行符视为换行", s.hard_breaks, |s, _| { s.hard_breaks = !s.hard_breaks; s.save_prefs(); }))
                .child(text("代码块").font(FONT_SMALL).color(t.footer_text))
                .child(settings_radio(t, "settings-markdown-wrap-code", "代码块自动折行", s.wrap_code, |s, _| { s.wrap_code = !s.wrap_code; s.save_prefs(); }))
                .child(text("新代码块的默认语言（留空则不指定）").font(FONT_SMALL).color(t.footer_text))
                .child(text_input(&s.default_code_language, TextStyle::new(13.2, 400.0).lh(20.0))
                    .key("settings-default-code-language").label("默认代码语言").placeholder("例如 rust、python、js", t.tab_inactive)
                    .w_full().h(32.0).px(8.0).radius(4.0).fill(t.input_bg).color(t.code_text)
                    .on_edit(|s: &mut State| &mut s.default_code_language)
                    .on_input_change(|s: &mut State, _| s.save_prefs()));
        }
        crate::app::SettingsTab::Export => {
            content = content
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text("导出").font(TextStyle::new(20.0, 700.0)).color(t.overlay_text))
                        .child(modal_button(t, "settings-close", "关闭", false, State::dismiss_dialog)),
                )
                .child(text("HTML / PDF").font(FONT_SMALL).color(t.footer_text))
                .child(settings_radio(
                    t,
                    "settings-export-follow-theme",
                    "导出主题跟随当前编辑器主题（关闭后使用 GitHub 主题）",
                    s.export_follow_theme,
                    |s, _| {
                        s.export_follow_theme = !s.export_follow_theme;
                        s.save_prefs();
                    },
                ))
                .child(settings_radio(
                    t,
                    "settings-export-open-after",
                    "从菜单导出 HTML 后自动用默认浏览器打开",
                    s.export_open_after,
                    |s, _| {
                        s.export_open_after = !s.export_open_after;
                        s.save_prefs();
                    },
                ))
                .child(text("PDF 纸张大小").font(FONT_SMALL).color(t.footer_text))
                .child(
                    row()
                        .gap(8.0)
                        .child(modal_button(t, "settings-paper-a4", "A4", s.export_paper == "A4", |s, _| {
                            s.export_paper = "A4".into();
                            s.save_prefs();
                        }))
                        .child(modal_button(t, "settings-paper-letter", "Letter", s.export_paper == "Letter", |s, _| {
                            s.export_paper = "Letter".into();
                            s.save_prefs();
                        }))
                        .child(modal_button(t, "settings-paper-a3", "A3", s.export_paper == "A3", |s, _| {
                            s.export_paper = "A3".into();
                            s.save_prefs();
                        })),
                )
                .child(text("PDF 页边距").font(FONT_SMALL).color(t.footer_text))
                .child(
                    row()
                        .gap(8.0)
                        .child(modal_button(t, "settings-margin-normal", "正常", s.export_margin == "normal", |s, _| {
                            s.export_margin = "normal".into();
                            s.save_prefs();
                        }))
                        .child(modal_button(t, "settings-margin-narrow", "窄", s.export_margin == "narrow", |s, _| {
                            s.export_margin = "narrow".into();
                            s.save_prefs();
                        }))
                        .child(modal_button(t, "settings-margin-wide", "宽", s.export_margin == "wide", |s, _| {
                            s.export_margin = "wide".into();
                            s.save_prefs();
                        })),
                )
                .child(text("默认导出目录").font(FONT_SMALL).color(t.footer_text))
                .child(
                    text_input(&s.export_default_dir, TextStyle::new(13.2, 400.0).lh(20.0))
                        .key("settings-export-directory")
                        .label("默认导出目录")
                        .placeholder("留空使用系统默认；例如 D:\\Exports 或 ./exports", t.tab_inactive)
                        .w_full()
                        .h(32.0)
                        .px(10.0)
                        .radius(4.0)
                        .fill(t.input_bg)
                        .border(1.0, t.overlay_border)
                        .color(t.code_text)
                        .on_edit(|s: &mut State| &mut s.export_default_dir)
                        .on_input_change(|s: &mut State, _tx: &mut Tx| s.save_prefs()),
                )
                .child(
                    text("相对路径按当前工作区根目录解析（未打开工作区时为文档目录）；支持 ${filename}、${year} 等占位符；目录不存在时自动回退系统默认位置。")
                        .font(FONT_SMALL)
                        .color(t.footer_text)
                        .wrap(),
                )
                .child(settings_radio(
                    t,
                    "settings-export-auto-create",
                    "默认导出目录不存在时自动创建（含多级目录）",
                    s.export_auto_create_dir,
                    |s, _| {
                        s.export_auto_create_dir = !s.export_auto_create_dir;
                        s.save_prefs();
                    },
                ))
                .child(
                    text("导出 HTML/PDF 时本地图片以内嵌 data URI 方式写入；PDF 由本机 Edge/Chrome 无头打印（应用上方纸张与页边距）。导出标题取文档首个 H1，代码块带语法着色；公式保留 TeX 源码、Mermaid 保留围栏代码。")
                        .font(FONT_SMALL)
                        .color(t.footer_text)
                        .wrap()
                        .pt(8.0),
                );
        }
        crate::app::SettingsTab::Image => {
            let preview = s
                .resolved_image_folder()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|e| e);
            content = content
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(text("图像").font(TextStyle::new(20.0, 700.0)).color(t.overlay_text))
                        .child(modal_button(t, "settings-close", "关闭", false, State::dismiss_dialog)),
                )
                .child(text("插入图片时（默认复制行为）").font(FONT_SMALL).color(t.footer_text))
                .child(settings_radio(t, "settings-image-current", "复制图片到当前文件夹（./）", s.image_mode == crate::app::ImageInsertMode::CurrentFolder, |s, _| {
                    s.image_mode = crate::app::ImageInsertMode::CurrentFolder;
                    s.save_prefs();
                }))
                .child(settings_radio(t, "settings-image-assets", "复制图片到 ./assets 文件夹", s.image_mode == crate::app::ImageInsertMode::Assets, |s, _| {
                    s.image_mode = crate::app::ImageInsertMode::Assets;
                    s.save_prefs();
                }))
                .child(settings_radio(t, "settings-image-filename", "复制图片到 ./${filename}.assets 文件夹", s.image_mode == crate::app::ImageInsertMode::FilenameAssets, |s, _| {
                    s.image_mode = crate::app::ImageInsertMode::FilenameAssets;
                    s.save_prefs();
                }))
                .child(settings_radio(t, "settings-image-custom", "复制到指定路径", s.image_mode == crate::app::ImageInsertMode::Custom, |s, _| {
                    s.image_mode = crate::app::ImageInsertMode::Custom;
                    s.save_prefs();
                }))
                .child(
                    text_input(&s.image_custom_folder, TextStyle::new(13.2, 400.0).lh(20.0))
                        .key("settings-image-custom-input")
                        .label("自定义图片保存路径")
                        .placeholder("./assets/${filename}.assets", t.tab_inactive)
                        .w_full()
                        .h(32.0)
                        .px(10.0)
                        .radius(4.0)
                        .fill(t.input_bg)
                        .border(1.0, t.overlay_border)
                        .color(t.code_text)
                        .on_edit(|s: &mut State| &mut s.image_custom_folder)
                        .on_input_change(|s: &mut State, _tx: &mut Tx| {
                            if s.image_mode == crate::app::ImageInsertMode::Custom {
                                s.save_prefs();
                            }
                        }),
                )
                .child(
                    text("支持占位符：${filename}（当前文件名，不含扩展名）、${title}、${year}、${month}、${day}、${date}、${time}。相对路径以 ./ 或 ../ 开头，也可使用绝对路径。选择“复制到指定路径”后使用上方输入。")
                        .font(FONT_SMALL)
                        .color(t.footer_text)
                        .wrap(),
                )
                .child(settings_radio(
                    t,
                    "settings-auto-create-folder",
                    "目标文件夹不存在时自动创建",
                    s.image_auto_create_folder,
                    |s, _| {
                        s.image_auto_create_folder = !s.image_auto_create_folder;
                        s.save_prefs();
                    },
                ))
                .child(settings_radio(
                    t,
                    "settings-auto-escape-image",
                    "插入时自动转义含空格或括号的图片路径（<…>）",
                    s.image_auto_escape,
                    |s, _| {
                        s.image_auto_escape = !s.image_auto_escape;
                        s.save_prefs();
                    },
                ))
                .child(
                    text(format!("当前文档解析后的目标文件夹：{preview}"))
                        .font(FONT_SMALL)
                        .color(t.footer_text)
                        .wrap(),
                )
                .child(el().grow(1.0))
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .child(modal_button(t, "settings-insert-image", "插入图片…", true, |s, tx| {
                            s.close_settings();
                            s.insert_image_dialog(tx);
                        })),
                );
        }
    }
    col()
        .key("settings-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.38))
        .center()
        .paint_order(240)
        .child(
            row()
                .key("settings-dialog")
                .role("dialog")
                .modal_tx(false, State::dismiss_dialog)
                .label("偏好设置")
                .w(720.0)
                .h(520.0)
                .fill(t.overlay_bg)
                .border(1.0, t.overlay_border)
                .radius(8.0)
                .child(nav)
                .child(content),
        )
}

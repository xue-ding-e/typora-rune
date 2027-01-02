use super::*;

fn content_width(window_width: f32, sidebar_open: bool, sidebar_width: f32, name: theme::ThemeName) -> f32 {
    let available = window_width - if sidebar_open { sidebar_width } else { 0.0 };
    let [base, medium, large] = match name {
        theme::ThemeName::GitHub => [860.0, 1024.0, 1200.0],
        theme::ThemeName::Newsprint => [640.0, 914.0, 914.0],
        theme::ThemeName::Pixyll => [914.0, 1100.0, 1200.0],
        theme::ThemeName::Whitey => [960.0, 1100.0, 1100.0],
        _ => [914.0, 1024.0, 1200.0],
    };
    let preferred: f32 = if window_width >= 1800.0 { large }
        else if window_width >= 1400.0 { medium } else { base };
    // The reference width includes 30 points of padding on each side.
    (preferred.min(available) - 60.0).max(1.0)
}

pub(crate) fn editor(s: &State, t: &Theme, window_width: f32) -> El {
    let width = content_width(window_width, s.sidebar_open, s.sidebar_width, t.name);
    let mut area = col()
        .key("editor-area")
        .grow(1.0)
        .h_full()
        .min_w(0.0)
        .min_h(0.0)
        .fill(t.editor_bg);
    if s.show_toolbar { area = area.child(format_toolbar(s, t)); }
    if s.find_bar_open && !s.find_open {
        let available = window_width - if s.sidebar_open { s.sidebar_width } else { 0.0 };
        area = area.child(find_bar(s, t, available));
    }
    match s.view_mode {
        ViewMode::Live if !s.read_only && s.editing_block.is_none()
            && !s.find_bar_open
            && (s.doc().text.text.is_empty() || s.writing_doc == Some(s.doc().id)) =>
        {
            // There is no rendered Markdown block to click on an empty page.
            // Bind directly to the document so autosave and exit see every edit.
            let id = s.doc().id;
            let input = text_input(
                &s.doc().text,
                live_body_style(t, s.editor_font_size, s.editor_line_spacing),
            )
            .key("writing-editor")
            .smart_quotes(s.smart_quotes)
            .smart_dashes(s.smart_dashes)
            .spellcheck(s.spellcheck)
            .on_spellcheck(s.spellcheck, |s: &mut State, on, _| { s.spellcheck = on; s.save_prefs(); })
            .label("空白文档")
            .return_inserts_newline(true)
            .w(width)
            .max_w_full()
            .h_full()
            .pt(36.0)
            .pb(32.0)
            .color(t.text)
            .fill(t.editor_bg)
            .selection_color(t.selection)
            .on_edit(|s: &mut State| &mut s.doc_mut().text)
            .on_input_key(crate::commands::editor_key)
            .on_focus_change(move |s: &mut State, focused, _| {
                if !focused && s.writing_doc == Some(id)
                    && !s.has_blocking_overlay() && !s.find_open && !s.find_bar_open
                {
                    s.writing_doc = None;
                }
            })
            .on_input_change(|s: &mut State, tx: &mut Tx| {
                s.writing_doc = Some(s.doc().id);
                s.record_history_change();
                s.doc_mut().dirty = true;
                tx.set_document_edited(true);
                s.autosave_active_draft();
            });
            area = area.child(row().w_full().grow(1.0).min_h(0.0).justify_center().child(input));
        }
        ViewMode::Live => {
            let kit = Kit::neutral(t.dark);
            let mut content = col().key("write").w(width).max_w_full()
                .pt(if s.typewriter_mode { s.editor_viewport_height.max(72.0) / 2.0 } else { 36.0 })
                .pb(if s.typewriter_mode { s.editor_viewport_height.max(200.0) / 2.0 } else { 100.0 });
            if let Some(active) = s.editing_block {
                // Inline editing: the active top-level block shows its raw
                // Markdown in a focused text field; every other block stays
                // rendered and remains clickable.
                let blocks = s.blocks();
                let images = s.images.clone();
                let mut prev_bottom = 0.0f32;
                for (idx, range) in blocks.iter().enumerate() {
                    let source = s
                        .doc()
                        .text
                        .text
                        .get(range.clone())
                        .unwrap_or("")
                        .to_string();
                    let block_start = range.start;
                    let kind = block_kind(&source);
                    let (top, bottom) = block_margins(kind);
                    if idx > 0 {
                        let gap = prev_bottom.max(top);
                        if gap > 0.0 {
                            content =
                                content.child(el().key(format!("block-gap-{idx}")).w_full().h(gap));
                        }
                    }
                    prev_bottom = bottom;
                    if idx == active {
                        let rich = s.active_block_is_rich();
                        let input = text_input(
                            if rich { &s.block_visual } else { &s.block_edit },
                            if rich { live_body_style(t, s.editor_font_size, s.editor_line_spacing) } else { block_edit_style(t, s.editor_font_size, s.editor_line_spacing) },
                        )
                        .key("block-editor")
                        .smart_quotes(rich && s.smart_quotes)
                        .smart_dashes(rich && s.smart_dashes)
                        .spellcheck(rich && s.spellcheck)
                        .on_spellcheck(s.spellcheck, |s: &mut State, on, _| { s.spellcheck = on; s.save_prefs(); })
                        .label(if rich { "编辑当前段落" } else { "编辑当前 Markdown 块" })
                        .placeholder(if rich { "输入文本…" } else { "输入 Markdown…" }, t.tab_inactive)
                        .return_inserts_newline(true)
                        .w_full()
                        .min_h(if rich { live_body_style(t, s.editor_font_size, s.editor_line_spacing).line_px() } else { 80.0 })
                        .padding(if rich { 0.0 } else { 14.0 })
                        .radius(if rich { 0.0 } else { 4.0 })
                        .fill(if rich { t.editor_bg } else { t.input_bg })
                        .border(if rich { 0.0 } else { 1.0 }, t.file_active_border)
                        .selection_color(t.selection)
                        .color(if rich { t.text } else { t.code_text })
                        .on_edit(move |s: &mut State| {
                            if rich { &mut s.block_visual } else { &mut s.block_edit }
                        })
                        // Keep application formatting semantics ahead of generic
                        // TextEdit bindings in both visual and raw block editors.
                        .on_input_key(crate::commands::editor_key)
                        .on_input_selection(|s: &mut State, _| s.request_typewriter_center())
                        .on_submit(|s: &mut State, tx: &mut Tx| s.finish_block(tx))
                        .on_input_change(move |s: &mut State, tx: &mut Tx| {
                            s.record_history_change();
                            s.autosave_active_draft();
                            tx.set_document_edited(true);
                            if !s.status.starts_with("正在编辑") {
                                s.status = if rich {
                                    "正在编辑当前段落 · Ctrl+B/I/U 可直接格式化 · Ctrl+Enter 完成 · Esc 退出编辑"
                                } else {
                                    "正在编辑当前 Markdown 块 · Ctrl+Enter 完成 · Esc 退出编辑"
                                }.into();
                            }
                        });
                        let input = if rich { rune::auto_grow(input, 1, 4096) } else { input };
                        content = content
                            .child(col().key(format!("block-wrap-{idx}")).w_full().child(input));
                    } else {
                        let block_images = images.clone();
                        let highlight_spans = syntax_highlights(&source, s.markdown_highlight, block_start == 0);
                        let block_md = Markdown::new(source)
                            .wrap_code(s.wrap_code)
                            .dialect(s.markdown_dialect())
                            .input_transform(crate::markdown::extensions::transform_with_highlight(&s.doc().text.text, block_start == 0, s.markdown_highlight))
                            .highlights(highlight_spans)
                            .key(format!("block-md-{idx}"))
                            .style(markdown_style(t, s.editor_font_size, s.editor_line_spacing))
                            .quote_frame(alert_quote_frame)
                            .images(move |src: &str| block_images.get(src).cloned())
                            .selectable(true)
                            .on_link_tx(|s: &mut State, url: &str, tx: &mut Tx| s.follow_document_link(url, tx))
                            .on_task_tx(
                                move |s: &mut State,
                                      key: &str,
                                      offset: usize,
                                      checked: bool,
                                      _tx: &mut Tx| {
                                    s.toggle_task(block_start.saturating_add(offset), checked);
                                    let _ = key;
                                },
                            )
                            .build(&kit);
                        let block = col()
                            .key(format!("block-{idx}"))
                            .role("button")
                            .label(format!("编辑第 {} 个 Markdown 块", idx + 1))
                            .w_full()
                            .cursor(Cursor::Text)
                            .on_press(move |s: &mut State, tx: &mut Tx| s.start_block(idx, tx))
                            .opacity(if s.focus_mode { 0.25 } else { 1.0 })
                            .child(block_md);
                        content = content.child(block);
                    }
                }
            } else {
                let style = markdown_style(t, s.editor_font_size, s.editor_line_spacing);
                let body = s.doc().text.text.clone();
                let images = s.images.clone();
                let mut heading_keys: Vec<(usize, String)> = s
                    .outline()
                    .into_iter()
                    .enumerate()
                    .map(|(idx, entry)| (entry.offset, format!("heading-{idx}")))
                    .collect();
                for (idx, range) in s.blocks().iter().enumerate() {
                    if !heading_keys.iter().any(|(offset, _)| *offset == range.start) {
                        heading_keys.push((range.start, format!("edit-block-{idx}")));
                    }
                }
                let matches = s.find_matches();
                let current = if matches.is_empty() {
                    0
                } else {
                    s.find_index.min(matches.len() - 1)
                };
                let mut highlights: Vec<(Vec<std::ops::Range<usize>>, Highlight)> = matches
                    .into_iter()
                    .enumerate()
                    .map(|(idx, ranges)| {
                        let highlight = if idx == current {
                            Highlight::current().key(format!("find-match-{idx}"))
                        } else {
                            Highlight::new().key(format!("find-match-{idx}"))
                        };
                        (ranges, highlight)
                    })
                    .collect();
                highlights.extend(syntax_highlights(&body, s.markdown_highlight, true));
                let markdown = Markdown::new(body.clone())
                    .wrap_code(s.wrap_code)
                    .dialect(s.markdown_dialect())
                    .input_transform(crate::markdown::extensions::transform_with_highlight(&body, true, s.markdown_highlight))
                    .key("typora-markdown")
                    .style(style)
                    .quote_frame(alert_quote_frame)
                    .block_keys(heading_keys)
                    .highlights(highlights)
                    .images(move |src: &str| images.get(src).cloned())
                    .selectable(true)
                    .on_link_tx(|s: &mut State, url: &str, tx: &mut Tx| s.follow_document_link(url, tx))
                    .on_task_tx(
                        |s: &mut State, key: &str, offset: usize, checked: bool, _tx: &mut Tx| {
                            s.toggle_task_from_source(key, offset, checked);
                        },
                    );
                let markdown = if s.read_only { markdown.tasks_read_only() } else { markdown };
                let markdown = markdown.build(&kit)
                    .on_selection_change(|s: &mut State, change, _| s.observe_preview_selection(change));
                content = content
                    .on_press(|s: &mut State, tx: &mut Tx| {
                        if !s.read_only && let Some(press) = tx.press_point() {
                            s.enter_live_edit_at(press.window_x, press.window_y, tx);
                        }
                    })
                    .child(markdown);
            }
            let scroller = col()
                .key("live-scroll")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .on_layout(|s: &mut State, [_, _, _, h]| { s.editor_viewport_height = h; })
                .on_scroll_offset_state(|s: &mut State, pos, _tx: &mut Tx| {
                    s.scroll_y = pos.offset[1];
                    s.spy_follow_scroll = matches!(
                        pos.source,
                        rune::ScrollSource::Direct
                            | rune::ScrollSource::Momentum
                            | rune::ScrollSource::EdgeReturn
                    );
                })
                .child(row().w_full().justify_center().child(content));
            area = area.child(scroller);
        }
        ViewMode::Source => {
            let source = text_input(
                &s.doc().text,
                source_style(t, s.editor_font_size, s.editor_line_spacing),
            )
            .key("source-editor")
            .read_only(s.read_only)
            .label("Markdown 源码")
            .placeholder("在这里输入 Markdown…", t.tab_inactive)
            .return_inserts_newline(true)
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .padding(36.0)
            .fill(t.editor_bg)
            .color(t.text)
            .selection_color(t.selection)
            .on_edit(|s: &mut State| &mut s.doc_mut().text)
            .on_input_key(crate::commands::editor_key)
            .on_input_change(|s: &mut State, tx: &mut Tx| {
                s.record_history_change();
                s.doc_mut().dirty = true;
                s.sync_title(tx);
                tx.set_document_edited(true);
                s.autosave_active_draft();
            });
            area = area.child(row().w_full().grow(1.0).min_h(0.0).child(source));
        }
    }
    if s.show_status_bar {
        area = area.child(editor_footer(s, t));
    }
    area
}

/// Keep the same body typography when the user moves between preview and the
/// active editable paragraph. Raw source/code keeps its separate monospace style.
pub(crate) fn live_body_style(t: &Theme, size: f32, spacing: f32) -> TextStyle {
    let (size, line) = match t.name {
        theme::ThemeName::Night | theme::ThemeName::Ink => (size, 1.625),
        theme::ThemeName::GitHub | theme::ThemeName::Pearl => (size, 1.6),
        theme::ThemeName::Pixyll => (size * 1.125, 1.5 / 1.125),
        theme::ThemeName::Whitey => (size * 19.0 / 16.0, 1.53),
        theme::ThemeName::Reed => (size + 2.0, 1.5),
        _ => (size, 1.5),
    };
    TextStyle::new(size, 400.0).lh(size * line * spacing).family(t.body_font.family(t.name))
}

pub(crate) fn source_style(t: &Theme, editor_size: f32, spacing: f32) -> TextStyle {
    let _ = t;
    let size = (editor_size - 1.0).clamp(11.0, 23.0);
    TextStyle::new(size, 400.0).lh(size * 1.65 * spacing).mono()
}

pub(crate) fn block_edit_style(t: &Theme, editor_size: f32, spacing: f32) -> TextStyle {
    let _ = t;
    let size = (editor_size - 1.0).clamp(11.0, 23.0);
    TextStyle::new(size, 400.0).lh(size * 1.72 * spacing).mono()
}

// ───────────────────────────── find bar ─────────────────────────────

pub(crate) fn find_input_style(_t: &Theme) -> TextStyle {
    TextStyle::new(13.6, 400.0).lh(20.0)
}

pub(crate) fn find_button<F>(
    t: &Theme,
    key: &str,
    accessible: &str,
    caption: &str,
    active: bool,
    action: F,
) -> El
where
    F: Fn(&mut State, &mut Tx) + 'static,
{
    row()
        .key(key)
        .role("button")
        .label(accessible.to_string())
        .h(27.0)
        .min_w(28.0)
        .px(6.0)
        .preserve_focus_on_press(true)
        .items_center()
        .justify_center()
        .radius(4.0)
        .cursor(Cursor::Pointer)
        .fill(if active {
            t.file_hover_bg
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(t.overlay_hover)
        .child(
            text(caption.to_string())
                .font(TextStyle::new(13.2, if active { 700.0 } else { 500.0 }))
                .color(if active { t.tab_active } else { t.footer_text }),
        )
        .on_press(action)
}

pub(crate) fn find_bar(s: &State, t: &Theme, available: f32) -> El {
    let matches = s.find_matches();
    let count = matches.len();
    let current = if count == 0 {
        0
    } else {
        s.find_index.min(count - 1) + 1
    };
    let counter = if s.find_query.text.is_empty() {
        String::new()
    } else if count == 0 {
        "无匹配".into()
    } else {
        format!("{current}/{count}")
    };
    // At the minimum window width a fully extended sidebar leaves only
    // 440 points. Give replace its own row instead of clipping its buttons.
    let stacked = s.replace_open && available < 960.0;
    let controls = || row().w_full().h(40.0).px(10.0).gap(4.0).items_center();
    let mut panel = col()
        .key("find-bar")
        .on_escape(State::dismiss_sidebar_find)
        .w_full()
        .py(2.0)
        .fill(t.overlay_bg)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.overlay_border);
    let close = || find_button(t, "find-close", "关闭查找", "×", false, State::dismiss_sidebar_find);
    let mut bar = controls()
        .child(text("查找").font(FONT_SMALL).color(t.footer_text))
        .child(
            text_input(&s.find_query, find_input_style(t))
                .key("find-input")
                .label("查找内容")
                .placeholder("查找…", t.tab_inactive)
                .grow(1.0).min_w(80.0).max_w(320.0)
                .h(28.0)
                .px(10.0)
                .radius(4.0)
                .fill(t.input_bg)
                .border(1.0, t.overlay_border)
                .color(t.code_text)
                .on_edit(|s: &mut State| &mut s.find_query)
                .on_focus_change(|s: &mut State, focused, _| {
                    if focused { s.last_find_was_replace = false; }
                })
                .on_input_key(State::find_input_key)
                .on_input_change(|s: &mut State, _tx: &mut Tx| s.find_query_changed())
                .on_submit(|s: &mut State, tx: &mut Tx| s.next_match(true, tx)),
        )
        .child(
            text(counter)
                .font(FONT_SMALL)
                .color(t.footer_text)
                .w(48.0)
                .align(Align::End),
        )
        .child(find_button(
            t,
            "find-case",
            "区分大小写",
            "Aa",
            s.find_case_sensitive,
            |s: &mut State, _tx: &mut Tx| s.toggle_find_case(),
        ))
        .child(find_button(t, "find-whole-word", "全词匹配", "Ab", s.find_whole_word, |s, _| s.toggle_find_whole_word()))
        .child(find_button(t, "find-regex", "正则表达式", ".*", s.find_regex, |s, _| s.toggle_find_regex()))
        .child(find_button(
            t,
            "find-prev",
            "上一处匹配",
            "‹",
            false,
            |s: &mut State, tx: &mut Tx| s.next_match(false, tx),
        ))
        .child(find_button(
            t,
            "find-next",
            "下一处匹配",
            "›",
            false,
            |s: &mut State, tx: &mut Tx| s.next_match(true, tx),
        ));
    if s.replace_open {
        if stacked {
            panel = panel.child(bar.child(close()));
            bar = controls().child(text("替换").font(FONT_SMALL).color(t.footer_text));
        } else {
            bar = bar.child(el().w(1.0).h(20.0).mx(3.0).fill(t.overlay_border));
        }
        bar = bar
            .child(
                text_input(&s.replace_query, find_input_style(t))
                    .key("replace-input")
                    .label("替换为")
                    .placeholder("替换为…", t.tab_inactive)
                    .grow(1.0).min_w(80.0).max_w(if stacked { 320.0 } else { 250.0 })
                    .h(28.0)
                    .px(10.0)
                    .radius(4.0)
                    .fill(t.input_bg)
                    .border(1.0, t.overlay_border)
                    .color(t.code_text)
                    .on_edit(|s: &mut State| &mut s.replace_query)
                    .on_focus_change(|s: &mut State, focused, _| {
                        if focused { s.last_find_was_replace = true; }
                    })
                    .on_submit(|s: &mut State, tx: &mut Tx| s.replace_current(tx)),
            )
            .child(find_button(
                t,
                "replace-one",
                "替换当前匹配",
                "替换",
                false,
                |s: &mut State, tx: &mut Tx| s.replace_current(tx),
            ))
            .child(find_button(
                t,
                "replace-all",
                "全部替换",
                "全部替换",
                false,
                |s: &mut State, tx: &mut Tx| {
                    s.replace_all(tx);
                },
            ));
    }
    if !stacked { bar = bar.child(close()); }
    panel.child(bar)
}

pub(crate) fn editor_footer(s: &State, t: &Theme) -> El {
    let active_source = s.view_mode == ViewMode::Source;
    let sidebar_button = row()
        .key("footer-sidebar")
        .role("button")
        .label("切换侧边栏")
        .h_full()
        .w(22.0)
        .justify_center()
        .items_center()
        .cursor(Cursor::Pointer)
        .hover_fill(t.file_hover_bg)
        .child(
            text("‹")
                .font(TextStyle::new(17.0, 500.0))
                .color(t.footer_text),
        )
        .on_press(|s: &mut State| s.toggle_sidebar());
    let source_button = row()
        .key("footer-source")
        .role("button")
        .label("切换源码模式")
        .preserve_focus_on_press(true)
        .h_full()
        .w(34.0)
        .justify_center()
        .items_center()
        .cursor(Cursor::Pointer)
        .fill(if active_source {
            t.file_hover_bg
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(t.file_hover_bg)
        .child(
            text("</>")
                .font(TextStyle::new(12.0, 400.0).mono())
                .color(if active_source {
                    t.tab_active
                } else {
                    t.footer_text
                }),
        )
        .on_press(State::toggle_source);
    let mut left = row()
        .items_center()
        .gap(2.0)
        .child(sidebar_button)
        .child(source_button);
    if !s.status.is_empty() {
        left = left.child(
            text(s.status.clone())
                .font(FONT_STATUS)
                .color(t.footer_text)
                .ml(12.0)
                .min_w(0.0)
                .truncate(),
        );
    }
    row()
        .key("editor-footer")
        .w_full()
        .h(FOOTER_H)
        .pr(34.0)
        .items_center()
        .justify_between()
        .child(left)
        .child(
            row().key("footer-word-count").role("button").label("字数统计")
                .h_full().px(8.0).items_center().cursor(Cursor::Pointer)
                .hover_fill(t.file_hover_bg).preserve_focus_on_press(true)
                .child(text(format!("{} 词", word_count(&s.current_markdown())))
                    .font(FONT_STATUS).color(t.footer_text))
                .on_press(State::open_word_count),
        )
}

/// An optional compact real formatting toolbar; all buttons share keyboard
/// and menu actions so read-only, history and formatting remain consistent.
fn format_toolbar(s: &State, t: &Theme) -> El {
    let mut bar = row().key("format-toolbar").w_full().h(34.0).px(12.0).gap(6.0)
        .items_center().fill(t.menu_bg);
    for (key, label, action) in [
        ("toolbar-bold", "加粗", FormatAction::Bold),
        ("toolbar-italic", "斜体", FormatAction::Italic),
        ("toolbar-underline", "下划线", FormatAction::Underline),
        ("toolbar-heading", "标题", FormatAction::Heading(1)),
        ("toolbar-list", "无序列表", FormatAction::BulletList),
        ("toolbar-table", "表格", FormatAction::Table),
        ("toolbar-link", "链接", FormatAction::Link),
    ] {
        let button = row().key(key).role("button").label(label).h(28.0).px(9.0)
            .items_center().radius(3.0).hover_fill(t.menu_hover)
            .child(text(label).font(FONT_MENU).color(if s.read_only { t.menu_disabled } else { t.menu_text }));
        bar = bar.child(if s.read_only { button } else { button.on_press(move |s: &mut State, tx: &mut Tx| { s.apply_format(action, tx); }) });
    }
    bar
}

/// Apply the alert treatment to semantic quote bodies. Plain quotes retain
/// Rune's usual theme and layout.
fn alert_quote_frame(quote: El, frame: &rune_kit::markdown::QuoteFrame<'_>) -> El {
    let first = frame.text.lines().next().unwrap_or("").trim();
    let colors = [
        ("NOTE", 0x0969da), ("TIP", 0x1a7f37), ("IMPORTANT", 0x8250df),
        ("WARNING", 0x9a6700), ("CAUTION", 0xcf222e),
    ];
    if let Some((_, rgb)) = colors.iter().find(|(label, _)| first == *label) {
        let color = Color::srgb(*rgb);
        row().w_full().gap(8.0).child(el().w(3.0).h_full().fill(color)).child(quote.grow(1.0).min_w(0.0))
    } else { quote }
}

fn syntax_highlights(source: &str, enabled: bool, allow_front_matter: bool) -> Vec<(Vec<std::ops::Range<usize>>, Highlight)> {
    if !enabled { return Vec::new(); }
    let front_end = if allow_front_matter { crate::markdown::extensions::front_matter_range(source).map_or(0, |r| r.end) } else { 0 };
    crate::markdown::highlight::spans(&source[front_end..]).into_iter().map(|span| {
        (vec![span.body.start+front_end..span.body.end+front_end], Highlight::new().key(format!("syntax-highlight-{}", span.body.start+front_end)).bg(Color::srgb(0xffe66b)).fg(Color::srgb(0x202020)).radius(0.0).pad(0.0))
    }).collect()
}

use super::*;

pub(crate) fn modal_button<F>(t: &Theme, key: &str, label: &str, primary: bool, action: F) -> El
where
    F: Fn(&mut State, &mut Tx) + 'static,
{
    row()
        .key(key)
        .role("button")
        .focusable(true)
        .label(label.to_string())
        .px(16.0)
        .h(30.0)
        .items_center()
        .justify_center()
        .radius(4.0)
        .cursor(Cursor::Pointer)
        .fill(if primary {
            t.file_active_border
        } else {
            t.overlay_hover
        })
        .hover_fill(if primary {
            t.file_active_border.alpha(0.88)
        } else {
            t.overlay_border
        })
        .child(
            text(label.to_string())
                .font(FONT_OVERLAY)
                .color(if primary {
                    Color::WHITE
                } else {
                    t.overlay_text
                }),
        )
        .on_press(action)
}

pub(crate) fn emoji_overlay(s: &State, t: &Theme) -> El {
    use crate::app::{emoji_entries, EMOJI_GROUPS, EMOJI_PAGE_SIZE};
    let group = EMOJI_GROUPS[s.emoji_group.min(EMOJI_GROUPS.len() - 1)];
    let entries = emoji_entries(group, &s.emoji_query.text);
    let pages = entries.len().div_ceil(EMOJI_PAGE_SIZE).max(1);
    let page = s.emoji_page.min(pages - 1);
    let start = page * EMOJI_PAGE_SIZE;
    let mut grid = col().gap(4.0).w_full();
    for (i, chunk) in entries[start..(start + EMOJI_PAGE_SIZE).min(entries.len())].chunks(12).enumerate() {
        let mut line = row().gap(4.0).w_full();
        for (j, &(glyph, name)) in chunk.iter().enumerate() {
            line = line.child(row().key(format!("emoji-{}", start + i * 12 + j)).role("button").label(format!("{glyph} {name}"))
                .size(38.0, 38.0).center().radius(4.0).hover_fill(t.overlay_hover).cursor(Cursor::Pointer)
                .child(text(glyph).font(TextStyle::new(20.0, 400.0)).color(t.overlay_text))
                .on_press(move |s: &mut State, tx: &mut Tx| s.insert_emoji(glyph, tx)));
        }
        grid = grid.child(line);
    }
    let mut categories = row().w_full().gap(4.0);
    for (idx, name) in EMOJI_GROUPS.iter().enumerate() {
        categories = categories.child(row().key(format!("emoji-group-{idx}")).role("button").label(*name)
            .grow(1.0).h(30.0).center().radius(4.0).fill(if idx == s.emoji_group { t.overlay_hover } else { Color::TRANSPARENT })
            .hover_fill(t.overlay_hover).cursor(Cursor::Pointer).child(text(*name).font(FONT_SMALL).color(t.overlay_text))
            .on_press(move |s: &mut State| { s.emoji_group = idx; s.emoji_query = rune::TextEdit::new(""); s.emoji_page = 0; }));
    }
    let mut card = col().key("emoji-dialog").role("dialog")
        .modal_tx(true, State::dismiss_dialog).label("表情与符号")
        .w(540.0).padding(20.0).gap(10.0).fill(t.overlay_bg).border(1.0, t.overlay_border).radius(8.0)
        .child(text("表情与符号").font(TextStyle::new(20.0, 700.0)).color(t.overlay_text))
        .child(text_input(&s.emoji_query, find_input_style(t)).key("emoji-search").label("搜索表情名称")
            .placeholder("搜索英文名称、表情或中文分类", t.tab_inactive).w_full().h(36.0).px(10.0).color(t.code_text).fill(t.input_bg).border(1.0, t.overlay_border).radius(4.0)
            .on_edit(|s: &mut State| &mut s.emoji_query).on_input_change(|s: &mut State, _| s.emoji_page = 0))
        .child(categories).child(grid);
    if entries.is_empty() { card = card.child(text("没有匹配的表情").font(FONT_SMALL).color(t.footer_text)); }
    let mut footer = row().w_full().items_center().justify_between().gap(6.0).child(text(format!("{} / {} · {} 项", page + 1, pages, entries.len())).font(FONT_SMALL).color(t.footer_text));
    if page > 0 { footer = footer.child(modal_button(t, "emoji-prev", "上一页", false, |s, _| s.emoji_page -= 1)); }
    if page + 1 < pages { footer = footer.child(modal_button(t, "emoji-next", "下一页", false, |s, _| s.emoji_page += 1)); }
    footer = footer.child(modal_button(t, "emoji-close", "关闭", false, State::close_emoji_picker));
    col().key("emoji-backdrop").absolute(0.0, 0.0).w_full().h_full().hit().on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {}).fill(Color::BLACK.alpha(0.35)).center().paint_order(250).child(card.child(footer))
}

pub(crate) fn rich_link_overlay(s: &State, t: &Theme) -> El {
    let Some(dialog) = s.link_dialog.as_ref() else { return col(); };
    let mut card = col().key("link-dialog").role("dialog")
        .modal_tx(false, State::dismiss_dialog).label("超链接")
        .w(440.0).padding(24.0).gap(12.0).fill(t.overlay_bg).border(1.0, t.overlay_border).radius(8.0)
        .child(text("超链接").font(TextStyle::new(20.0, 700.0)).color(t.overlay_text))
        .child(text_input(&dialog.url, find_input_style(t)).key("link-url").label("链接地址")
            .w_full().h(36.0).px(10.0).color(t.code_text).fill(t.input_bg).border(1.0, t.overlay_border).radius(4.0)
            .on_edit(|s: &mut State| &mut s.link_dialog.as_mut().unwrap().url)
            .on_submit(|s: &mut State, tx: &mut Tx| s.confirm_rich_link(tx)));
    if let Some(error) = &dialog.error { card = card.child(text(error.clone()).key("link-validation-error").font(FONT_SMALL).color(Color::srgb(0xFF7B72)).wrap()); }
    card = card.child(row().key("link-actions").w_full().justify_end().gap(8.0)
        .child(modal_button(t, "link-cancel", "取消", false, State::cancel_rich_link))
        .child(modal_button(t, "link-confirm", "确定", true, State::confirm_rich_link)));
    col().key("link-backdrop").absolute(0.0, 0.0).w_full().h_full().hit()
        .on_wheel(|_: &mut State, _, _| true).on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.35)).center().paint_order(250).child(card)
}

pub(crate) fn rename_overlay(s: &State, t: &Theme) -> El {
    let Some(dialog) = s.rename_dialog.as_ref() else {
        return col();
    };
    let mut card = col()
        .key("rename-dialog")
        .role("dialog")
        .modal_tx(false, State::dismiss_dialog)
        .label("重命名文件")
        .w(440.0)
        .padding(24.0)
        .gap(10.0)
        .fill(t.overlay_bg)
        .border(1.0, t.overlay_border)
        .radius(8.0)
        .child(
            text("重命名文件")
                .font(TextStyle::new(20.0, 700.0))
                .color(t.overlay_text),
        )
        .child(
            text("输入新的文件名（包含扩展名，例如 notes.md）")
                .font(FONT_SMALL)
                .color(t.footer_text),
        )
        .child(
            text_input(&dialog.name, find_input_style(t))
                .key("rename-input")
                .label("新文件名")
                .placeholder("文件名.md", t.tab_inactive)
                .w_full()
                .h(34.0)
                .px(10.0)
                .radius(4.0)
                .fill(t.input_bg)
                .border(1.0, t.overlay_border)
                .color(t.code_text)
                .on_edit(|s: &mut State| &mut s.rename_dialog.as_mut().unwrap().name)
                .on_submit(|s: &mut State, tx: &mut Tx| s.confirm_rename(tx)),
        );
    if let Some(error) = &dialog.error {
        card = card.child(
            text(error.clone())
                .font(FONT_SMALL)
                .color(Color::srgb(0xFF7B72))
                .wrap(),
        );
    }
    card = card.child(
        row()
            .w_full()
            .justify_end()
            .gap(8.0)
            .pt(4.0)
            .child(modal_button(t, "rename-cancel", "取消", false, State::dismiss_dialog))
            .child(modal_button(
                t,
                "rename-confirm",
                "确定",
                true,
                |s, tx| s.confirm_rename(tx),
            )),
    );
    col()
        .key("rename-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.35))
        .center()
        .paint_order(210)
        .child(card)
}

pub(crate) fn delete_overlay(s: &State, t: &Theme) -> El {
    let Some(doc_id) = s.delete_confirm else {
        return col();
    };
    let title = s
        .docs
        .iter()
        .find(|d| d.id == doc_id)
        .map(|d| d.title.clone())
        .unwrap_or_else(|| "该文件".into());
    col()
        .key("delete-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.35))
        .center()
        .paint_order(210)
        .child(
            col()
                .key("delete-dialog")
                .role("dialog")
                .modal_tx(false, State::dismiss_dialog)
                .label("删除文件确认")
                .w(440.0)
                .padding(24.0)
                .gap(12.0)
                .fill(t.overlay_bg)
                .border(1.0, t.overlay_border)
                .radius(8.0)
                .child(
                    text("删除文件")
                        .font(TextStyle::new(20.0, 700.0))
                        .color(t.overlay_text),
                )
                .child(
                    text(format!(
                        "确定要删除“{title}”吗？\n文件将从磁盘移除，且无法撤销。"
                    ))
                    .font(TextStyle::new(14.0, 400.0).lh(22.0))
                    .color(t.overlay_text)
                    .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .pt(4.0)
                        .child(modal_button(t, "delete-cancel", "取消", false, State::dismiss_dialog))
                        .child(modal_button(
                            t,
                            "delete-confirm",
                            "删除",
                            true,
                            |s, tx| s.confirm_delete(tx),
                        )),
                ),
        )
}

pub(crate) fn image_create_overlay(s: &State, t: &Theme) -> El {
    let preview = s
        .resolved_image_folder()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|e| e);
    col()
        .key("image-create-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.35))
        .center()
        .paint_order(210)
        .child(
            col()
                .key("image-create-dialog")
                .role("dialog")
                .modal_tx(false, State::dismiss_dialog)
                .label("创建图片目录确认")
                .w(470.0)
                .padding(24.0)
                .gap(12.0)
                .fill(t.overlay_bg)
                .border(1.0, t.overlay_border)
                .radius(8.0)
                .child(
                    text("创建目录并继续")
                        .font(TextStyle::new(20.0, 700.0))
                        .color(t.overlay_text),
                )
                .child(
                    text(format!(
                        "目标图片文件夹不存在：\n{preview}\n\n是否创建该目录并继续插入图片？"
                    ))
                    .font(TextStyle::new(14.0, 400.0).lh(22.0))
                    .color(t.overlay_text)
                    .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .pt(4.0)
                        .child(modal_button(
                            t,
                            "image-create-cancel",
                            "取消",
                            false,
                            State::dismiss_dialog,
                        ))
                        .child(modal_button(
                            t,
                            "image-create-confirm",
                            "创建目录并继续",
                            true,
                            |s, tx| s.confirm_image_create(tx),
                        )),
                ),
        )
}

pub(crate) fn revert_overlay(t: &Theme) -> El {
    col().key("revert-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.35))
        .center()
        .paint_order(210)
        .child(
            col()
                .key("revert-dialog")
                .role("dialog")
                .modal_tx(false, State::dismiss_dialog)
                .label("恢复文档确认")
                .w(450.0)
                .padding(24.0)
                .gap(12.0)
                .fill(t.overlay_bg)
                .border(1.0, t.overlay_border)
                .radius(8.0)
                .child(
                    text("恢复到已保存版本")
                        .font(TextStyle::new(20.0, 700.0))
                        .color(t.overlay_text),
                )
                .child(
                    text("将放弃当前未保存的修改，并重新从磁盘读取该文档的最新内容。此操作无法撤销。")
                        .font(TextStyle::new(14.0, 400.0).lh(22.0))
                        .color(t.overlay_text)
                        .wrap(),
                )
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .pt(4.0)
                        .child(modal_button(t, "revert-cancel", "取消", false, State::dismiss_dialog))
                        .child(modal_button(t, "revert-confirm", "恢复", true, |s, tx| {
                            s.confirm_revert(tx)
                        })),
                ),
        )
}

pub(crate) fn close_overlay(s: &State, t: &Theme) -> El {
    use crate::app::PendingAction;
    let Some(confirm) = &s.close_confirm else { return col() };
    let Some(doc) = s.docs.iter().find(|doc| doc.id == confirm.doc_id) else { return col() };
    let (heading, save, discard) = match confirm.action {
        PendingAction::Exit(_) => ("退出 Typora Rune", "保存并退出", "不保存退出"),
        PendingAction::CloseDocument => ("关闭文档", "保存并关闭", "不保存"),
        _ => ("切换工作区或文档", "保存并继续", "不保存"),
    };
    let save = if doc.path.is_none() { "另存为…" } else { save };
    let mut message = format!("“{}”有未保存的修改。是否保存？", doc.title);
    if let Some(error) = &confirm.error {
        message.push_str(&format!("\n{error}"));
    }
    let buttons = row()
        .w_full()
        .justify_end()
        .gap(8.0)
        .pt(4.0)
        .child(modal_button(t, "close-cancel", "取消", false, State::cancel_close))
        .child(modal_button(t, "close-discard", discard, false, State::discard_and_close))
        .child(modal_button(t, "close-save", save, true, State::save_and_close));
    col()
        .key("close-document-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.35))
        .center()
        .paint_order(250)
        .child(
            col()
                .key("close-document-dialog")
                .role("dialog")
                .modal_tx(false, State::dismiss_dialog)
                .label(heading)
                .w(470.0)
                .padding(24.0)
                .gap(12.0)
                .fill(t.overlay_bg)
                .border(1.0, t.overlay_border)
                .radius(8.0)
                .child(text(heading).font(TextStyle::new(20.0, 700.0)).color(t.overlay_text))
                .child(
                    text(message)
                        .font(TextStyle::new(14.0, 400.0).lh(22.0))
                        .color(t.overlay_text)
                        .wrap(),
                )
                .child(buttons),
        )
}

/// Format a filesystem timestamp as UTC `YYYY-MM-DD HH:MM:SS` without extra crates.
pub(crate) fn format_utc_time(time: std::time::SystemTime) -> String {
    let seconds = time
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let days = seconds.div_euclid(86_400);
    let rem = seconds.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let mut year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    if month <= 2 {
        year += 1;
    }
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

pub(crate) fn properties_overlay(s: &State, t: &Theme) -> El {
    let Some(doc_id) = s.properties_doc else {
        return col();
    };
    let Some(doc) = s.docs.iter().find(|d| d.id == doc_id) else {
        return col();
    };
    let path = doc
        .path
        .as_ref()
        .map(|p| p.canonicalize().unwrap_or_else(|_| p.clone()));
    let path_text = path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "尚未保存到磁盘".into());
    let size_text = path
        .as_ref()
        .and_then(|p| std::fs::metadata(p).ok())
        .map(|m| format!("{} 字节（{:.1} KB）", m.len(), m.len() as f64 / 1024.0))
        .unwrap_or_else(|| "—".into());
    let modified_text = path
        .as_ref()
        .and_then(|p| std::fs::metadata(p).ok())
        .and_then(|m| m.modified().ok())
        .map(format_utc_time)
        .unwrap_or_else(|| "—".into());
    let row_item = |label: &str, value: String| {
        row()
            .w_full()
            .gap(12.0)
            .items_start()
            .child(
                text(label.to_string())
                    .font(FONT_SMALL)
                    .color(t.footer_text)
                    .w(76.0),
            )
            .child(
                text(value)
                    .font(TextStyle::new(13.2, 400.0).lh(20.0))
                    .color(t.overlay_text)
                    .grow(1.0)
                    .wrap(),
            )
    };
    col()
        .key("properties-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.35))
        .center()
        .paint_order(210)
        .child(
            col()
                .key("properties-dialog")
                .role("dialog")
                .modal_tx(true, State::dismiss_dialog)
                .label("文件属性")
                .w(540.0)
                .padding(24.0)
                .gap(10.0)
                .fill(t.overlay_bg)
                .border(1.0, t.overlay_border)
                .radius(8.0)
                .child(
                    text("属性")
                        .font(TextStyle::new(20.0, 700.0))
                        .color(t.overlay_text),
                )
                .child(row_item("文件名", doc.title.clone()))
                .child(row_item("位置", path_text))
                .child(row_item("类型", "Markdown 文档".into()))
                .child(row_item("大小", size_text))
                .child(row_item("修改时间", modified_text))
                .child(row_item(
                    "字数",
                    format!("{} 词", word_count(&doc.text.text)),
                ))
                .child(
                    row()
                        .w_full()
                        .justify_end()
                        .gap(8.0)
                        .pt(4.0)
                        .child(modal_button(
                            t,
                            "properties-close",
                            "关闭",
                            true,
                            State::dismiss_dialog,
                        )),
                ),
        )
}

pub(crate) fn workspace_search_overlay(s: &State, t: &Theme, width: f32, height: f32) -> El {
    let hits = s.workspace_search_hits();
    let query = s.workspace_search_query.text.trim();
    let summary = if query.is_empty() {
        "输入关键词，搜索当前工作区内的所有 Markdown 文件".to_string()
    } else if let Err(err) = s.workspace_search_pattern() {
        format!("无效正则表达式：{err}")
    } else if hits.is_empty() {
        format!("没有找到“{query}”")
    } else {
        let mut docs: Vec<usize> = hits.iter().map(|h| h.doc_index).collect();
        docs.sort_unstable();
        docs.dedup();
        format!("共 {} 处匹配，分布在 {} 个文档中", hits.len(), docs.len())
    };
    let panel_w = (width - 120.0).clamp(460.0, 780.0);
    let panel_h = (height - 130.0).clamp(300.0, 590.0);
    let mut results = col()
        .key("workspace-results")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(3.0)
        .scroll(ScrollSpec::default());
    if query.is_empty() {
        results = results.child(
            text("尝试搜索：工作区、公式、任务、流程……")
                .font(FONT_SMALL)
                .color(t.footer_text)
                .pt(12.0)
                .pl(4.0),
        );
    } else if hits.is_empty() {
        results = results.child(
            text("换个关键词试试；搜索逐行匹配源文档。")
                .font(FONT_SMALL)
                .color(t.footer_text)
                .pt(12.0)
                .pl(4.0),
        );
    } else {
        for (idx, hit) in hits.iter().enumerate() {
            let doc_index = hit.doc_index;
            let title = hit.doc_title.clone();
            let line_no = hit.line;
            let preview = hit.preview.clone();
            results = results.child(
                row()
                    .key(format!("search-hit-{idx}"))
                    .role("button")
                    .label(format!("打开 {title} 第 {line_no} 行"))
                    .w_full()
                    .px(12.0)
                    .py(7.0)
                    .gap(10.0)
                    .items_center()
                    .radius(4.0)
                    .cursor(Cursor::Pointer)
                    .hit()
                    .fill(if idx == s.result_index { t.file_active_bg } else { Color::TRANSPARENT })
                    .hover_fill(t.overlay_hover)
                    .child(
                        col()
                            .grow(1.0)
                            .min_w(0.0)
                            .gap(3.0)
                            .child(
                                row()
                                    .gap(8.0)
                                    .items_center()
                                    .child(
                                        text(title)
                                            .font(TextStyle::new(13.2, 700.0))
                                            .color(t.overlay_text)
                                            .truncate(),
                                    )
                                    .child(
                                        text(format!("第 {line_no} 行"))
                                            .font(FONT_SMALL)
                                            .color(t.footer_text),
                                    ),
                            )
                            .child(
                                text(preview)
                                    .font(TextStyle::new(12.8, 400.0).lh(18.0))
                                    .color(t.tab_inactive)
                                    .truncate(),
                            ),
                    )
                    .on_press(move |s: &mut State, tx: &mut Tx| {
                        s.open_workspace_search_hit(doc_index, line_no, tx);
                    }),
            );
        }
    }
    col()
        .key("workspace-search-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.28))
        .center()
        .paint_order(220)
        .child(
            col()
                .key("workspace-search-panel")
                .role("dialog")
                .modal_tx(true, State::dismiss_dialog)
                .label("搜索工作区")
                .w(panel_w)
                .h(panel_h)
                .padding(18.0)
                .gap(10.0)
                .fill(t.overlay_bg)
                .border(1.0, t.overlay_border)
                .radius(8.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            text(if s.workspace_dir.is_some() {
                                "在工作区中搜索"
                            } else {
                                "在文档集中搜索"
                            })
                            .font(TextStyle::new(16.0, 700.0))
                            .color(t.overlay_text),
                        )
                        .child(modal_button(
                            t,
                            "workspace-search-close",
                            "关闭",
                            false,
                            State::dismiss_dialog,
                        )),
                )
                .child(
                    text_input(
                        &s.workspace_search_query,
                        TextStyle::new(15.0, 400.0).lh(22.0),
                    )
                    .key("workspace-search-input")
                    .label("工作区搜索关键词")
                    .placeholder("搜索工作区中的 Markdown…", t.tab_inactive)
                    .w_full()
                    .h(38.0)
                    .px(12.0)
                    .radius(5.0)
                    .fill(t.input_bg)
                    .border(1.0, t.overlay_border)
                    .color(t.code_text)
                    .on_edit(|s: &mut State| &mut s.workspace_search_query)
                    .on_input_key(State::result_key)
                    .on_input_change(|s: &mut State, _tx: &mut Tx| {
                        s.result_index = 0;
                        let count = s.workspace_search_hits().len();
                        s.status = if s.workspace_search_query.text.trim().is_empty() {
                            "工作区搜索：输入关键词".into()
                        } else {
                            format!("工作区搜索：共 {count} 处匹配")
                        };
                    })
                    .on_submit(|s: &mut State, tx: &mut Tx| {
                        if let Some(hit) = s.workspace_search_hits().get(s.result_index) {
                            s.open_workspace_search_hit(hit.doc_index, hit.line, tx);
                        }
                    }),
                )
                .child(row().gap(6.0)
                    .child(find_button(t, "workspace-search-case", "区分大小写", "Aa", s.workspace_search_case_sensitive, |s, tx| { s.workspace_search_case_sensitive = !s.workspace_search_case_sensitive; s.result_index = 0; tx.focus("workspace-search-input", false); }))
                    .child(find_button(t, "workspace-search-word", "全词匹配", "Ab", s.workspace_search_whole_word, |s, tx| { s.workspace_search_whole_word = !s.workspace_search_whole_word; s.result_index = 0; tx.focus("workspace-search-input", false); }))
                    .child(find_button(t, "workspace-search-regex", "正则表达式", ".*", s.workspace_search_regex, |s, tx| { s.workspace_search_regex = !s.workspace_search_regex; s.result_index = 0; tx.focus("workspace-search-input", false); })))
                .child(text(summary).font(FONT_SMALL).color(t.footer_text))
                .child(results),
        )
}

pub(crate) fn quick_open_overlay(s: &State, t: &Theme, width: f32, height: f32) -> El {
    let results = s.quick_open_results();
    let query = s.quick_query.text.trim();
    let summary = if query.is_empty() {
        format!("当前文档集共 {} 个文件 · 输入文件名可筛选", results.len())
    } else if results.is_empty() {
        format!("没有找到匹配“{query}”的文档")
    } else {
        format!("找到 {} 个匹配文档", results.len())
    };
    let panel_w = (width - 160.0).clamp(480.0, 700.0);
    let panel_h = (height - 180.0).clamp(260.0, 470.0);
    let mut list = col()
        .key("quick-open-results")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(3.0)
        .scroll(ScrollSpec::default());
    for (hit_idx, hit) in results.iter().enumerate() {
        let hit_for_click = hit.clone();
        let title = hit.title.clone();
        let detail = hit.detail.clone();
        list = list.child(
            row()
                .key(format!("quick-hit-{hit_idx}"))
                .role("button")
                .label(format!("打开 {title}"))
                .w_full()
                .px(12.0)
                .py(7.0)
                .gap(10.0)
                .items_center()
                .radius(4.0)
                .cursor(Cursor::Pointer)
                .hit()
                .fill(if hit_idx == s.result_index { t.file_active_bg } else { Color::TRANSPARENT })
                .hover_fill(t.overlay_hover)
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .gap(2.0)
                        .child(
                            text(title)
                                .font(TextStyle::new(13.4, 700.0))
                                .color(t.overlay_text)
                                .truncate(),
                        )
                        .child(
                            text(detail)
                                .font(FONT_SMALL)
                                .color(t.footer_text)
                                .truncate(),
                        ),
                )
                .on_press(move |s: &mut State, tx: &mut Tx| {
                    s.open_quick_result(&hit_for_click, tx);
                }),
        );
    }
    col()
        .key("quick-open-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.28))
        .center()
        .paint_order(245)
        .child(
            col()
                .key("quick-open-panel")
                .role("dialog")
                .modal_tx(true, State::dismiss_dialog)
                .label("快速打开")
                .w(panel_w)
                .h(panel_h)
                .padding(16.0)
                .gap(8.0)
                .fill(t.overlay_bg)
                .border(1.0, t.overlay_border)
                .radius(8.0)
                .child(
                    row()
                        .w_full()
                        .justify_between()
                        .items_center()
                        .child(
                            text("快速打开")
                                .font(TextStyle::new(17.0, 700.0))
                                .color(t.overlay_text),
                        )
                        .child(modal_button(
                            t,
                            "quick-open-close",
                            "关闭",
                            false,
                            State::dismiss_dialog,
                        )),
                )
                .child(
                    text_input(&s.quick_query, TextStyle::new(15.0, 400.0).lh(22.0))
                        .key("quick-open-input")
                        .label("快速打开文件名")
                        .placeholder("输入文件名或路径筛选…", t.tab_inactive)
                        .w_full()
                        .h(36.0)
                        .px(12.0)
                        .radius(5.0)
                        .fill(t.input_bg)
                        .border(1.0, t.overlay_border)
                        .color(t.code_text)
                        .on_edit(|s: &mut State| &mut s.quick_query)
                        .on_input_key(State::result_key)
                        .on_input_change(|s: &mut State, _tx: &mut Tx| {
                            s.result_index = 0;
                            let count = s.quick_open_results().len();
                            s.status = format!("快速打开：{count} 个匹配");
                        })
                        .on_submit(|s: &mut State, tx: &mut Tx| {
                            if let Some(hit) = s.quick_open_results().get(s.result_index) {
                                s.open_quick_result(hit, tx);
                            }
                        }),
                )
                .child(text(summary).font(FONT_SMALL).color(t.footer_text))
                .child(list),
        )
}

pub(crate) fn word_count_overlay(s: &State, t: &Theme) -> El {
    let source = s.current_markdown();
    let words = word_count(&source);
    let chars = source.chars().count();
    let nonspace = source.chars().filter(|c| !c.is_whitespace()).count();
    let lines = source.lines().count();
    let reading_minutes = words.div_ceil(200);
    let mut card = col().key("word-count-dialog").role("dialog")
        .modal_tx(true, State::dismiss_dialog).label("字数统计")
        .w(360.0).padding(24.0).gap(14.0).fill(t.overlay_bg).radius(8.0)
        .child(text("字数统计").font(TextStyle::new(20.0, 700.0)).color(t.overlay_text));
    for (label, value) in [
        ("词数", words), ("字符数", chars), ("字符数（不含空白）", nonspace),
        ("行数", lines), ("预计阅读时间（分钟）", reading_minutes),
    ] {
        card = card.child(row().justify_between().items_center()
            .child(text(label).font(FONT_OVERLAY).color(t.overlay_text))
            .child(text(value.to_string()).font(FONT_OVERLAY).color(t.overlay_text)));
    }
    card = card.child(row().justify_end().child(modal_button(t, "word-count-close", "关闭", true, State::dismiss_dialog).focus_on_press()));
    col().key("word-count-backdrop").absolute(0.0, 0.0).w_full().h_full().center()
        .fill(Color::BLACK.alpha(0.35)).paint_order(210).hit()
        .on_press(|_: &mut State, _tx: &mut Tx| {}).on_wheel(|_: &mut State, _, _| true)
        .child(card)
}

pub(crate) fn about_overlay(t: &Theme) -> El {
    col()
        .key("about-backdrop")
        .absolute(0.0, 0.0)
        .w_full()
        .h_full()
        .hit()
        .on_wheel(|_: &mut State, _, _| true)
        .on_press(|_: &mut State, _tx: &mut Tx| {})
        .fill(Color::BLACK.alpha(0.35))
        .center()
        .paint_order(200)
        .child(
            col()
                .key("about-card")
                .role("dialog")
                .modal_tx(true, State::dismiss_dialog)
                .label("关于 Typora Rune")
                .w(470.0)
                .padding(30.0)
                .gap(10.0)
                .fill(t.overlay_bg)
                .border(1.0, t.overlay_border)
                .radius(8.0)
                .child(
                    row()
                        .w_full()
                        .gap(14.0)
                        .items_center()
                        .child(icon(&LOGO_ICON, 64.0))
                        .child(
                            col()
                                .gap(4.0)
                                .child(
                                    text("Typora Rune")
                                        .font(TextStyle::new(24.0, 700.0))
                                        .color(t.overlay_text),
                                )
                                .child(
                                    text(format!(
                                        "{} · {}",
                                        env!("CARGO_PKG_VERSION"), crate::BUILD_LABEL
                                    ))
                                    .font(FONT_SMALL)
                                    .color(t.footer_text),
                                ),
                        ),
                )
                .child(
                    text("用 Rust 和 Rune 构建的原生 Markdown 编辑器。")
                        .font(TextStyle::new(14.0, 400.0).lh(22.0))
                        .color(t.overlay_text)
                        .wrap(),
                )
                .child(
                    text("独立开发的社区项目。文档和草稿存储在本机，项目主页与问题反馈可从帮助菜单打开。")
                        .font(TextStyle::new(13.0, 400.0).lh(20.0))
                        .color(t.footer_text)
                        .wrap(),
                )
                .child(
                    row().w_full().justify_end().pt(8.0).child(
                        row()
                            .key("about-close")
                            .role("button")
                            .focusable(true)
                            .label("关闭")
                            .px(16.0)
                            .h(30.0)
                            .items_center()
                            .radius(4.0)
                            .fill(t.file_active_border)
                            .cursor(Cursor::Pointer)
                            .child(text("关闭").font(FONT_OVERLAY).color(Color::WHITE))
                            .on_press(State::dismiss_dialog),
                    ),
                ),
        )
}

use super::*;

mod footer;
pub(super) use footer::sidebar_menu;

fn fade_in(layer: El) -> El {
    layer
        .transition(rune::Transition::opacity())
        .transition_motion(
            rune::Curve::tween(0.5, rune::Easing::EASE_OUT),
            rune::Anim::INSTANT,
        )
}

pub(crate) fn sidebar(s: &State, t: &Theme, spy: Option<usize>, height: f32) -> El {
    let mut pane = col()
        .key("sidebar")
        .w(s.sidebar_width)
        .h_full()
        .min_h(0.0)
        .fill(t.sidebar_bg)
        .on_wheel(sidebar_wheel)
        .on_hover_change(|s: &mut State, inside, tx| {
            s.sidebar_hovered = inside;
            if inside {
                tx.animated();
            }
        })
        .child(sidebar_tabs(s, t))
        .child(sidebar_body(s, t, spy));
    // Overlay the footer so entering and leaving cannot move any document row.
    if s.sidebar_tab != SidebarTab::Outline
        && (s.sidebar_menu_open || (s.sidebar_hovered && !s.has_blocking_overlay()))
    {
        pane = pane.child(fade_in(footer::sidebar_footer(s, t, height)));
    }
    pane
}

pub(crate) fn sidebar_tabs(s: &State, t: &Theme) -> El {
    let tab_width = ((s.sidebar_width - 36.0) / 2.0).min(84.0);
    let mut tabs = row()
        .key("sidebar-tabs")
        .w_full()
        .h(SIDEBAR_HEAD)
        .justify_center()
        .items_center()
        .gap(35.0);
    let second = if s.sidebar_tab == SidebarTab::Find {
        (SidebarTab::Find, "查找")
    } else {
        (SidebarTab::Outline, "大纲")
    };
    for (tab, label) in [(SidebarTab::Files, "文件"), second] {
        let active = s.sidebar_tab == tab;
        let item = col()
            .key(format!("tab-{label}"))
            .role("tab")
            .label(label)
            .w(tab_width)
            .h(40.0)
            .items_center()
            .justify_center()
            .cursor(Cursor::Pointer)
            .child(
                text(label)
                    .font(if active { FONT_TAB_ACTIVE } else { FONT_TAB })
                    .color(if active { t.tab_active } else { t.tab_inactive }),
            )
            .child(
                el().absolute(0.0, 36.0)
                    .w(tab_width)
                    .h(4.0)
                    .fill(if active {
                        t.tab_underline
                    } else {
                        Color::TRANSPARENT
                    }),
            )
            .on_press(move |s: &mut State, tx: &mut Tx| {
                if tab == SidebarTab::Find {
                    tx.focus("sidebar-find-input", false);
                } else {
                    s.close_find();
                    s.sidebar_tab = tab;
                    s.save_prefs();
                }
            });
        tabs = tabs.child(item);
    }
    tabs
}

fn search_option(
    key: &'static str,
    label: &'static str,
    caption: &'static str,
    t: &Theme,
    active: bool,
    action: impl Fn(&mut State, &mut Tx) + 'static,
) -> El {
    row()
        .key(key)
        .label(label)
        .role("button")
        .w(22.0)
        .h(20.0)
        .items_center()
        .justify_center()
        .cursor(Cursor::Pointer)
        .fill(if active {
            t.file_active_bg
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(t.file_hover_bg)
        .child(text(caption).font(theme::FONT_FILE_META).color(if active {
            t.file_active_text
        } else {
            t.tab_inactive
        }))
        .on_press(action)
}

fn sidebar_find(s: &State, t: &Theme) -> El {
    let panel = col()
        .key("sidebar-find")
        .on_key_preview(|s: &mut State, ev, tx| {
            if ev.key != rune::Key::Escape || s.has_blocking_overlay() {
                return false;
            }
            s.dismiss_sidebar_find(tx);
            true
        })
        .w_full()
        .px(16.0)
        .pb(16.0)
        .border_sides([0.0, 0.0, 1.0, 0.0], t.overlay_border);
    let field = row()
        .key("sidebar-find-field")
        .grow(1.0)
        .min_w(0.0)
        .h(24.0)
        .px(4.0)
        .items_center()
        .fill(t.input_bg)
        .border(
            1.0,
            if t.dark {
                Color::srgb(0x6DC1E7)
            } else {
                t.link
            },
        );
    let outline = s.sidebar_tab == SidebarTab::Outline;
    let input = text_input(if outline { &s.search } else { &s.find_query }, FONT_FILE)
        .key("sidebar-find-input")
        .label(if outline { "查找大纲" } else { "查找内容" })
        .placeholder("查找", t.tab_inactive)
        .grow(1.0)
        .min_w(0.0)
        .h(20.0)
        .color(t.file_text);
    if outline {
        return panel.child(
            row().w_full().items_center().gap(4.0)
                .child(field.child(input.on_edit(|s: &mut State| &mut s.search)))
                .child(search_option(
                    "sidebar-close-filter", "关闭大纲查找", "×", t, false,
                    State::dismiss_sidebar_find,
                )),
        );
    }
    let mut field = field.w_full().child(
        input
            .on_edit(|s: &mut State| &mut s.find_query)
            .on_input_change(|s: &mut State, _tx: &mut Tx| s.find_query_changed())
            .on_submit(|s: &mut State, tx: &mut Tx| s.next_match(true, tx)),
    );
    if !s.find_query.text.is_empty() && s.sidebar_width >= 240.0 {
        let count = s.find_matches().len();
        let current = (s.find_index + 1).min(count);
        field = field.child(
            text(format!("{current}/{count}"))
                .font(FONT_SMALL)
                .color(t.tab_inactive),
        );
    }
    field = field
        .child(search_option(
            "sidebar-case",
            "区分大小写",
            "Aa",
            t,
            s.find_case_sensitive,
            |s, tx| {
                s.toggle_find_case();
                tx.focus("sidebar-find-input", false);
            },
        ))
        .child(search_option("sidebar-whole-word", "全词匹配", "Ab", t, s.find_whole_word, |s, tx| { s.toggle_find_whole_word(); tx.focus("sidebar-find-input", false); }))
        .child(search_option("sidebar-regex", "正则表达式", ".*", t, s.find_regex, |s, tx| { s.toggle_find_regex(); tx.focus("sidebar-find-input", false); }))
        .child(search_option(
            "sidebar-prev",
            "上一处匹配",
            "‹",
            t,
            false,
            |s, tx| s.next_match(false, tx),
        ))
        .child(search_option(
            "sidebar-next",
            "下一处匹配",
            "›",
            t,
            false,
            |s, tx| s.next_match(true, tx),
        ));
    panel.child(field)
}

pub(crate) fn sidebar_body(s: &State, t: &Theme, spy: Option<usize>) -> El {
    let mut body = col().key("sidebar-body").w_full().grow(1.0).min_h(0.0);
    if s.find_open {
        body = body.child(sidebar_find(s, t));
    }
    let content = match s.sidebar_tab {
        SidebarTab::Outline => outline_list(s, t, spy),
        SidebarTab::Files | SidebarTab::Find if s.sidebar_files_empty() => None,
        SidebarTab::Files | SidebarTab::Find => Some(files_tree(s, t)),
    };
    let Some(content) = content else {
        let mut area = col()
            .key("sidebar-empty-area")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .pb(FOOTER_H)
            .center()
            .hit()
            .on_mount(|s: &mut State, _tx: &mut Tx| s.sidebar_scroll_y = 0.0);
        if s.sidebar_hovered && !s.has_blocking_overlay() {
            let label = if s.sidebar_tab == SidebarTab::Outline && !s.search.text.trim().is_empty() {
                "没有匹配的标题"
            } else if s.sidebar_tab == SidebarTab::Outline {
                "大纲为空"
            } else if s.file_view_tree {
                "没有打开的文件夹"
            } else {
                "文件列表为空"
            };
            area = area.child(fade_in(
                text(label)
                    .key("sidebar-empty-hint")
                    .font(FONT_FILE)
                    .color(t.file_text),
            ));
        }
        return body.child(area);
    };
    body.child(
        col()
            .key(scroll_key(s.sidebar_tab))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .on_scroll_offset_state(|s: &mut State, pos, _tx: &mut Tx| {
                s.sidebar_scroll_y = pos.offset[1];
            })
            .child(col().w_full().pt(8.0).pb(34.0).child(content)),
    )
}

fn scroll_key(tab: SidebarTab) -> &'static str {
    match tab {
        SidebarTab::Outline => "outline-scroll",
        SidebarTab::Files | SidebarTab::Find => "sidebar-scroll",
    }
}

fn sidebar_wheel(s: &mut State, ev: rune::WheelEvent, tx: &mut Tx) -> bool {
    if !(0.0..s.sidebar_width).contains(&ev.x) || ev.y < 0.0 || s.has_blocking_overlay() {
        tx.release_wheel_owner();
        return false;
    }
    if ev.momentum || ev.cancelled || ev.mods.ctrl || ev.mods.cmd || ev.dy == 0.0 {
        return false;
    }
    if ev.dy < 0.0 && s.find_open {
        s.dismiss_sidebar_find(tx);
        return true;
    }
    if !s.should_open_find_on_sidebar_overscroll(ev.dy) {
        // Keep receiving the later notches of a continuous wheel run. Otherwise
        // the viewport owns the rest of the gesture even after reaching the top.
        tx.forward_wheel_event_to(scroll_key(s.sidebar_tab), ev);
        return false;
    }
    if s.sidebar_tab == SidebarTab::Outline {
        // Filter headings in place without changing the document's find query.
        s.commit_block();
        s.find_open = true;
        tx.focus_when_shown("sidebar-find-input", false);
    } else {
        s.open_find(tx, false);
    }
    true
}

fn files_tree(s: &State, t: &Theme) -> El {
    let mut tree = col().key("file-tree").w_full();
    if s.file_view_tree && !s.workspace_name.is_empty() {
        let root_dir = s
            .workspace_dir
            .clone()
            .or_else(|| {
                s.docs
                    .iter()
                    .find_map(|doc| doc.path.as_ref()?.parent().map(|p| p.to_owned()))
            })
            .unwrap_or_default();
        tree = tree.child(
            row()
                .key("workspace-root")
                .role("button")
                .label(format!("折叠或展开工作区 {}", s.workspace_name))
                .w_full()
                .h(29.0)
                .px(12.0)
                .items_center()
                .gap(5.0)
                .cursor(Cursor::Pointer)
                .hover_fill(t.file_hover_bg)
                .child(
                    text(if s.root_collapsed { "▸" } else { "▾" })
                        .font(FONT_SMALL)
                        .color(t.tab_inactive),
                )
                .child(el().size(15.0, 12.0).radius(2.0).fill(t.folder_icon))
                .child(
                    text(s.workspace_name.clone())
                        .font(FONT_FILE)
                        .color(t.file_text),
                )
                .on_press(|s: &mut State| s.toggle_root_collapsed())
                .on_secondary_press(move |s: &mut State, press: PointerPress, _tx: &mut Tx| {
                    s.open_context_menu(None, root_dir.clone(), press.x, press.y);
                }),
        );
    }
    let filter = s.search.text.trim().to_lowercase();
    let mut rows = col().w_full();
    enum Entry<'a> {
        File(usize, &'a crate::app::Doc),
        Group {
            name: String,
            docs: Vec<(usize, &'a crate::app::Doc)>,
        },
    }
    let group_of = |doc: &crate::app::Doc| -> Option<String> {
        if !s.file_view_tree {
            return None;
        }
        let root = s.workspace_dir.as_ref()?;
        let rel = doc.path.as_ref()?.strip_prefix(root).ok()?;
        let mut components = rel.components();
        let first = components.next()?.as_os_str().to_str()?;
        if components.next().is_some() {
            Some(first.to_string())
        } else {
            None
        }
    };
    let mut entries: Vec<Entry<'_>> = Vec::new();
    for (idx, doc) in s.docs.iter().enumerate() {
        if s.workspace_dir.is_some() && s.docs.len() == 1 && doc.path.is_none() && !doc.dirty && doc.text.text.is_empty() { continue; }
        if let Some(group) = group_of(doc) {
            if let Some(Entry::Group { docs, .. }) = entries
                .iter_mut()
                .find(|entry| matches!(entry, Entry::Group { name, .. } if name == &group))
            {
                docs.push((idx, doc));
            } else {
                entries.push(Entry::Group {
                    name: group,
                    docs: vec![(idx, doc)],
                });
            }
        } else {
            entries.push(Entry::File(idx, doc));
        }
    }
    if s.file_view_tree && s.root_collapsed {
        entries.clear();
    }
    for entry in entries {
        match entry {
            Entry::File(idx, doc) => {
                if !filter.is_empty() && !doc.title.to_lowercase().contains(&filter) {
                    continue;
                }
                rows = rows.child(tree_file_row(s, t, idx, doc, doc.title.clone(), 34.0));
            }
            Entry::Group { name, docs } => {
                let visible: Vec<(usize, &crate::app::Doc)> = docs
                    .into_iter()
                    .filter(|(_, doc)| {
                        filter.is_empty() || doc.title.to_lowercase().contains(&filter)
                    })
                    .collect();
                if visible.is_empty() {
                    continue;
                }
                let collapsed = s.collapsed_groups.contains(&name) && filter.is_empty();
                let group_name = name.clone();
                let group_dir = s
                    .workspace_dir
                    .as_ref()
                    .map(|root| root.join(&name))
                    .unwrap_or_else(|| std::path::PathBuf::from("."));
                rows = rows.child(
                    row()
                        .key(format!("group-{name}"))
                        .role("button")
                        .label(format!("折叠或展开文件夹 {name}"))
                        .w_full()
                        .h(28.0)
                        .pl(16.0)
                        .pr(10.0)
                        .items_center()
                        .gap(6.0)
                        .cursor(Cursor::Pointer)
                        .hover_fill(t.file_hover_bg)
                        .child(
                            text(if collapsed { "▸" } else { "▾" })
                                .font(FONT_SMALL)
                                .color(t.tab_inactive),
                        )
                        .child(el().size(15.0, 12.0).radius(2.0).fill(t.folder_icon))
                        .child(
                            text(name.clone())
                                .font(FONT_FILE)
                                .color(t.file_text)
                                .truncate(),
                        )
                        .on_press(move |s: &mut State| s.toggle_folder_group(&group_name))
                        .on_secondary_press(
                            move |s: &mut State, press: PointerPress, _tx: &mut Tx| {
                                s.open_context_menu(None, group_dir.clone(), press.x, press.y);
                            },
                        ),
                );
                if !collapsed {
                    let prefix = format!("{name}/");
                    for (idx, doc) in visible {
                        let display = doc
                            .title
                            .strip_prefix(&prefix)
                            .unwrap_or(&doc.title)
                            .to_string();
                        rows = rows.child(tree_file_row(s, t, idx, doc, display, 48.0));
                    }
                }
            }
        }
    }
    tree = tree.child(rows);
    tree
}

pub(crate) fn tree_file_row(
    s: &State,
    t: &Theme,
    idx: usize,
    doc: &crate::app::Doc,
    display_title: String,
    left_pad: f32,
) -> El {
    let active = idx == s.active;
    let doc_id = doc.id;
    let display_title = if !s.file_view_tree {
        doc.path
            .as_deref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or(display_title)
    } else {
        display_title
    };
    let location = file_location(s, doc);
    let modified = file_modified_label(doc);
    let previews = file_preview_lines(doc);
    col()
        .key(format!("file-{}", doc.id))
        .role("button")
        .label(format!("打开 {}", doc.title))
        .w_full()
        .h(98.0)
        .pl(if s.file_view_tree { left_pad } else { 18.0 })
        .pr(16.0)
        .pt(8.0)
        .pb(12.0)
        .gap(2.0)
        .cursor(Cursor::Pointer)
        .hit()
        .fill(if active {
            t.file_active_bg
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(if active {
            t.file_active_bg
        } else {
            t.file_hover_bg
        })
        .child(
            row()
                .w_full()
                .gap(8.0)
                .items_center()
                .child(
                    text(location)
                        .font(theme::FONT_FILE_META)
                        .color(t.tab_inactive)
                        .truncate()
                        .grow(1.0),
                )
                .child(
                    text(modified)
                        .font(theme::FONT_FILE_META)
                        .color(t.tab_inactive),
                ),
        )
        .child(
            text(display_title)
                .font(FONT_FILE_ACTIVE)
                .color(if active {
                    t.file_active_text
                } else {
                    t.file_text
                })
                .truncate(),
        )
        .child(
            text(previews.0)
                .font(theme::FONT_FILE_SUMMARY)
                .color(if active {
                    t.file_active_text
                } else {
                    t.file_text
                })
                .truncate(),
        )
        .child(
            text(previews.1)
                .font(theme::FONT_FILE_SUMMARY)
                .color(if active {
                    t.file_active_text
                } else {
                    t.file_text
                })
                .truncate(),
        )
        .on_press(move |s: &mut State, tx: &mut Tx| s.select_doc(idx, tx))
        .on_secondary_press(move |s: &mut State, press: PointerPress, tx: &mut Tx| {
            s.select_doc(idx, tx);
            let dir = s
                .docs
                .iter()
                .find(|d| d.id == doc_id)
                .and_then(|d| d.path.as_ref())
                .and_then(|p| p.parent())
                .map(std::path::Path::to_path_buf)
                .or_else(|| s.workspace_dir.clone())
                .unwrap_or_else(|| std::path::PathBuf::from("."));
            s.open_context_menu(Some(doc_id), dir, press.x, press.y);
        })
}

fn file_location(s: &State, doc: &crate::app::Doc) -> String {
    let Some(path) = doc.path.as_ref() else {
        return String::new();
    };
    if let Some(root) = s.workspace_dir.as_ref() {
        if let Ok(relative) = path.strip_prefix(root) {
            if let Some(parent) = relative.parent().filter(|p| !p.as_os_str().is_empty()) {
                return parent.to_string_lossy().replace('\\', "/");
            }
        }
        return root
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("工作区")
            .to_string();
    }
    path.parent()
        .and_then(|dir| dir.file_name())
        .map(|dir| dir.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn file_modified_label(doc: &crate::app::Doc) -> String {
    let Some(path) = doc.path.as_ref() else {
        return if doc.dirty {
            "未保存".into()
        } else {
            String::new()
        };
    };
    let Some(modified) = std::fs::metadata(path)
        .ok()
        .and_then(|meta| meta.modified().ok())
    else {
        return "—".into();
    };
    let seconds = modified
        .elapsed()
        .map(|duration| duration.as_secs())
        .unwrap_or(0);
    if seconds < 60 {
        "刚刚".into()
    } else if seconds < 3600 {
        format!("{} 分钟前", seconds / 60)
    } else if seconds < 86_400 {
        format!("{} 小时前", seconds / 3600)
    } else {
        format!("{} 天前", seconds / 86_400)
    }
}

fn file_preview_lines(doc: &crate::app::Doc) -> (String, String) {
    let mut lines = doc
        .text
        .text
        .lines()
        .map(|line| {
            let line = line.trim();
            let body = line.trim_start_matches(['#', '>']).trim_start();
            crate::markdown::blocks::plain_outline_title(body)
        })
        .filter(|line| !line.is_empty());
    let first = lines.next().unwrap_or_default();
    let second = lines.next().unwrap_or_default();
    (truncate_preview(first), truncate_preview(second))
}

fn truncate_preview(mut text: String) -> String {
    if text.chars().count() > 58 {
        text = text.chars().take(57).collect();
        text.push('…');
    }
    text
}

fn outline_list(s: &State, t: &Theme, spy: Option<usize>) -> Option<El> {
    let entries = s.outline();
    let filter = s.search.text.trim().to_lowercase();
    let mut list = col().key("outline-list").w_full().gap(1.0);
    let mut shown = 0usize;
    for (idx, entry) in entries.iter().enumerate() {
        if !filter.is_empty() && !entry.title.to_lowercase().contains(&filter) {
            continue;
        }
        shown += 1;
        let indent = 12.0 + (entry.level.saturating_sub(1) as f32) * 14.0;
        let title = entry.title.clone();
        let label = title.clone();
        let active = spy == Some(idx);
        let item = row()
            .key(format!("outline-{idx}"))
            .role("button")
            .label(format!("跳转到 {}", entry.title))
            .w_full()
            .h(30.0)
            .pl(indent)
            .pr(10.0)
            .items_center()
            .cursor(Cursor::Pointer)
            .fill(if active {
                t.file_active_bg
            } else {
                Color::TRANSPARENT
            })
            .hover_fill(t.file_hover_bg)
            .child(el().absolute(0.0, 0.0).size(4.0, 30.0).fill(if active {
                t.file_active_border
            } else {
                Color::TRANSPARENT
            }))
            .child(
                text(title)
                    .font(if entry.level <= 2 {
                        FONT_FILE_ACTIVE
                    } else {
                        FONT_FILE
                    })
                    .color(if active {
                        t.file_active_text
                    } else if entry.level <= 2 {
                        t.tab_active
                    } else {
                        t.file_text
                    })
                    .truncate(),
            )
            .on_press(move |s: &mut State, tx: &mut Tx| {
                s.commit_block();
                s.active_heading = Some(idx);
                s.spy_follow_scroll = false;
                s.status = format!("已定位：{label}");
                tx.scroll_center(format!("heading-{idx}"));
            });
        list = list.child(item);
    }
    (shown != 0).then_some(list)
}

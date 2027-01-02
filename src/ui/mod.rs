//! Workspace view with menu bar, sidebar, editor and footer.

use rune::{
    Align, Color, Cursor, Cx, Drag, El, Icon, Phase, ScrollSpec, TextStyle, Tx, col, el, icon,
    row, text, text_input, PointerPress,
};
use rune_kit::{Highlight, Kit, Markdown, MarkdownStyle};

use crate::app::{
    FormatAction, SidebarTab, State, ViewMode, block_kind, block_margins, word_count,
};
mod menus;
mod sidebar;
mod editor;
mod overlays;
mod settings;
use editor::*;
use menus::*;
use overlays::*;
use settings::*;
use sidebar::*;

use crate::theme::{
    self, FONT_FILE, FONT_FILE_ACTIVE, FONT_MENU, FONT_OVERLAY, FONT_SMALL, FONT_STATUS,
    FONT_TAB, FONT_TAB_ACTIVE, HEADING_1, HEADING_2, HEADING_3, HEADING_4, HEADING_5,
    HEADING_6, Theme,
};

const MENU_H: f32 = 25.0;
#[cfg(target_os = "macos")]
const MAC_TITLEBAR_H: f32 = 38.0;
const SIDEBAR_HEAD: f32 = 52.0;
const FOOTER_H: f32 = 30.0;

static LOGO_ICON: Icon = Icon::svg(
    "app-logo",
    include_str!("../../assets/logo/app.svg"),
);

/// Height of the top chrome band inside the window: the in-window menu bar on
/// Windows/Linux, or the unified macOS titlebar plus a revealed full-screen
/// menu bar strip.
fn top_bar_height(cx: &Cx<State>) -> f32 {
    #[cfg(target_os = "macos")]
    {
        let insets = cx.chrome_insets();
        let titlebar = if insets.height > 0.0 {
            insets.height
        } else {
            MAC_TITLEBAR_H
        };
        insets.top.max(0.0) + titlebar
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = cx;
        MENU_H
    }
}

#[cfg(target_os = "macos")]
fn macos_titlebar(s: &State, t: &Theme, cx: &Cx<State>) -> El {
    let insets = cx.chrome_insets();
    let height = if insets.height > 0.0 {
        insets.height
    } else {
        MAC_TITLEBAR_H
    };
    row()
        .key("macos-titlebar")
        .w_full()
        .h(height)
        .pl(insets.leading.max(0.0) + 10.0)
        .pr(16.0)
        .gap(8.0)
        .items_center()
        .fill(t.menu_bg)
        .window_drag()
        .child(icon(&LOGO_ICON, 18.0))
        .child(
            text("Typora Rune")
                .font(TextStyle::new(12.5, 700.0))
                .color(t.menu_text),
        )
        .child(
            text(s.doc().title.clone())
                .font(TextStyle::new(12.5, 400.0))
                .color(t.footer_text)
                .truncate()
                .grow(1.0),
        )
}

const MENU_LABELS: [&str; 7] = [
    "文件(F)",
    "编辑(E)",
    "段落(P)",
    "格式(O)",
    "视图(V)",
    "主题(T)",
    "帮助(H)",
];

pub fn view(s: &State, cx: &mut Cx<State>) -> El {
    let t = s.palette();
    let width = cx.window_width();
    let height = cx.window_height();
    let top_bar = top_bar_height(cx);
    let spy = scroll_spy(s, cx);
    let mut root = col()
        .key("typora-root")
        .w_full()
        .h_full()
        .fill(t.editor_bg)
        .on_window_focus(State::window_focus_changed)
        .on_paste_content(|s: &mut State, content: &rune::ClipboardContent, tx: &mut Tx| {
            if !s.has_blocking_overlay() {
                s.paste_clipboard_content(content, tx);
            }
        })
        .on_drop_files(|s: &mut State, files: &[std::path::PathBuf], tx: &mut Tx| {
            if !s.has_blocking_overlay() {
                s.handle_dropped_files(files, tx);
            }
        });
    #[cfg(target_os = "macos")]
    {
        let fullscreen_top = cx.chrome_insets().top;
        if fullscreen_top > 0.0 {
            root = root.child(
                el()
                    .key("macos-fullscreen-top")
                    .w_full()
                    .h(fullscreen_top)
                    .fill(t.menu_bg),
            );
        }
        root = root.child(macos_titlebar(s, &t, cx));
    }
    #[cfg(not(target_os = "macos"))]
    let mut menu_layer = Vec::new();
    #[cfg(not(target_os = "macos"))]
    {
        root = root.child(menu_bar(s, &t, &mut menu_layer));
    }
    let mut main = row()
        .key("main")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .fill(t.editor_bg);
    if s.sidebar_visible() {
        main = main.child(sidebar(s, &t, spy, height - top_bar));
    }
    main = main.child(editor(s, &t, width));
    root = root.child(main);
    // Request-keyed mount reads the caret after input and layout settle. The
    // scroll itself must not schedule another recenter (manual scrolling
    // remains possible until the next caret move).
    if s.typewriter_mode && s.editing_block.is_some() {
        if let (Some(caret), Some(viewport)) = (cx.caret("block-editor"), cx.window_layout("live-scroll")) {
            let delta = caret[1] + caret[3] / 2.0 - viewport[1] - viewport[3] / 2.0;
            let request = s.typewriter_request;
            root = root.child(el().key(format!("typewriter-caret-{request}"))
                .absolute(0.0, 0.0).size(0.0, 0.0).on_mount(move |s: &mut State, tx: &mut Tx| {
                    if s.typewriter_mode && delta.abs() > 1.0 {
                        tx.scroll_to_y("live-scroll", (s.scroll_y.max(0.0) + delta).max(0.0));
                    }
                }));
        }
    }
    if s.sidebar_visible() {
        root = root.child(sidebar_resizer(s, &t, height, top_bar));
    }
    if s.sidebar_visible() && s.sidebar_menu_open {
        root = root.child(sidebar_menu(s, &t, height));
    }
    #[cfg(not(target_os = "macos"))]
    for layer in menu_layer {
        root = root.child(layer.paint_order(80));
    }
    if s.context_menu.is_some() {
        root = root.child(context_menu_overlay(s, &t, width, height));
    }
    if s.rename_dialog.is_some() {
        root = root.child(rename_overlay(s, &t));
    }
    if s.delete_confirm.is_some() {
        root = root.child(delete_overlay(s, &t));
    }
    if s.revert_confirm.is_some() {
        root = root.child(revert_overlay(&t));
    }
    if s.image_create_prompt.is_some() {
        root = root.child(image_create_overlay(s, &t));
    }
    if s.properties_doc.is_some() {
        root = root.child(properties_overlay(s, &t));
    }
    if s.workspace_search_open {
        root = root.child(workspace_search_overlay(s, &t, width, height));
    }
    if s.about_open {
        root = root.child(about_overlay(&t));
    }
    if s.word_count_open { root = root.child(word_count_overlay(s, &t)); }
    if s.settings_open {
        root = root.child(settings_overlay(s, &t));
    }
    if s.quick_open {
        root = root.child(quick_open_overlay(s, &t, width, height));
    }
    if s.link_dialog.is_some() { root = root.child(rich_link_overlay(s, &t)); }
    if s.emoji_open { root = root.child(emoji_overlay(s, &t)); }
    if s.close_confirm.is_some() {
        root = root.child(close_overlay(s, &t));
    }
    root
}

/// Which outline heading is currently "current"? The last heading whose top
/// has passed the vertical midpoint of the live preview viewport. Clicking an
/// outline item centres it, so it naturally becomes the active item; wheel or
/// trackpad scrolling updates the highlight through `scroll_y`.
fn scroll_spy(s: &State, cx: &Cx<State>) -> Option<usize> {
    if s.view_mode != ViewMode::Live || s.editing_block.is_some() {
        return s.active_heading;
    }
    if !s.spy_follow_scroll {
        if let Some(idx) = s.active_heading {
            return Some(idx);
        }
        if s.scroll_y <= 0.5 {
            return Some(0);
        }
    }
    let count = s.outline().len();
    if count == 0 {
        return None;
    }
    // While the person scrolls, the current section is the last heading whose
    // top has reached the reading line near the top of the viewport.
    let threshold = top_bar_height(cx) + 90.0;
    let mut found_any = false;
    let mut active = None;
    for idx in 0..count {
        if let Some(rect) = cx.window_layout(&format!("heading-{idx}")) {
            found_any = true;
            if rect[1] <= threshold {
                active = Some(idx);
            } else {
                break;
            }
        }
    }
    if found_any {
        active.or(Some(0))
    } else {
        s.active_heading
    }
}

// ───────────────────────── sidebar resize handle ─────────────────────────

fn sidebar_resizer(s: &State, t: &Theme, window_height: f32, top: f32) -> El {
    let active = s.resizing_sidebar;
    el()
        .key("sidebar-resizer")
        .role("separator")
        .label("调整侧边栏宽度")
        .absolute((s.sidebar_width - 3.0).max(0.0), top)
        .w(7.0)
        .h((window_height - top).max(0.0))
        .cursor(Cursor::ResizeColumn)
        .hit()
        .fill(if active {
            t.file_active_border.alpha(0.55)
        } else {
            Color::TRANSPARENT
        })
        .hover_fill(t.file_active_border.alpha(0.28))
        .on_drag(move |s: &mut State, drag: &mut Drag, _tx: &mut Tx| match drag.phase {
            Phase::Down => {
                s.sidebar_drag_start = s.sidebar_width;
                s.resizing_sidebar = true;
            }
            Phase::Move => {
                if s.resizing_sidebar {
                    s.set_sidebar_width(s.sidebar_drag_start + drag.dx);
                }
            }
            _ => {
                if s.resizing_sidebar {
                    s.resizing_sidebar = false;
                    s.save_prefs();
                }
            }
        })
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn markdown_style(t: &Theme, editor_size: f32, spacing: f32) -> MarkdownStyle {
    // Scale every document text role, while leaving application chrome unchanged.
    let scale = editor_size / 16.0;
    let scaled = |mut font: TextStyle| {
        font.size *= scale;
        font.line_height *= scale * spacing;
        font.tracking *= scale;
        font
    };
    if t.dark {
        let heading = |style: TextStyle| {
            let font = scaled(style);
            if t.name == theme::ThemeName::Night {
                font.family(rune::tok::Family::Named("Lucida Grande, Corbel, Microsoft YaHei UI"))
            } else {
                font
            }
        };
        MarkdownStyle::neutral(true)
            .text(t.text)
            .muted(t.muted)
            .link(t.link)
            .link_underline(t.link.alpha(0.45))
            .inline_code_bg(t.inline_code_bg)
            .inline_code_text(t.inline_code_text)
            .inline_code_font(0.875, 400.0)
            .inline_code_pad(5.0)
            .code_block(t.code_bg, t.code_border)
            .code_block_text(t.code_text)
            .code_block_font(scaled(TextStyle::new(14.0, 400.0).lh(22.0).mono()))
            .code_block_padding(30.0, 10.0)
            .code_block_radius(0.0)
            .math_scale(3.0)
            .quote(t.quote_rule, 2.0, 30.0, t.quote_text)
            .rule(t.rule)
            .body_font(live_body_style(t, editor_size, spacing))
            .heading_font(1, heading(HEADING_1))
            .heading_font(2, heading(HEADING_2))
            .heading_font(3, heading(HEADING_3))
            .heading_font(4, heading(HEADING_4))
            .heading_font(5, heading(HEADING_5))
            .heading_font(6, heading(HEADING_6))
            .heading_color(t.heading)
            .heading_level_color(4, Color::WHITE)
            .heading_level_color(6, Color::WHITE)
            .heading_margin(1, 0.0, 24.0)
            .heading_margin(2, 34.0, 24.0)
            .heading_margin(3, 30.0, 24.0)
            .heading_margin(4, 24.0, 24.0)
            .heading_margin(5, 24.0, 24.0)
            .heading_margin(6, 24.0, 12.0)
            .lead_heading_margin(true)
            .strong_weight(700.0)
            .strong_color(t.strong)
            .list(30.0, 4.0)
            .paragraph_margin(0.0, 24.0)
            .image_margin(24.0, 24.0)
            .code_margin(16.0, 20.0)
            .selection(t.selection)
            .table(t.table_border, t.table_head_fill)
            .table_outline(Some(t.table_border))
            .table_header_text(t.table_head_text)
            .table_header_weight(700.0)
            .table_column_rules(Some(t.table_border))
            .table_cell_padding(10.0, 5.0)
            .table_full_width(true)
            .table_radius(0.0)
            .table_tabular_figures(false)
    } else {
        let style = MarkdownStyle::neutral(false)
            .text(t.text)
            .muted(t.muted)
            .link(t.link)
            .inline_code_bg(t.inline_code_bg)
            .inline_code_text(t.inline_code_text)
            .inline_code_font(0.9, 400.0)
            .inline_code_pad(4.0)
            .code_block(t.code_bg, t.code_border)
            .code_block_text(t.code_text)
            .code_block_font(scaled(TextStyle::new(14.0, 400.0).lh(22.0).mono()))
            .code_block_padding(16.0, 10.0)
            .code_block_radius(3.0)
            .math_scale(2.0)
            .quote(t.quote_rule, 4.0, 15.0, t.quote_text)
            .rule(t.rule)
            .body_font(live_body_style(t, editor_size, spacing))
            .heading_font(1, scaled(TextStyle::new(36.0, 700.0).lh(43.2)))
            .heading_font(2, scaled(TextStyle::new(28.0, 700.0).lh(34.3)))
            .heading_font(3, scaled(TextStyle::new(24.0, 700.0).lh(34.3)))
            .heading_font(4, scaled(TextStyle::new(20.0, 700.0).lh(28.0)))
            .heading_font(5, scaled(TextStyle::new(16.0, 700.0).lh(22.4)))
            .heading_font(6, scaled(TextStyle::new(13.6, 700.0).lh(19.0)))
            .heading_color(t.heading)
            .heading_rule(1, Color::srgb(0xEEEEEE), 6.0)
            .heading_rule(2, Color::srgb(0xEEEEEE), 6.0)
            .heading_margin(1, 24.0, 16.0)
            .heading_margin(2, 24.0, 16.0)
            .heading_margin(3, 24.0, 16.0)
            .heading_margin(4, 24.0, 16.0)
            .heading_margin(5, 24.0, 16.0)
            .heading_margin(6, 24.0, 16.0)
            .lead_heading_margin(true)
            .strong_weight(700.0)
            .strong_color(t.strong)
            .list(30.0, 4.0)
            .paragraph_margin(0.0, 16.0)
            .image_margin(16.0, 16.0)
            .code_margin(16.0, 16.0)
            .selection(t.selection)
            .table(t.table_border, t.table_head_fill)
            .table_outline(Some(t.table_border))
            .table_header_text(t.table_head_text)
            .table_column_rules(Some(t.table_border))
            .table_cell_padding(10.0, 5.0)
            .table_full_width(true)
            .table_radius(0.0)
            .table_tabular_figures(false);
        let serif = t.name.body_family();
        match t.name {
            theme::ThemeName::GitHub => style
                .heading_font(6, scaled(TextStyle::new(16.0, 700.0).lh(22.4)))
                .heading_level_color(6, t.muted)
                .inline_code_pad(2.0)
                .table_cell_padding(13.0, 6.0),
            theme::ThemeName::Newsprint => style
                .heading_font(1, scaled(TextStyle::new(30.0, 400.0).lh(39.0).family(serif)))
                .heading_font(2, scaled(TextStyle::new(21.0, 700.0).lh(24.15).family(serif)))
                .heading_font(3, scaled(TextStyle::new(21.0, 400.0).lh(24.15).family(serif)))
                .heading_font(4, scaled(TextStyle::new(18.0, 700.0).lh(27.0).family(serif)))
                .heading_rule(1, t.rule, 10.0)
                .heading_rule(2, Color::TRANSPARENT, 0.0)
                .quote(t.quote_rule, 5.0, 15.0, t.quote_text),
            theme::ThemeName::Pixyll => style
                .heading_font(1, scaled(TextStyle::new(32.0, 700.0).lh(40.0)))
                .heading_font(2, scaled(TextStyle::new(24.0, 700.0).lh(32.0)))
                .heading_font(3, scaled(TextStyle::new(20.0, 700.0).lh(24.0)))
                .heading_rule(1, Color::TRANSPARENT, 0.0)
                .heading_rule(2, Color::TRANSPARENT, 0.0)
                .quote(t.quote_rule, 5.0, 12.0, t.quote_text)
                .table_cell_padding(12.0, 12.0),
            theme::ThemeName::Whitey => style
                .heading_font(1, scaled(TextStyle::new(57.0, 400.0).lh(76.0).family(serif)))
                .heading_font(2, scaled(TextStyle::new(28.5, 400.0).lh(42.0).family(serif)))
                .heading_font(3, scaled(TextStyle::new(22.2, 400.0).lh(34.0).family(serif)))
                .heading_rule(1, Color::TRANSPARENT, 0.0)
                .heading_rule(2, Color::srgb(0x2F2F2F), 6.0)
                .quote(t.quote_rule, 1.0, 15.0, t.quote_text)
                .table_cell_padding(8.0, 8.0),
            theme::ThemeName::Parchment => style
                .body_font(live_body_style(t, editor_size, spacing))
                .heading_font(1, scaled(TextStyle::new(30.0, 400.0).lh(40.0).family(serif)))
                .heading_font(2, scaled(TextStyle::new(23.0, 700.0).lh(32.0).family(serif)))
                .heading_font(3, scaled(TextStyle::new(20.0, 700.0).lh(28.0).family(serif)))
                .heading_rule(1, t.rule, 10.0),
            theme::ThemeName::Reed => style
                .body_font(live_body_style(t, editor_size, spacing))
                .heading_font(1, scaled(TextStyle::new(42.0, 800.0).lh(49.0)))
                .heading_font(2, scaled(TextStyle::new(30.0, 800.0).lh(40.0)))
                .heading_rule(1, Color::TRANSPARENT, 0.0)
                .heading_rule(2, Color::TRANSPARENT, 0.0),
            theme::ThemeName::Sky => style
                .body_font(live_body_style(t, editor_size, spacing))
                .heading_font(1, scaled(TextStyle::new(40.0, 400.0).lh(52.0).family(serif)))
                .heading_font(2, scaled(TextStyle::new(27.0, 400.0).lh(36.0).family(serif)))
                .heading_font(3, scaled(TextStyle::new(22.0, 400.0).lh(30.0).family(serif)))
                .heading_rule(1, Color::TRANSPARENT, 0.0)
                .heading_margin(2, 32.0, 24.0)
                .heading_margin(3, 42.0, 24.0),
            _ => style,
        }
    }
}

// ───────────────────────────── overlays ─────────────────────────────

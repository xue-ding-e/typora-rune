//! Editor, sidebar and preview palettes shared by the desktop controls.

use rune::tok::{Family, TextStyle};
use rune::Color;

fn srgb(hex: u32) -> Color {
    Color::srgb(hex)
}

fn rgba(hex: u32, alpha: f32) -> Color {
    Color::srgb(hex).alpha(alpha)
}

/// Theme identity is independent from whether the window uses dark chrome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ThemeName {
    #[default]
    GitHub,
    Newsprint,
    Night,
    Pixyll,
    Whitey,
    Pearl,
    Parchment,
    Ink,
    Reed,
    Sky,
}

impl ThemeName {
    pub const ALL: [Self; 5] = [Self::GitHub, Self::Newsprint, Self::Night, Self::Pixyll, Self::Whitey];
    pub const RUNE: [Self; 5] = [Self::Pearl, Self::Parchment, Self::Ink, Self::Reed, Self::Sky];

    pub const fn label(self) -> &'static str {
        match self {
            Self::GitHub => "GitHub",
            Self::Newsprint => "Newsprint",
            Self::Night => "Night",
            Self::Pixyll => "Pixyll",
            Self::Whitey => "Whitey",
            Self::Pearl => "素白",
            Self::Parchment => "暖纸",
            Self::Ink => "深墨",
            Self::Reed => "青苇",
            Self::Sky => "浅蓝",
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::GitHub => "github",
            Self::Newsprint => "newsprint",
            Self::Night => "night",
            Self::Pixyll => "pixyll",
            Self::Whitey => "whitey",
            Self::Pearl => "pearl",
            Self::Parchment => "parchment",
            Self::Ink => "ink",
            Self::Reed => "reed",
            Self::Sky => "sky",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        let id = value.strip_suffix(".css").unwrap_or(value);
        Self::ALL.into_iter().chain(Self::RUNE).find(|name| name.id().eq_ignore_ascii_case(id))
    }

    pub const fn dark(self) -> bool { matches!(self, Self::Night | Self::Ink) }

    pub const fn for_dark(dark: bool) -> Self {
        if dark { Self::Night } else { Self::GitHub }
    }

    pub const fn body_family(self) -> Family {
        match self {
            Self::GitHub => Family::Named("Open Sans, Clear Sans, Helvetica Neue, Helvetica, Arial, Microsoft YaHei UI"),
            Self::Newsprint => Family::Named("PT Serif, Times New Roman, Times, SimSun"),
            Self::Night => Family::Named("Helvetica Neue, Helvetica, Arial, Microsoft YaHei UI"),
            Self::Pixyll => Family::Named("Merriweather, PT Serif, Georgia, Times New Roman, STSong"),
            Self::Whitey => Family::Named("Vollkorn, Palatino, Times New Roman, SimSun"),
            Self::Parchment | Self::Sky => Family::Named("Georgia, Times New Roman, Liberation Serif"),
            Self::Reed => Family::Named("Georgia, Cambria, Liberation Serif"),
            _ => Family::Sans,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BodyFont {
    #[default]
    Theme,
    Sans,
    Serif,
    Mono,
}

impl BodyFont {
    pub const ALL: [Self; 4] = [Self::Theme, Self::Sans, Self::Serif, Self::Mono];
    pub const fn id(self) -> &'static str { match self { Self::Theme => "theme", Self::Sans => "sans", Self::Serif => "serif", Self::Mono => "mono" } }
    pub const fn label(self) -> &'static str { match self { Self::Theme => "跟随主题", Self::Sans => "无衬线", Self::Serif => "衬线", Self::Mono => "等宽" } }
    pub fn parse(value: &str) -> Option<Self> { Self::ALL.into_iter().find(|font| font.id() == value) }
    pub const fn family(self, theme: ThemeName) -> Family {
        match self { Self::Theme => theme.body_family(), Self::Sans => Family::Sans,
            Self::Serif => Family::Named("Georgia, Times New Roman, Liberation Serif"), Self::Mono => Family::SystemMono }
    }
    pub const fn css(self) -> Option<&'static str> { match self { Self::Theme => None, Self::Sans => Some("sans-serif"), Self::Serif => Some("Georgia, 'Times New Roman', 'Liberation Serif', serif"), Self::Mono => Some("monospace") } }
}

#[derive(Clone, Copy)]
pub struct Theme {
    pub name: ThemeName,
    pub body_font: BodyFont,
    pub dark: bool,
    pub editor_bg: Color,
    pub sidebar_bg: Color,
    pub menu_bg: Color,
    pub menu_text: Color,
    pub menu_panel: Color,
    pub menu_separator: Color,
    pub menu_disabled: Color,
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub menu_hover: Color,
    pub text: Color,
    pub heading: Color,
    pub strong: Color,
    pub muted: Color,
    pub link: Color,
    pub rule: Color,
    pub quote_rule: Color,
    pub quote_text: Color,
    pub inline_code_bg: Color,
    pub inline_code_text: Color,
    pub code_bg: Color,
    pub code_border: Color,
    pub code_text: Color,
    pub table_border: Color,
    pub table_head_fill: Color,
    pub table_head_text: Color,
    pub tab_active: Color,
    pub tab_inactive: Color,
    pub tab_underline: Color,
    pub file_text: Color,
    pub file_hover_bg: Color,
    pub file_active_bg: Color,
    pub file_active_text: Color,
    pub file_active_border: Color,
    pub folder_icon: Color,
    pub footer_text: Color,
    pub overlay_bg: Color,
    pub overlay_border: Color,
    pub overlay_hover: Color,
    pub overlay_text: Color,
    pub selection: Color,
    pub input_bg: Color,
}

fn rune_theme(dark: bool) -> Theme {
    if dark {
        Theme {
            name: ThemeName::Ink,
            body_font: BodyFont::Theme,
            dark,
            editor_bg: srgb(0x2D343B),
            sidebar_bg: srgb(0x262D34),
            menu_bg: srgb(0x1D242A),
            menu_text: srgb(0xFFFFFF),
            menu_panel: srgb(0x202930),
            menu_separator: srgb(0x44525D),
            menu_disabled: srgb(0x91A1AD),
            menu_hover: srgb(0x34434B),
            text: srgb(0xCCD7DC),
            heading: srgb(0xEDF3F3),
            strong: srgb(0xEDF3F3),
            muted: srgb(0x9DACB3),
            link: srgb(0x8BDBCC),
            rule: srgb(0x4A5A62),
            quote_rule: srgb(0x4A5A62),
            quote_text: srgb(0xACBBC2),
            inline_code_bg: rgba(0x000000, 0.16),
            inline_code_text: srgb(0xF2D4A6),
            code_bg: srgb(0x232B31),
            code_border: srgb(0x41515A),
            code_text: srgb(0xD4E1E6),
            table_border: srgb(0x4A5A62),
            table_head_fill: rgba(0x000000, 0.0),
            table_head_text: srgb(0xEDF3F3),
            tab_active: srgb(0xEBF6F6),
            tab_inactive: srgb(0xACBBC2),
            tab_underline: srgb(0x91DECC),
            file_text: srgb(0xCCD7DC),
            file_hover_bg: rgba(0xFFFFFF, 0.06),
            file_active_bg: srgb(0x193B40),
            file_active_text: srgb(0xFFFFFF),
            file_active_border: srgb(0x237871),
            folder_icon: srgb(0xE7AE74),
            footer_text: rgba(0xCCD7DC, 0.80),
            overlay_bg: srgb(0x223039),
            overlay_border: srgb(0x4B5B62),
            overlay_hover: srgb(0x34454D),
            overlay_text: srgb(0xE1EFF2),
            selection: srgb(0x336D82),
            input_bg: srgb(0x20282E),
        }
    } else {
        Theme {
            name: ThemeName::Pearl,
            body_font: BodyFont::Theme,
            dark,
            editor_bg: srgb(0xFFFFFF),
            sidebar_bg: srgb(0xF4F7F8),
            menu_bg: srgb(0xEFF4F5),
            menu_text: srgb(0x273B44),
            menu_panel: srgb(0xFFFFFF),
            menu_separator: srgb(0xD6DFE2),
            menu_disabled: srgb(0x6F7B80),
            menu_hover: srgb(0xDEEAEB),
            text: srgb(0x273B44),
            heading: srgb(0x273B44),
            strong: srgb(0x273B44),
            muted: srgb(0x5D7079),
            link: srgb(0x146F73),
            rule: srgb(0xDFE6E8),
            quote_rule: srgb(0xD4DFE1),
            quote_text: srgb(0x5D7079),
            inline_code_bg: srgb(0xF1F5F6),
            inline_code_text: srgb(0x273B44),
            code_bg: srgb(0xF1F5F6),
            code_border: srgb(0xD5DFE4),
            code_text: srgb(0x273B44),
            table_border: srgb(0xD4DFE1),
            table_head_fill: srgb(0xF1F5F6),
            table_head_text: srgb(0x273B44),
            tab_active: srgb(0x273B44),
            tab_inactive: rgba(0x273B44, 0.70),
            tab_underline: srgb(0x273B44),
            file_text: srgb(0x45565D),
            file_hover_bg: srgb(0xE6EFF0),
            file_active_bg: srgb(0xDDEDEB),
            file_active_text: srgb(0x113F43),
            file_active_border: srgb(0x237871),
            folder_icon: srgb(0xAC743D),
            footer_text: rgba(0x45565D, 0.75),
            overlay_bg: srgb(0xFFFFFF),
            overlay_border: srgb(0xD6DFE2),
            overlay_hover: srgb(0xDEEFEE),
            overlay_text: srgb(0x273B44),
            selection: srgb(0xB9E0DC),
            input_bg: srgb(0xF0F5F5),
        }
    }
}

/// The document, sidebar, popups and exports share the same palette. These
/// values stand alone and do not require a local Typora install at runtime.
fn github() -> Theme {
    Theme {
        name: ThemeName::GitHub,
        body_font: BodyFont::Theme,
        dark: false,
        editor_bg: Color::WHITE,
        sidebar_bg: srgb(0xFAFAFA),
        menu_bg: srgb(0xFAFAFA),
        menu_text: srgb(0x333333),
        menu_panel: Color::WHITE,
        menu_separator: srgb(0xE5E5E5),
        menu_disabled: srgb(0x999999),
        menu_hover: srgb(0xE6F0FE),
        text: srgb(0x333333),
        heading: srgb(0x333333),
        strong: srgb(0x333333),
        muted: srgb(0x777777),
        link: srgb(0x4183C4),
        rule: srgb(0xE7E7E7),
        quote_rule: srgb(0xDFE2E5),
        quote_text: srgb(0x777777),
        inline_code_bg: srgb(0xF3F4F4),
        inline_code_text: srgb(0x333333),
        code_bg: srgb(0xF8F8F8),
        code_border: srgb(0xE7EAED),
        code_text: srgb(0x333333),
        table_border: srgb(0xDFE2E5),
        table_head_fill: srgb(0xF8F8F8),
        table_head_text: srgb(0x333333),
        tab_active: srgb(0x333333),
        tab_inactive: srgb(0x777777),
        tab_underline: srgb(0x333333),
        file_text: srgb(0x777777),
        file_hover_bg: srgb(0xE6F0FE),
        file_active_bg: srgb(0xEEEEEE),
        file_active_text: srgb(0x333333),
        file_active_border: srgb(0x777777),
        folder_icon: srgb(0x777777),
        footer_text: srgb(0x777777),
        overlay_bg: Color::WHITE,
        overlay_border: srgb(0xD9D9D9),
        overlay_hover: srgb(0xE6F0FE),
        overlay_text: srgb(0x333333),
        selection: srgb(0xDAE3EA),
        input_bg: Color::WHITE,
    }
}

fn night() -> Theme {
    Theme {
        name: ThemeName::Night,
        body_font: BodyFont::Theme,
        dark: true,
        editor_bg: srgb(0x363B40),
        sidebar_bg: srgb(0x2E3033),
        menu_bg: srgb(0x1F1F1F),
        menu_text: Color::WHITE,
        menu_panel: srgb(0x1F1F1F),
        menu_separator: srgb(0x5E5E5E),
        menu_disabled: srgb(0x888888),
        menu_hover: srgb(0x3E3E3E),
        text: srgb(0xB8BFC6),
        heading: srgb(0xDEDEDE),
        strong: srgb(0xDEDEDE),
        muted: srgb(0x9DA2A6),
        link: srgb(0xE0E0E0),
        rule: srgb(0x474D54),
        quote_rule: srgb(0x474D54),
        quote_text: srgb(0x9DA2A6),
        inline_code_bg: rgba(0x000000, 0.05),
        inline_code_text: srgb(0xB8BFC6),
        code_bg: srgb(0x333333),
        code_border: Color::TRANSPARENT,
        code_text: srgb(0xB8BFC6),
        table_border: srgb(0x474D54),
        table_head_fill: Color::TRANSPARENT,
        table_head_text: srgb(0xDEDEDE),
        tab_active: srgb(0xEEEEEE),
        tab_inactive: srgb(0xB7B7B7),
        tab_underline: srgb(0xEEEEEE),
        file_text: srgb(0xB7B7B7),
        file_hover_bg: srgb(0x70717D),
        file_active_bg: srgb(0x222222),
        file_active_text: Color::WHITE,
        file_active_border: srgb(0x8D8DF0),
        folder_icon: srgb(0xB7B7B7),
        footer_text: rgba(0xB8BFC6, 0.8),
        overlay_bg: srgb(0x42464A),
        overlay_border: srgb(0x555555),
        overlay_hover: srgb(0x70717D),
        overlay_text: srgb(0xDEDEDE),
        selection: srgb(0x4A89DC),
        input_bg: srgb(0x333333),
    }
}

pub fn named_theme(name: ThemeName) -> Theme {
    let mut t = match name {
        ThemeName::Night => return night(),
        ThemeName::GitHub => return github(),
        ThemeName::Pixyll | ThemeName::Newsprint | ThemeName::Whitey => github(),
        _ => rune_theme(name.dark()),
    };
    t.name = name;
    match name {
        ThemeName::Newsprint => {
            t.editor_bg = srgb(0xF3F2EE);
            t.sidebar_bg = t.editor_bg;
            t.text = srgb(0x1F0909);
            t.heading = t.text;
            t.strong = t.text;
            t.link = srgb(0x065588);
            t.rule = srgb(0xC5C5C5);
            t.quote_rule = srgb(0xBABABA);
            t.quote_text = srgb(0x656565);
            t.inline_code_bg = srgb(0xDADADA);
            t.code_bg = t.inline_code_bg;
            t.code_text = t.text;
            t.inline_code_text = t.text;
            t.table_head_text = t.text;
            t.file_text = srgb(0x444444);
            t.file_active_bg = rgba(0x202B33, 0.63);
            t.file_active_text = Color::WHITE;
            t.selection = t.file_active_bg;
            t.input_bg = srgb(0xE5E5E5);
        }
        ThemeName::Pixyll => {
            t.link = srgb(0x463F5C);
            t.quote_rule = srgb(0x7A7A7A);
            t.quote_text = srgb(0x555555);
            t.code_bg = t.editor_bg;
            t.code_border = t.quote_rule;
            t.code_text = t.quote_rule;
            t.inline_code_text = t.code_text;
            t.table_border = t.text;
            t.table_head_fill = Color::TRANSPARENT;
        }
        ThemeName::Whitey => {
            t.link = srgb(0x2484C1);
            t.rule = srgb(0xDDDDDD);
            t.quote_rule = t.rule;
            t.quote_text = t.text;
            t.code_border = t.rule;
            t.inline_code_bg = t.editor_bg;
            t.code_bg = t.editor_bg;
            t.table_border = t.rule;
            t.table_head_fill = Color::TRANSPARENT;
        }
        ThemeName::Parchment => {
            t.editor_bg = srgb(0xFCF5E8);
            t.sidebar_bg = srgb(0xF3E8D6);
            t.text = srgb(0x493928);
            t.heading = srgb(0x38281C);
            t.strong = t.heading;
            t.link = srgb(0x91512C);
            t.rule = srgb(0xDECEB1);
            t.quote_rule = srgb(0xCBAC7B);
            t.quote_text = srgb(0x735638);
            t.code_bg = srgb(0xF1E5D1);
            t.input_bg = t.editor_bg;
        }
        ThemeName::Reed => {
            t.editor_bg = srgb(0xEFF7F2);
            t.sidebar_bg = srgb(0xDFEDE6);
            t.text = srgb(0x254438);
            t.heading = srgb(0x143C33);
            t.strong = t.heading;
            t.link = srgb(0x146B59);
            t.quote_rule = srgb(0x82AA96);
            t.quote_text = srgb(0x476358);
            t.rule = srgb(0xC9DED5);
            t.input_bg = t.editor_bg;
        }
        ThemeName::Sky => {
            t.editor_bg = srgb(0xF1F6FC);
            t.sidebar_bg = srgb(0xE5EEF7);
            t.text = srgb(0x263E59);
            t.heading = srgb(0x1F3450);
            t.strong = t.heading;
            t.link = srgb(0x305E97);
            t.rule = srgb(0xC9D7E8);
            t.quote_rule = srgb(0x9AAFC7);
            t.quote_text = srgb(0x51657E);
            t.code_bg = srgb(0xE6EDF7);
            t.input_bg = t.editor_bg;
        }
        _ => {}
    }
    t
}

// Windows chrome uses system UI faces. Explicit line boxes keep the tabs,
// filenames and small labels aligned at the common 125% display scale.
const fn ui_font(size: f32, weight: f32, line: f32) -> TextStyle {
    let style = TextStyle::new(size, weight).lh(line);
    if cfg!(target_os = "windows") {
        style.family(Family::Named("Segoe UI, Microsoft YaHei UI, Microsoft YaHei, Arial"))
    } else {
        style
    }
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
pub const FONT_MENU: TextStyle = ui_font(12.0, 400.0, 20.0);
pub const FONT_TAB: TextStyle = ui_font(14.0, 400.0, 20.0);
pub const FONT_TAB_ACTIVE: TextStyle = ui_font(14.0, 700.0, 20.0);
pub const FONT_FILE: TextStyle = ui_font(14.0, 400.0, 20.0);
pub const FONT_FILE_ACTIVE: TextStyle = ui_font(14.0, 700.0, 20.0);
pub const FONT_FILE_META: TextStyle = ui_font(12.0, 400.0, 16.0);
pub const FONT_FILE_SUMMARY: TextStyle = ui_font(13.0, 400.0, 18.0);
pub const FONT_SMALL: TextStyle = ui_font(12.0, 400.0, 16.0);
pub const FONT_OVERLAY: TextStyle = ui_font(13.0, 400.0, 18.0);
pub const FONT_STATUS: TextStyle = TextStyle::new(12.0, 400.0);

pub const HEADING_1: TextStyle = TextStyle::new(40.0, 400.0).lh(44.0).tracking(-1.5);
pub const HEADING_2: TextStyle = TextStyle::new(26.0, 700.0).lh(30.0).tracking(-1.0);
pub const HEADING_3: TextStyle = TextStyle::new(18.7, 700.0).lh(24.0).tracking(-1.0);
pub const HEADING_4: TextStyle = TextStyle::new(17.9, 400.0).lh(22.0);
pub const HEADING_5: TextStyle = TextStyle::new(15.5, 700.0).lh(20.0);
pub const HEADING_6: TextStyle = TextStyle::new(14.9, 400.0).lh(16.0);

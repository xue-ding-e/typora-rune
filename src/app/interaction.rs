//! Focus and keyboard routing shared by the desktop popup surfaces.
use super::*;
use rune::{Key, KeyEvent};

impl State {
    pub(crate) fn current_markdown(&self) -> std::borrow::Cow<'_, str> {
        if self.editing_block.is_some()
            && let Some((text, _)) = self.structural_source()
        {
            return std::borrow::Cow::Owned(text);
        }
        std::borrow::Cow::Borrowed(&self.doc().text.text)
    }

    pub(crate) fn open_word_count(&mut self, tx: &mut Tx) {
        self.dismiss_transient_menus();
        self.word_count_open = true;
        tx.focus_when_shown("word-count-close", false);
    }

    /// Only name mounted inputs. In particular, returning from a popup on a
    /// blank page must work before the first keystroke sets `writing_doc`.
    pub(crate) fn input_target(&self) -> Option<&'static str> {
        if self.find_open {
            Some("sidebar-find-input")
        } else if self.replace_open && self.last_find_was_replace {
            Some("replace-input")
        } else if self.find_bar_open {
            Some("find-input")
        } else if self.view_mode == ViewMode::Source {
            Some("source-editor")
        } else if self.editing_block.is_some() {
            Some("block-editor")
        } else if !self.read_only
            && (self.doc().text.text.is_empty() || self.writing_doc == Some(self.doc().id))
        {
            Some("writing-editor")
        } else {
            None
        }
    }

    pub(crate) fn restore_input_focus(&self, tx: &mut Tx) {
        if !self.has_blocking_overlay()
            && let Some(key) = self.input_target()
        {
            tx.focus(key, false);
        }
    }

    pub(crate) fn dismiss_popup(&mut self, tx: &mut Tx) {
        self.dismiss_transient_menus();
        self.restore_input_focus(tx);
        tx.instant();
    }

    pub(crate) fn window_focus_changed(&mut self, focused: bool, tx: &mut Tx) {
        if focused {
            return;
        }
        // Do not close a dialog (particularly an unsaved-document prompt)
        // or focus the document when its native file picker becomes active.
        if self.menu.is_some() || self.context_menu.is_some() || self.sidebar_menu_open {
            self.dismiss_popup(tx);
        }
        self.sidebar_hovered = false;
        self.footer_hint = None;
        self.resizing_sidebar = false;
    }

    /// Escape and the close button dismiss one layer, before any editor
    /// shortcut can end the underlying block or change the document.
    pub(crate) fn dismiss_dialog(&mut self, tx: &mut Tx) {
        if self.close_confirm.is_some() {
            self.cancel_close(tx);
        } else if self.link_dialog.is_some() {
            self.cancel_rich_link(tx);
        } else if self.emoji_open {
            self.close_emoji_picker(tx);
        } else if self.quick_open {
            self.close_quick();
        } else if self.settings_open {
            self.close_settings();
        } else if self.workspace_search_open {
            self.close_workspace_search();
        } else if self.word_count_open {
            self.word_count_open = false;
        } else if self.about_open {
            self.about_open = false;
        } else if self.properties_doc.is_some() {
            self.properties_doc = None;
        } else if self.image_create_prompt.is_some() {
            self.cancel_image_create();
        } else if self.revert_confirm.is_some() {
            self.cancel_revert();
        } else if self.delete_confirm.is_some() {
            self.cancel_delete();
        } else if self.rename_dialog.is_some() {
            self.cancel_rename();
        }
        self.restore_input_focus(tx);
    }

    pub(crate) fn find_input_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if ev.key == Key::Enter
            && ev.mods.shift
            && !ev.mods.alt
            && !ev.mods.ctrl
            && !ev.mods.cmd
            && self.find_query.preedit().is_none()
        {
            self.next_match(false, tx);
            return true;
        }
        false
    }

    /// Navigate results without moving focus out of the query. An IME, or
    /// a modified key used for text selection, keeps its own arrow events.
    pub(crate) fn result_key(&mut self, ev: &KeyEvent, tx: &mut Tx) -> bool {
        if ev.mods.ctrl
            || ev.mods.cmd
            || ev.mods.alt
            || ev.mods.shift
            || !matches!(ev.key, Key::Up | Key::Down | Key::PageUp | Key::PageDown)
        {
            return false;
        }
        let (prefix, count) = if self.quick_open && self.quick_query.preedit().is_none() {
            ("quick-hit", self.quick_open_results().len())
        } else if self.workspace_search_open && self.workspace_search_query.preedit().is_none() {
            ("search-hit", self.workspace_search_hits().len())
        } else {
            return false;
        };
        if count != 0 {
            let last = count - 1;
            self.result_index = match ev.key {
                Key::Up => self.result_index.saturating_sub(1),
                Key::Down => (self.result_index + 1).min(last),
                Key::PageUp => self.result_index.saturating_sub(6),
                Key::PageDown => (self.result_index + 6).min(last),
                _ => unreachable!(),
            };
            tx.scroll_into_view(format!("{prefix}-{}", self.result_index));
        }
        true
    }
}

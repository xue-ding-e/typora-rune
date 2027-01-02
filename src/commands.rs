use rune::{Key, KeyEvent, Tx};

use crate::app::{FormatAction, SettingsTab, State, ViewMode};

/// Source input is literal. Consume formatting chords in both dispatchers,
/// before the field's native bindings or the application's global shortcuts.
fn source_format_shortcut(s: &State, ev: &KeyEvent) -> bool {
    if s.view_mode != ViewMode::Source { return false; }
    if ev.mods.alt {
        return ev.mods.shift && !ev.mods.cmd && !ev.mods.ctrl
            && (matches!(ev.key, Key::Command('5' | '%'))
                || matches!(&ev.key, Key::Text(v) if v == "5" || v == "%"));
    }
    let keys = if ev.mods.shift { "kmiqx`~[]{}" } else { "biukmt0123456=-\\" };
    keys.chars().any(|key| ev.is_command(key))
}

/// Editor-specific bindings run before Rune's generic TextEdit shortcuts, so
/// menu actions and source/rich-editor keyboard actions share one dispatcher.
pub(crate) fn editor_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if s.has_blocking_overlay() { return false; }
    if source_format_shortcut(s, ev) { return true; }
    if s.view_mode == ViewMode::Live && !s.read_only {
        if ev.is_command('a') && !ev.mods.alt && !ev.mods.shift {
            s.select_live_document(tx);
            return true;
        }
        if ev.key == Key::Escape && s.editing_block.is_none() && !s.find_bar_open {
            return s.leave_writing(tx);
        }
        if !ev.mods.alt && !ev.mods.ctrl && !ev.mods.cmd
            && matches!(ev.key, Key::Up | Key::Down)
            && s.move_across_blocks(ev.key == Key::Down, ev.mods.shift, tx)
        {
            return true;
        }
    }
    // An armed rich-text style has no characters yet. The field's local
    // history cannot undo it, but our formatting checkpoint includes it.
    if !ev.mods.alt && (ev.is_command('z') || ev.is_command('y')) {
        return on_key(s, ev, tx);
    }
    if ev.key == Key::Escape && s.editing_block.is_some() && s.menu.is_none() && s.context_menu.is_none() {
        let composing = if s.active_block_is_rich() { s.block_visual.preedit().is_some() } else { s.block_edit.preedit().is_some() };
        if !composing { s.finish_block(tx); return true; }
        return false;
    }
    if !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && s.auto_pair_key(ev, tx) { return true; }
    if ev.is_command('c') && !ev.mods.shift && !ev.mods.alt && s.view_mode == ViewMode::Live
        && (s.active_block_is_rich() || s.writing_doc.is_some()) && s.has_copy_selection() { return s.edit_copy(tx); }
    let formatting = if ev.mods.shift {
        matches!(ev.key, Key::Command('[' | ']' | '{' | '}' | 'x' | 'q' | 'k' | 'm' | 'c' | 'v' | 'd' | '`' | '~'))
    } else if ev.mods.alt {
        false
    } else {
        matches!(ev.key, Key::Command('b' | 'i' | 'u' | 'm' | 'k' | 't' | 'd' | 'e' | 'l' | '[' | ']' | '0'..='6' | '=' | '-' | '\\'))
    };
    let zoom = ev.mods.shift && matches!(ev.key, Key::Command('=' | '+' | '-' | '_' | '0' | '9'));
    let strike = ev.mods.alt && ev.mods.shift && !ev.mods.ctrl && !ev.mods.cmd
        && (matches!(&ev.key, Key::Text(value) if value == "5" || value == "%")
            || matches!(ev.key, Key::Command('5' | '%')));
    let move_line = ev.mods.alt && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.shift
        && matches!(ev.key, Key::Up | Key::Down);
    let indent_tab = ev.key == Key::Tab && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && s.can_indent_list(!ev.mods.shift);
    if matches!(ev.key, Key::Home | Key::End) && (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.shift && !ev.mods.alt && s.jump_document_edge(ev.key == Key::End, tx) { return true; }
    if ev.is_command('j') && !ev.mods.shift && s.jump_to_document_selection(tx) { return true; }
    if ev.key == Key::Enter && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt {
        if ev.mods.shift && s.insert_live_line_break(tx) { return true; }
        if !ev.mods.shift && s.split_live_paragraph(tx) { return true; }
    }
    let table_delete = ev.key == Key::Backspace && ev.mods.shift && (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt && s.has_table_at_caret();
    if formatting || zoom || strike || move_line || indent_tab || table_delete || matches!(ev.key, Key::Function(8 | 9)) { on_key(s, ev, tx) } else { false }
}

pub(crate) fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    // Modal controls get first refusal. Never let unhandled Enter, Undo or
    // other global commands reach the document beneath a popup.
    if s.has_blocking_overlay() {
        if ev.key == Key::Escape {
            if s.menu.is_some() || s.context_menu.is_some() || s.sidebar_menu_open {
                s.dismiss_popup(tx);
            } else {
                s.dismiss_dialog(tx);
            }
        } else if ev.key == Key::Enter && s.link_dialog.is_some() {
            s.confirm_rich_link(tx);
        }
        return true;
    }
    if source_format_shortcut(s, ev) { return true; }
    if ev.is_command('a') && !ev.mods.shift && !ev.mods.alt && !s.find_bar_open && !s.find_open {
        s.menu_select_all(tx);
        return true;
    }
    if ev.key == Key::Enter && (ev.mods.cmd || ev.mods.ctrl) && s.writing_doc.is_some() {
        s.writing_doc = None;
        tx.blur();
        return true;
    }
    if ev.key == Key::Enter && (ev.mods.cmd || ev.mods.ctrl) && s.editing_block.is_some() {
        s.finish_block(tx);
        return true;
    }
    if ev.is_command('z') {
        let handled = if ev.mods.shift { s.redo(tx) } else { s.undo(tx) };
        if handled {
            return true;
        }
        return false;
    }
    if ev.is_command('y') {
        if s.redo(tx) {
            return true;
        }
        return false;
    }
    if ev.key == Key::Escape {
        if s.find_open || s.find_bar_open {
            s.dismiss_sidebar_find(tx);
            return true;
        }
        if s.editing_block.is_some() {
            // Esc dismisses the edit surface; it is not a data-discard command.
            let composing = if s.active_block_is_rich() { s.block_visual.preedit().is_some() } else { s.block_edit.preedit().is_some() };
            if composing { return false; }
            s.finish_block(tx);
            return true;
        }
        return false;
    }
    if matches!(ev.key, Key::Home | Key::End) && (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.shift && !ev.mods.alt && s.jump_document_edge(ev.key == Key::End, tx) { return true; }
    if ev.is_command('j') && !ev.mods.shift && s.jump_to_document_selection(tx) { return true; }
    if ev.mods.alt && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.shift
        && matches!(ev.key, Key::Up | Key::Down)
    {
        s.move_selected_lines(ev.key == Key::Down, tx);
        return true;
    }
    if ev.key == Key::Function(8) {
        s.toggle_focus_mode(tx);
        return true;
    }
    if ev.key == Key::Function(9) {
        s.toggle_typewriter_mode(tx);
        return true;
    }
    if ev.key == Key::Function(11) {
        tx.toggle_full_screen();
        return true;
    }
    if ev.key == Key::Tab && ev.mods.ctrl && !ev.mods.shift {
        s.next_document(tx);
        return true;
    }
    if ev.key == Key::Function(3) {
        if !s.find_bar_open {
            s.open_find(tx, false);
        }
        if !s.find_query.text.is_empty() {
            s.next_match(!ev.mods.shift, tx);
        }
        return true;
    }
    if ev.is_command('o') {
        if ev.mods.shift {
            s.open_folder_dialog(tx);
        } else {
            s.open_dialog(tx);
        }
        return true;
    }
    if !ev.mods.shift && (ev.is_command('e') || ev.is_command('l')) && s.has_table_at_caret() {
        return s.select_table_range(ev.is_command('l'), tx);
    }
    if ev.key == Key::Backspace && ev.mods.shift && (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt && s.has_table_at_caret() {
        s.edit_table(crate::app::TableAction::DeleteRow, tx);
        return true;
    }
    if ev.is_command('d') && !ev.mods.alt {
        if ev.mods.shift { s.delete_range("word", tx); return true; }
        return s.select_current_word();
    }
    if !ev.mods.shift && (ev.is_command('[') || ev.is_command(']')) {
        return s.indent_list(ev.is_command('['), tx);
    }
    if ev.key == Key::Tab && !ev.mods.ctrl && !ev.mods.cmd && !ev.mods.alt && s.can_indent_list(!ev.mods.shift) {
        return s.indent_list(!ev.mods.shift, tx);
    }
    if ev.is_command('v') && ev.mods.shift {
        s.paste_as_plain_text(tx);
        return true;
    }
    if ev.is_command('c') && !ev.mods.shift && !ev.mods.alt && s.has_copy_selection() && s.view_mode == crate::app::ViewMode::Live && !s.find_bar_open {
        return s.edit_copy(tx);
    }
    if ev.is_command('c') && ev.mods.shift {
        return s.edit_copy_as_markdown(tx);
    }
    if ev.is_command('e') && ev.mods.shift {
        s.export_dialog(tx);
        return true;
    }
    if ev.mods.shift && (ev.is_command('=') || ev.is_command('+')) {
        s.zoom_typography(1.0);
        return true;
    }
    if ev.mods.shift && (ev.is_command('-') || ev.is_command('_')) {
        s.zoom_typography(-1.0);
        return true;
    }
    if ev.mods.shift && (ev.is_command('0') || ev.is_command('9')) {
        s.reset_typography();
        return true;
    }
    if ev.is_command(',') {
        s.open_settings(SettingsTab::General);
        return true;
    }
    #[cfg(not(target_os = "macos"))]
    if ev.mods.alt && ev.mods.shift && !ev.mods.ctrl && !ev.mods.cmd
        && (matches!(&ev.key, Key::Text(value) if value.eq_ignore_ascii_case("p"))
            || matches!(ev.key, Key::Command('p')))
    {
        s.print_preview(tx);
        return true;
    }
    if ev.is_command('p') && ev.mods.shift {
        s.export_pdf_dialog(tx);
        return true;
    }
    if ev.is_command('p') && !ev.mods.shift {
        s.open_quick(tx);
        return true;
    }
    if ev.is_command('i') && ev.mods.shift {
        s.insert_image_dialog(tx);
        return true;
    }
    if ev.is_command('s') {
        if ev.mods.shift {
            s.save_as(tx);
        } else {
            s.save(tx);
        }
        return true;
    }
    if ev.is_command('n') {
        if ev.mods.shift {
            s.open_new_window();
        } else {
            s.new_doc(tx);
        }
        return true;
    }
    if ev.is_command('w') && !ev.mods.shift {
        s.request_close_active(tx);
        return true;
    }
    if ev.is_command('/') {
        s.toggle_source(tx);
        return true;
    }
    if ev.is_command('l') && ev.mods.shift {
        s.toggle_sidebar();
        return true;
    }
    if ev.is_command('t') && ev.mods.shift {
        s.reopen_closed_file(tx);
        return true;
    }
    if ev.mods.shift {
        let tree = ev.is_command('3') || ev.is_command('#');
        if ev.is_command('1') || ev.is_command('!') {
            s.show_outline();
            return true;
        }
        if ev.is_command('2') || ev.is_command('@') || tree {
            s.show_file_view(tree);
            return true;
        }
    }
    // On desktop Rune may deliver Alt+Shift+5 as a text key (%), since
    // the chord has no primary command modifier.
    #[cfg(not(target_os = "macos"))]
    if ev.mods.alt && ev.mods.shift && !ev.mods.ctrl && !ev.mods.cmd
        && (matches!(&ev.key, Key::Text(value) if value == "5" || value == "%")
            || matches!(ev.key, Key::Command('5') | Key::Command('%')))
    {
        s.apply_format(FormatAction::Strikethrough, tx);
        return true;
    }
    #[cfg(target_os = "macos")]
    if ev.is_command('f') && ev.mods.alt && !ev.mods.shift {
        // macOS keeps Cmd+H for Hide Application; Replace uses the familiar
        // Option+Cmd+F chord instead.
        s.open_find(tx, true);
        return true;
    }
    if ev.is_command('f') {
        if ev.mods.shift {
            s.open_workspace_search(tx, None);
        } else {
            s.open_find(tx, false);
        }
        return true;
    }
    #[cfg(not(target_os = "macos"))]
    if ev.is_command('h') && !ev.mods.shift {
        s.open_find(tx, true);
        return true;
    }
    if ev.mods.shift {
        let action = match ev.key {
            Key::Command('q') => Some(FormatAction::Quote),
            Key::Command('k') => Some(FormatAction::CodeBlock),
            Key::Command('m') => Some(FormatAction::MathBlock),
            Key::Command('[') | Key::Command('{') => Some(FormatAction::NumberedList),
            Key::Command(']') | Key::Command('}') => Some(FormatAction::BulletList),
            Key::Command('x') => Some(FormatAction::TaskList),
            Key::Command('`') | Key::Command('~') => Some(FormatAction::InlineCode),
            _ => None,
        };
        if let Some(action) = action {
            s.apply_format(action, tx);
            return true;
        }
        return false;
    }
    let action = if ev.is_command('0') {
        Some(FormatAction::Paragraph)
    } else if ev.is_command('=') {
        Some(FormatAction::IncreaseHeading)
    } else if ev.is_command('-') {
        Some(FormatAction::DecreaseHeading)
    } else if ev.is_command('t') {
        Some(FormatAction::Table)
    } else if ev.is_command('\\') {
        Some(FormatAction::ClearFormat)
    } else if ev.is_command('b') {
        Some(FormatAction::Bold)
    } else if ev.is_command('i') {
        Some(FormatAction::Italic)
    } else if ev.is_command('u') {
        Some(FormatAction::Underline)
    } else if ev.is_command('m') {
        Some(FormatAction::InlineMath)
    } else if ev.is_command('k') {
        Some(FormatAction::Link)
    } else if ev.is_command('1') {
        Some(FormatAction::Heading(1))
    } else if ev.is_command('2') {
        Some(FormatAction::Heading(2))
    } else if ev.is_command('3') {
        Some(FormatAction::Heading(3))
    } else if ev.is_command('4') {
        Some(FormatAction::Heading(4))
    } else if ev.is_command('5') {
        Some(FormatAction::Heading(5))
    } else if ev.is_command('6') {
        Some(FormatAction::Heading(6))
    } else {
        None
    };
    if let Some(action) = action {
        s.apply_format(action, tx);
        return true;
    }
    false
}

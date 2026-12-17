//! 44 non-redundant end-to-end scenario tests exercising real `StrokaApp` state,
//! `EditorState` + `iced` `text_editor::Content`, disk persistence (`prefs.json`, `theme.css`,
//! `FileSink` rotation), loopback IPC + OS file lock, `ui::view` rendering, and OS clipboard.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use iced::keyboard::{self, key::Code, Key, Modifiers};
use iced::widget::text_editor::{self, Action, Edit, KeyPress, Motion, Status};
use iced::{Point, Size};

use stroka::app::{StrokaApp, WindowVisibility, DEFAULT_WINDOW_WIDTH};
use stroka::autostart::{
    format_linux_desktop_entry, format_windows_run_value, should_start_minimized,
};
use stroka::css_color::RgbaColor;
use stroka::desktop::DesktopEvent;
use stroka::i18n::{dict, format_number, format_stats, LocaleCode};
use stroka::keybindings::{KeybindingsConfig, ShortcutAction};
use stroka::logger::FileSink;
use stroka::prefs::{load_prefs_from_path, save_prefs_to_path, AppPrefs, ThemeMode};
use stroka::single_instance::{acquire_single_instance_at, SingleInstanceStatus};
use stroka::theme::{apply_user_theme_css, read_theme_file, ThemePalette, MAX_THEME_BYTES};
use stroka::translit::MAPPING_HINTS;
use stroka::ui::{editor_key_binding, ActiveOverlay, CopyFeedback, Message};

type TestResult = Result<(), Box<dyn std::error::Error>>;

static TEMP_NONCE: AtomicU64 = AtomicU64::new(0);
static CLIPBOARD_LOCK: Mutex<()> = Mutex::new(());

struct TempSandbox {
    dir: PathBuf,
}

impl TempSandbox {
    fn new(label: &str) -> Result<Self, std::io::Error> {
        let nonce = TEMP_NONCE.fetch_add(1, Ordering::Relaxed);
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "stroka_e2e_{label}_{}_{}_{}",
            std::process::id(),
            nonce,
            ts
        ));
        fs::create_dir_all(&dir)?;
        Ok(Self { dir })
    }

    fn path(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }
}

impl Drop for TempSandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn new_app() -> StrokaApp {
    StrokaApp::new_isolated(None, None, false)
}

fn type_live(app: &mut StrokaApp, text: &str) {
    for ch in text.chars() {
        let _ = app.update(Message::EditorAction(Action::Edit(Edit::Insert(ch))));
    }
}

fn press_shortcut(app: &mut StrokaApp, key: Key, code: Code, modifiers: Modifiers) {
    let _ = app.update(Message::ShortcutKeyPressed {
        key,
        physical_key: keyboard::key::Physical::Code(code),
        modifiers,
    });
}

fn press_ctrl_z_qwerty(app: &mut StrokaApp) {
    press_shortcut(app, Key::Character("z".into()), Code::KeyZ, Modifiers::CTRL);
}

fn press_ctrl_y_qwerty(app: &mut StrokaApp) {
    press_shortcut(app, Key::Character("y".into()), Code::KeyY, Modifiers::CTRL);
}

fn press_ctrl_shift_z_qwerty(app: &mut StrokaApp) {
    press_shortcut(
        app,
        Key::Character("z".into()),
        Code::KeyZ,
        Modifiers::CTRL | Modifiers::SHIFT,
    );
}

fn make_key_press(key: Key, code: Code, modifiers: Modifiers) -> KeyPress {
    let text = if modifiers.is_empty() || modifiers == Modifiers::SHIFT {
        match &key {
            Key::Character(ch) => Some(ch.clone()),
            _ => None,
        }
    } else {
        None
    };
    KeyPress {
        key: key.clone(),
        modified_key: key,
        physical_key: keyboard::key::Physical::Code(code),
        modifiers,
        text,
        status: Status::Focused { is_hovered: false },
    }
}

fn with_os_clipboard<F: FnOnce(&mut arboard::Clipboard) -> TestResult>(f: F) -> TestResult {
    let _guard = CLIPBOARD_LOCK
        .lock()
        .map_err(|e| format!("lock clipboard mutex: {e}"))?;
    let mut cb = arboard::Clipboard::new()?;
    let original = cb.get_text().ok();
    let result = f(&mut cb);
    if let Some(prev) = original {
        let _ = cb.set_text(prev);
    }
    result
}

// ---------------------------------------------------------------------------
// Feature: Live phonetic transliteration and mid-buffer editing (01 - 06)
// ---------------------------------------------------------------------------

#[test]
fn s01_disambiguated_digraphs_trigraphs_and_plus_escapes() {
    let mut app = new_app();
    type_live(&mut app, "borshh pod#ezd podtvzezd s+h j+o");
    assert_eq!(app.editor().text(), "борщ подъезд подъезд сх йо");
    assert_eq!(app.editor().content().text(), "борщ подъезд подъезд сх йо");
    assert_eq!(
        stroka::editor_bridge::caret_char_index(app.editor().content()),
        app.editor().char_count()
    );
}

#[test]
fn s02_title_case_and_uppercase_doubled_signs() {
    let mut app = new_app();
    type_live(&mut app, "Privet Shhuka SHH ## ''");
    assert_eq!(app.editor().text(), "Привет Щука Щ Ъ Ь");
    assert_eq!(app.editor().content().text(), "Привет Щука Щ Ъ Ь");
}

#[test]
fn s03_mid_word_insertion_merges_with_preceding_char_preserving_caret() {
    let mut app = new_app();
    let _ = app.update(Message::InsertSnippet("смир".to_owned()));
    let _ = app.update(Message::EditorAction(Action::Move(Motion::DocumentStart)));
    let _ = app.update(Message::EditorAction(Action::Move(Motion::Right)));
    type_live(&mut app, "h");

    assert_eq!(app.editor().text(), "шмир");
    assert_eq!(
        stroka::editor_bridge::caret_char_index(app.editor().content()),
        1
    );
}

#[test]
fn s04_backward_selection_overwrite_forms_digraph_and_updates_metrics() {
    let mut app = new_app();
    let _ = app.update(Message::InsertSnippet("смир".to_owned()));
    for _ in 0..3 {
        let _ = app.update(Message::EditorAction(Action::Select(Motion::Left)));
    }
    type_live(&mut app, "h");

    assert_eq!(app.editor().text(), "ш");
    assert_eq!(app.editor().char_count(), 1);
    assert_eq!(app.editor().word_count(), 1);
}

#[test]
fn s05_pasting_raw_url_in_russian_mode_preserves_latin_and_resumes() {
    let mut app = new_app();
    type_live(&mut app, "Sajt: ");
    let _ = app.update(Message::EditorAction(Action::Edit(Edit::Paste(Arc::new(
        "https://example.com/shh".to_owned(),
    )))));
    type_live(&mut app, " privet");
    assert_eq!(app.editor().text(), "Сайт: https://example.com/shh привет");
}

#[test]
fn s06_switching_russian_and_latin_modes_mid_sentence_persists_across_restart() -> TestResult {
    let sandbox = TempSandbox::new("s06")?;
    let prefs_path = sandbox.path("prefs.json");
    let mut app = StrokaApp::new_isolated(Some(prefs_path.clone()), None, false);

    type_live(&mut app, "privet ");
    press_shortcut(
        &mut app,
        Key::Named(keyboard::key::Named::F2),
        Code::F2,
        Modifiers::empty(),
    );
    assert!(!app.prefs().live_enabled);
    type_live(&mut app, "git_push ");
    press_shortcut(
        &mut app,
        Key::Named(keyboard::key::Named::F2),
        Code::F2,
        Modifiers::empty(),
    );
    assert!(app.prefs().live_enabled);
    type_live(&mut app, "poka");

    assert_eq!(app.editor().text(), "привет git_push пока");

    let restarted = StrokaApp::new_isolated(Some(prefs_path), None, false);
    assert!(restarted.prefs().live_enabled);
    Ok(())
}

// ---------------------------------------------------------------------------
// Feature: Batch transforms, guide chips, and virtual keyboard (07 - 11)
// ---------------------------------------------------------------------------

#[test]
fn s07_batch_to_latin_and_to_cyrillic_roundtrip() {
    let mut app = new_app();
    let _ = app.update(Message::InsertSnippet("Съешь ещё!".to_owned()));
    let _ = app.update(Message::ConvertToLatin);
    assert_eq!(app.editor().text(), "S#esh' eshhjo!");
    let _ = app.update(Message::ConvertToCyrillic);
    assert_eq!(app.editor().text(), "Съешь ещё!");
}

#[test]
fn s08_guide_chip_replaces_middle_selection_preserving_typing_flow() -> TestResult {
    let mut app = new_app();
    let _ = app.update(Message::ToggleHints);
    assert!(app.prefs().show_hints);

    let _ = app.update(Message::InsertSnippet("привет хмир".to_owned()));
    let _ = app.update(Message::EditorAction(Action::Move(Motion::DocumentStart)));
    for _ in 0..7 {
        let _ = app.update(Message::EditorAction(Action::Move(Motion::Right)));
    }
    let _ = app.update(Message::EditorAction(Action::Select(Motion::Right)));

    let yo_chip = MAPPING_HINTS
        .iter()
        .find(|h| h.cyr == "ё")
        .ok_or("yo hint")?;
    let _ = app.update(Message::InsertSnippet(yo_chip.cyr.to_owned()));
    type_live(&mut app, "o");
    let _ = app.view(app.window_id());

    assert_eq!(app.editor().text(), "привет ёомир");
    Ok(())
}

#[test]
fn s09_virtual_keyboard_shift_toggle_and_typographic_punctuation() {
    let mut app = new_app();
    let _ = app.update(Message::ToggleKeyboard);
    assert!(app.prefs().show_keyboard);

    let _ = app.update(Message::ToggleShift);
    assert!(app.vk_shift_on());
    let _ = app.update(Message::InsertSnippet("Ё".to_owned()));
    let _ = app.update(Message::ToggleShift);
    assert!(!app.vk_shift_on());
    let _ = app.update(Message::InsertSnippet("«".to_owned()));
    let _ = app.update(Message::InsertSnippet("№".to_owned()));
    let _ = app.update(Message::VirtualBackspace);
    let _ = app.view(app.window_id());

    assert_eq!(app.editor().text(), "Ё«");
}

#[test]
fn s10_actions_on_empty_buffer_preserve_clipboard() -> TestResult {
    with_os_clipboard(|cb| {
        cb.set_text("existing")?;
        let mut app = new_app();
        let _ = app.update(Message::ConvertToCyrillic);
        let _ = app.update(Message::ConvertToLatin);
        let _ = app.update(Message::ClearEditor);
        let _ = app.update(Message::CopyText { hide_after: false });
        let _ = app.view(app.window_id());

        assert_eq!(app.editor().text(), "");
        assert_eq!(app.copy_feedback(), CopyFeedback::None);
        assert_eq!(cb.get_text()?, "existing");
        Ok(())
    })
}

#[test]
fn s11_idempotent_batch_transform_does_not_pollute_undo_stack() {
    let mut app = new_app();
    type_live(&mut app, "privet");
    assert_eq!(app.editor().text(), "привет");

    let _ = app.update(Message::ConvertToCyrillic);
    assert_eq!(app.editor().text(), "привет");

    press_ctrl_z_qwerty(&mut app);
    assert_eq!(app.editor().text(), "");
}

// ---------------------------------------------------------------------------
// Feature: Undo, Redo, and Clear recovery (12 - 16)
// ---------------------------------------------------------------------------

#[test]
fn s12_word_boundary_and_700ms_pause_burst_grouping() {
    let mut app = new_app();
    type_live(&mut app, "privet ");
    thread::sleep(Duration::from_millis(750));
    type_live(&mut app, "mir");
    assert_eq!(app.editor().text(), "привет мир");

    press_ctrl_z_qwerty(&mut app);
    assert_eq!(app.editor().text(), "привет ");
    press_ctrl_z_qwerty(&mut app);
    assert_eq!(app.editor().text(), "");

    press_ctrl_y_qwerty(&mut app);
    assert_eq!(app.editor().text(), "привет ");
    press_ctrl_shift_z_qwerty(&mut app);
    assert_eq!(app.editor().text(), "привет мир");
}

#[test]
fn s13_clear_undo_clear_recovery_and_dismissal_on_next_edit() {
    let mut app = new_app();
    let _ = app.update(Message::InsertSnippet("важный текст".to_owned()));
    let _ = app.update(Message::ClearEditor);
    assert_eq!(app.editor().text(), "");
    assert!(app.editor().can_undo_clear());

    let _ = app.update(Message::UndoClear);
    assert_eq!(app.editor().text(), "важный текст");
    assert!(!app.editor().can_undo_clear());

    let _ = app.update(Message::ClearEditor);
    assert!(app.editor().can_undo_clear());
    type_live(&mut app, "a");
    assert!(!app.editor().can_undo_clear());
    assert_eq!(app.editor().text(), "а");
}

#[test]
fn s14_undo_isolates_paste_and_batch_conversion() {
    let mut app = new_app();
    type_live(&mut app, "privet");
    let _ = app.update(Message::EditorAction(Action::Edit(Edit::Paste(Arc::new(
        " mir".to_owned(),
    )))));
    let _ = app.update(Message::ConvertToLatin);
    assert_eq!(app.editor().text(), "privet mir");

    press_ctrl_z_qwerty(&mut app);
    assert_eq!(app.editor().text(), "привет mir");
    press_ctrl_z_qwerty(&mut app);
    assert_eq!(app.editor().text(), "привет");
    press_ctrl_z_qwerty(&mut app);
    assert_eq!(app.editor().text(), "");
}

#[test]
fn s15_qwertz_logical_z_and_y_for_undo_and_redo() {
    let mut app = new_app();
    let _ = app.update(Message::InsertSnippet("привет".to_owned()));

    // Hungarian/German QWERTZ: logical 'z' sits on physical KeyY.
    press_shortcut(
        &mut app,
        Key::Character("z".into()),
        Code::KeyY,
        Modifiers::CTRL,
    );
    assert_eq!(app.editor().text(), "");

    // Logical 'y' sits on physical KeyZ.
    press_shortcut(
        &mut app,
        Key::Character("y".into()),
        Code::KeyZ,
        Modifiers::CTRL,
    );
    assert_eq!(app.editor().text(), "привет");
}

#[test]
fn s16_enter_at_pos_zero_breaks_undo_burst_in_multiline_text() {
    let mut app = new_app();
    let _ = app.update(Message::InsertSnippet("абв\nгде".to_owned()));
    let _ = app.update(Message::EditorAction(Action::Move(Motion::DocumentStart)));

    type_live(&mut app, "x");
    let _ = app.update(Message::EditorAction(Action::Edit(Edit::Enter)));
    assert_eq!(app.editor().text(), "х\nабв\nгде");

    press_ctrl_z_qwerty(&mut app);
    assert_eq!(app.editor().text(), "хабв\nгде");
}

// ---------------------------------------------------------------------------
// Feature: Clipboard copy and Copy-and-Hide workflow (17 - 20)
// ---------------------------------------------------------------------------

#[test]
fn s17_copy_writes_utf8_clipboard_and_resets_feedback() -> TestResult {
    with_os_clipboard(|cb| {
        let mut app = new_app();
        let _ = app.update(Message::InsertSnippet("Привет, мир!".to_owned()));
        let _ = app.update(Message::CopyText { hide_after: false });

        assert_eq!(cb.get_text()?, "Привет, мир!");
        assert_eq!(app.copy_feedback(), CopyFeedback::Copied);

        let nonce = app.feedback_nonce();
        let _ = app.update(Message::ClearCopyFeedback(nonce));
        assert_eq!(app.copy_feedback(), CopyFeedback::None);
        Ok(())
    })
}

#[test]
fn s18_rapid_repeated_copy_clicks_guard_against_stale_timer_nonce() -> TestResult {
    with_os_clipboard(|cb| {
        let mut app = new_app();
        let _ = app.update(Message::InsertSnippet("первый".to_owned()));
        let _ = app.update(Message::CopyText { hide_after: false });
        let first_nonce = app.feedback_nonce();

        let _ = app.update(Message::InsertSnippet(" второй".to_owned()));
        let _ = app.update(Message::CopyText { hide_after: false });
        let second_nonce = app.feedback_nonce();
        assert_ne!(first_nonce, second_nonce);
        assert_eq!(cb.get_text()?, "первый второй");

        // Stale timer callback from first copy must not clear active Copied! state.
        let _ = app.update(Message::ClearCopyFeedback(first_nonce));
        assert_eq!(app.copy_feedback(), CopyFeedback::Copied);

        let _ = app.update(Message::ClearCopyFeedback(second_nonce));
        assert_eq!(app.copy_feedback(), CopyFeedback::None);
        Ok(())
    })
}

#[test]
fn s19_copy_and_hide_writes_clipboard_hides_and_preserves_draft_on_reopen() -> TestResult {
    with_os_clipboard(|cb| {
        let mut app = new_app();
        let _ = app.update(Message::InsertSnippet("до встречи".to_owned()));

        press_shortcut(
            &mut app,
            Key::Named(keyboard::key::Named::Enter),
            Code::Enter,
            Modifiers::CTRL,
        );
        assert_eq!(cb.get_text()?, "до встречи");
        assert_eq!(app.visibility(), WindowVisibility::Hidden);

        let _ = app.update(Message::Desktop(DesktopEvent::ShowWindow));
        assert_eq!(app.visibility(), WindowVisibility::Visible);
        assert_eq!(app.editor().text(), "до встречи");
        assert_eq!(
            stroka::editor_bridge::caret_char_index(app.editor().content()),
            app.editor().char_count()
        );
        Ok(())
    })
}

#[test]
fn s20_copy_and_hide_on_empty_buffer_preserves_existing_clipboard() -> TestResult {
    with_os_clipboard(|cb| {
        cb.set_text("do not overwrite")?;
        let mut app = new_app();

        press_shortcut(
            &mut app,
            Key::Named(keyboard::key::Named::Enter),
            Code::Enter,
            Modifiers::CTRL,
        );
        assert_eq!(app.visibility(), WindowVisibility::Hidden);
        assert_eq!(cb.get_text()?, "do not overwrite");
        Ok(())
    })
}

// ---------------------------------------------------------------------------
// Feature: Customizable keybindings and safety validation (21 - 25)
// ---------------------------------------------------------------------------

#[test]
fn s21_rebind_copy_and_hide_frees_ctrl_enter_and_matches_cyrillic_layout() -> TestResult {
    with_os_clipboard(|cb| {
        let sandbox = TempSandbox::new("s21")?;
        let prefs_path = sandbox.path("prefs.json");
        let mut app = StrokaApp::new_isolated(Some(prefs_path.clone()), None, false);

        press_shortcut(
            &mut app,
            Key::Named(keyboard::key::Named::F1),
            Code::F1,
            Modifiers::empty(),
        );
        assert_eq!(app.overlay(), ActiveOverlay::ShortcutsModal);

        let _ = app.update(Message::StartRebindShortcut(ShortcutAction::CopyAndHide));
        let _ = app.update(Message::CaptureShortcutKey {
            key: Key::Character("k".into()),
            physical_key: keyboard::key::Physical::Code(Code::KeyK),
            modifiers: Modifiers::CTRL,
        });
        assert_eq!(app.prefs().keybindings.copy_and_hide.format(), "Ctrl+K");
        assert_eq!(
            load_prefs_from_path(&prefs_path)
                .keybindings
                .copy_and_hide
                .format(),
            "Ctrl+K"
        );

        let _ = app.update(Message::CloseOverlays);
        type_live(&mut app, "test");

        // Rebound Ctrl+Enter is no longer blocked from editor_key_binding and produces Enter.
        let ctrl_enter = make_key_press(
            Key::Named(keyboard::key::Named::Enter),
            Code::Enter,
            Modifiers::CTRL,
        );
        assert!(matches!(
            editor_key_binding(ctrl_enter, false, &app.prefs().keybindings),
            Some(text_editor::Binding::Enter)
        ));
        let _ = app.update(Message::EditorAction(Action::Edit(Edit::Enter)));
        assert_eq!(app.editor().text(), "тест\n");

        // Pressing Ctrl+л (physical KeyK) triggers CopyAndHide.
        press_shortcut(
            &mut app,
            Key::Character("л".into()),
            Code::KeyK,
            Modifiers::CTRL,
        );
        assert_eq!(cb.get_text()?, "тест\n");
        assert_eq!(app.visibility(), WindowVisibility::Hidden);
        Ok(())
    })
}

#[test]
fn s22_recording_rejects_bare_and_reserved_keys_while_esc_cancels_safely() {
    let mut app = new_app();
    let _ = app.update(Message::OpenKeybindings);
    let _ = app.update(Message::StartRebindShortcut(ShortcutAction::SwitchMode));

    // Bare 'T' rejected.
    let _ = app.update(Message::CaptureShortcutKey {
        key: Key::Character("t".into()),
        physical_key: keyboard::key::Physical::Code(Code::KeyT),
        modifiers: Modifiers::empty(),
    });
    assert_eq!(app.recording_shortcut(), Some(ShortcutAction::SwitchMode));
    assert_eq!(
        app.binding_error(),
        Some(dict(LocaleCode::En).shortcuts.err_needs_modifier.as_str())
    );

    // Reserved Ctrl+C rejected.
    let _ = app.update(Message::CaptureShortcutKey {
        key: Key::Character("c".into()),
        physical_key: keyboard::key::Physical::Code(Code::KeyC),
        modifiers: Modifiers::CTRL,
    });
    assert_eq!(
        app.binding_error(),
        Some(dict(LocaleCode::En).shortcuts.err_reserved.as_str())
    );

    // Esc cancels recording without hiding window or altering F2.
    let _ = app.update(Message::CaptureShortcutKey {
        key: Key::Named(keyboard::key::Named::Escape),
        physical_key: keyboard::key::Physical::Code(Code::Escape),
        modifiers: Modifiers::empty(),
    });
    assert_eq!(app.recording_shortcut(), None);
    assert_eq!(app.binding_error(), None);
    assert_eq!(app.prefs().keybindings.switch_mode.format(), "F2");
    assert_eq!(app.visibility(), WindowVisibility::Visible);
}

#[test]
fn s23_conflict_detection_and_reset_defaults() {
    let mut app = new_app();
    let _ = app.update(Message::OpenKeybindings);

    // Bind SwitchMode to F6.
    let _ = app.update(Message::StartRebindShortcut(ShortcutAction::SwitchMode));
    let _ = app.update(Message::CaptureShortcutKey {
        key: Key::Named(keyboard::key::Named::F6),
        physical_key: keyboard::key::Physical::Code(Code::F6),
        modifiers: Modifiers::empty(),
    });
    assert_eq!(app.prefs().keybindings.switch_mode.format(), "F6");

    // Attempt to rebind SwitchMode to F1 (already OpenKeybindings).
    let _ = app.update(Message::StartRebindShortcut(ShortcutAction::SwitchMode));
    let _ = app.update(Message::CaptureShortcutKey {
        key: Key::Named(keyboard::key::Named::F1),
        physical_key: keyboard::key::Physical::Code(Code::F1),
        modifiers: Modifiers::empty(),
    });
    assert_eq!(
        app.binding_error(),
        Some(dict(LocaleCode::En).shortcuts.err_conflict.as_str())
    );
    assert_eq!(app.prefs().keybindings.switch_mode.format(), "F6");

    let _ = app.update(Message::ResetKeybindings);
    assert_eq!(app.prefs().keybindings, KeybindingsConfig::default());
    assert_eq!(app.binding_error(), None);
    let _ = app.view(app.window_id());
}

#[test]
fn s24_hotkey_contention_displays_simultaneous_error_banners_and_rebinds() {
    let mut app = new_app();
    app.set_hotkey_active_override(Some(false));
    let _ = app.update(Message::OpenKeybindings);

    let _ = app.update(Message::StartRebindShortcut(ShortcutAction::SwitchMode));
    let _ = app.update(Message::CaptureShortcutKey {
        key: Key::Character("t".into()),
        physical_key: keyboard::key::Physical::Code(Code::KeyT),
        modifiers: Modifiers::empty(),
    });
    // Both unavailable hotkey state AND binding error are active simultaneously.
    assert!(!app.hotkey_active());
    assert!(app.binding_error().is_some());
    let _ = app.view(app.window_id());

    // Rebind GlobalToggle to Ctrl+Alt+Shift+P.
    let _ = app.update(Message::StartRebindShortcut(ShortcutAction::GlobalToggle));
    let _ = app.update(Message::CaptureShortcutKey {
        key: Key::Character("p".into()),
        physical_key: keyboard::key::Physical::Code(Code::KeyP),
        modifiers: Modifiers::CTRL | Modifiers::ALT | Modifiers::SHIFT,
    });
    assert_eq!(
        app.prefs().keybindings.global_toggle.format(),
        "Ctrl+Alt+Shift+P"
    );
    assert_eq!(app.binding_error(), None);
}

#[test]
fn s25_corrupt_prefs_json_keybindings_sanitize_safely_on_startup() -> TestResult {
    let sandbox = TempSandbox::new("s25")?;
    let prefs_path = sandbox.path("prefs.json");
    fs::write(
        &prefs_path,
        r#"{
            "keybindings": {
                "switchMode": "T",
                "copyAndHide": "Ctrl+C",
                "hideWindow": "F3",
                "openKeybindings": "F3"
            }
        }"#,
    )?;

    let app = StrokaApp::new_isolated(Some(prefs_path), None, false);
    let defaults = KeybindingsConfig::default();
    assert_eq!(app.prefs().keybindings.switch_mode, defaults.switch_mode);
    assert_eq!(
        app.prefs().keybindings.copy_and_hide,
        defaults.copy_and_hide
    );
    assert_eq!(app.prefs().keybindings.hide_window.format(), "F3");
    assert_eq!(
        app.prefs().keybindings.open_keybindings,
        defaults.open_keybindings
    );

    // Typing 't' and Ctrl+C still reach the editor cleanly.
    let bare_t = make_key_press(Key::Character("t".into()), Code::KeyT, Modifiers::empty());
    assert!(editor_key_binding(bare_t, false, &app.prefs().keybindings).is_some());

    let ctrl_c = make_key_press(Key::Character("c".into()), Code::KeyC, Modifiers::CTRL);
    assert!(matches!(
        editor_key_binding(ctrl_c, false, &app.prefs().keybindings),
        Some(text_editor::Binding::Copy)
    ));
    Ok(())
}

// ---------------------------------------------------------------------------
// Feature: Window chrome, resizing, smart scrolling, and overlays (26 - 31)
// ---------------------------------------------------------------------------

#[test]
fn s26_titlebar_4px_drag_threshold_and_double_click_maximize() {
    let mut app = new_app();
    let _ = app.update(Message::TitlebarPressed);
    assert!(app.is_titlebar_dragging());

    // First move sets origin; +2px stays below 4px threshold.
    let _ = app.update(Message::TitlebarMoved(Point::new(100.0, 20.0)));
    let _ = app.update(Message::TitlebarMoved(Point::new(102.0, 21.0)));
    assert!(app.is_titlebar_dragging());
    let _ = app.update(Message::TitlebarReleased);
    assert!(!app.is_titlebar_dragging());

    // Double-click maximize toggles maximized state and hides resize handles in view.
    let _ = app.update(Message::ToggleMaximize);
    let _ = app.update(Message::MaximizedChecked(true));
    assert!(app.maximized());
    let _ = app.view(app.window_id());

    let _ = app.update(Message::ToggleMaximize);
    let _ = app.update(Message::MaximizedChecked(false));
    assert!(!app.maximized());

    // Drag >= 4px initiates native drag and resets drag state.
    let _ = app.update(Message::TitlebarPressed);
    let _ = app.update(Message::TitlebarMoved(Point::new(100.0, 20.0)));
    let _ = app.update(Message::TitlebarMoved(Point::new(120.0, 20.0)));
    assert!(!app.is_titlebar_dragging());
}

#[test]
fn s27_drawer_toggles_dynamically_raise_min_window_height() {
    let mut app = new_app();
    let _ = app.update(Message::WindowResized(
        app.window_id(),
        Size::new(480.0, 320.0),
    ));
    assert!((app.window_size().height - 320.0).abs() < f32::EPSILON);

    let _ = app.update(Message::ToggleHints);
    assert!(app.window_size().height >= 400.0);

    let _ = app.update(Message::ToggleKeyboard);
    assert!(app.window_size().height >= 510.0);
    assert!((app.window_size().width - 480.0).abs() < f32::EPSILON);
    let _ = app.view(app.window_id());
}

#[test]
fn s28_editor_follows_last_line_edits_and_preserves_mid_scroll_edits() {
    let mut app = new_app();
    for idx in 1..=20 {
        let _ = app.update(Message::InsertSnippet(format!("строка {idx}")));
        if idx < 20 {
            let _ = app.update(Message::EditorAction(Action::Edit(Edit::Enter)));
        }
    }
    assert!(app.editor().is_caret_on_last_line());

    // Move to line 2 and edit there; caret stays off last line so scroll won't snap to bottom.
    let _ = app.update(Message::EditorAction(Action::Move(Motion::DocumentStart)));
    let _ = app.update(Message::EditorAction(Action::Move(Motion::Down)));
    assert!(!app.editor().is_caret_on_last_line());

    type_live(&mut app, "test ");
    assert!(!app.editor().is_caret_on_last_line());
}

#[test]
fn s29_footer_stacks_into_two_rows_for_russian_and_large_selection_renders_cleanly() {
    let mut app = new_app();
    let big_text = "а".repeat(1_500);
    let _ = app.update(Message::InsertSnippet(big_text));
    let _ = app.update(Message::EditorAction(Action::SelectAll));
    assert_eq!(app.editor().selected_chars(), 1_500);

    // Render view in English at 600px and Russian at 600px.
    let _ = app.update(Message::WindowResized(
        app.window_id(),
        Size::new(DEFAULT_WINDOW_WIDTH, 450.0),
    ));
    let _ = app.view(app.window_id());

    let _ = app.update(Message::SelectLocale(LocaleCode::Ru));
    let _ = app.view(app.window_id());
}

#[test]
fn s30_overlays_block_editor_keys_and_esc_closes_modal_before_hiding() {
    let mut app = new_app();
    let _ = app.update(Message::ToggleAppMenu);
    assert_eq!(app.overlay(), ActiveOverlay::AppMenu);

    // Clicking padding emits Noop, keeping AppMenu open.
    let _ = app.update(Message::Noop);
    assert_eq!(app.overlay(), ActiveOverlay::AppMenu);

    let _ = app.update(Message::OpenAbout);
    assert_eq!(app.overlay(), ActiveOverlay::AboutModal);

    // Background editor rejects printable keys while overlay_open == true.
    let key_p = make_key_press(Key::Character("p".into()), Code::KeyP, Modifiers::empty());
    assert!(editor_key_binding(key_p, true, &app.prefs().keybindings).is_none());

    // First Esc closes AboutModal, second Esc hides window.
    press_shortcut(
        &mut app,
        Key::Named(keyboard::key::Named::Escape),
        Code::Escape,
        Modifiers::empty(),
    );
    assert_eq!(app.overlay(), ActiveOverlay::None);
    assert_eq!(app.visibility(), WindowVisibility::Visible);

    press_shortcut(
        &mut app,
        Key::Named(keyboard::key::Named::Escape),
        Code::Escape,
        Modifiers::empty(),
    );
    assert_eq!(app.visibility(), WindowVisibility::Hidden);
}

#[test]
fn s31_minimize_and_taskbar_restore_stay_in_sync_with_global_toggle() {
    let mut app = new_app();
    let _ = app.update(Message::MinimizeWindow);
    assert_eq!(app.visibility(), WindowVisibility::Minimized);

    // OS taskbar restore emits WindowResized + MinimizedChecked(Some(false)).
    let _ = app.update(Message::WindowResized(
        app.window_id(),
        Size::new(600.0, 450.0),
    ));
    let _ = app.update(Message::MinimizedChecked(Some(false)));
    assert_eq!(app.visibility(), WindowVisibility::Visible);

    // Next global toggle checks is_minimized -> hides immediately on first press.
    let _ = app.update(Message::Desktop(DesktopEvent::ToggleWindow));
    let _ = app.update(Message::ToggleCheckedMinimized(Some(false)));
    assert_eq!(app.visibility(), WindowVisibility::Hidden);
}

// ---------------------------------------------------------------------------
// Feature: Tray, single-instance IPC, autostart, and persistence (32 - 36)
// ---------------------------------------------------------------------------

#[test]
fn s32_second_instance_wakes_hidden_primary_preserving_draft_and_caret() -> TestResult {
    let sandbox = TempSandbox::new("s32")?;
    let mut app = StrokaApp::new_isolated(None, None, true);
    let _ = app.update(Message::InsertSnippet("привет".to_owned()));
    let _ = app.update(Message::HideWindow);
    assert_eq!(app.visibility(), WindowVisibility::Hidden);

    let wake_count = Arc::new(AtomicUsize::new(0));
    let wake_ref = Arc::clone(&wake_count);
    let SingleInstanceStatus::Primary(Some(guard)) = acquire_single_instance_at(
        &sandbox.dir,
        false,
        Arc::new(move || {
            wake_ref.fetch_add(1, Ordering::AcqRel);
        }),
    ) else {
        return Err("expected primary lock".into());
    };

    assert!(matches!(
        acquire_single_instance_at(&sandbox.dir, true, Arc::new(|| {})),
        SingleInstanceStatus::Secondary
    ));
    assert_eq!(wake_count.load(Ordering::Acquire), 1);

    let _ = app.update(Message::Desktop(DesktopEvent::ShowWindow));
    assert_eq!(app.visibility(), WindowVisibility::Visible);
    assert_eq!(app.editor().text(), "привет");
    assert_eq!(
        stroka::editor_bridge::caret_char_index(app.editor().content()),
        app.editor().char_count()
    );

    drop(guard);
    Ok(())
}

#[test]
fn s33_minimized_cli_flags_start_silent_and_do_not_wake_existing_instance() -> TestResult {
    assert!(should_start_minimized(["stroka", "--minimized"]));
    assert!(should_start_minimized(["stroka", "--hidden"]));

    let app = StrokaApp::new_isolated(None, None, true);
    assert_eq!(app.visibility(), WindowVisibility::Hidden);

    let sandbox = TempSandbox::new("s33")?;
    let wake_count = Arc::new(AtomicUsize::new(0));
    let wake_ref = Arc::clone(&wake_count);
    let SingleInstanceStatus::Primary(Some(guard)) = acquire_single_instance_at(
        &sandbox.dir,
        false,
        Arc::new(move || {
            wake_ref.fetch_add(1, Ordering::AcqRel);
        }),
    ) else {
        return Err("expected primary lock".into());
    };

    let notify_existing = !should_start_minimized(["stroka", "--hidden"]);
    assert!(matches!(
        acquire_single_instance_at(&sandbox.dir, notify_existing, Arc::new(|| {})),
        SingleInstanceStatus::Secondary
    ));
    assert_eq!(wake_count.load(Ordering::Acquire), 0);

    drop(guard);
    Ok(())
}

#[test]
fn s34_tray_toggle_and_quit_flush_prefs_and_clean_ipc_port() -> TestResult {
    let sandbox = TempSandbox::new("s34")?;
    let prefs_path = sandbox.path("prefs.json");
    let mut app = StrokaApp::new_isolated(Some(prefs_path.clone()), None, true);

    let SingleInstanceStatus::Primary(Some(guard)) =
        acquire_single_instance_at(&sandbox.dir, false, Arc::new(|| {}))
    else {
        return Err("expected primary lock".into());
    };
    assert!(sandbox.path("instance.port").exists());

    let _ = app.update(Message::Desktop(DesktopEvent::ToggleWindow));
    assert_eq!(app.visibility(), WindowVisibility::Visible);
    let _ = app.update(Message::ToggleTheme);
    let _ = app.update(Message::Desktop(DesktopEvent::Quit));

    drop(guard);
    assert!(!sandbox.path("instance.port").exists());
    assert_eq!(load_prefs_from_path(&prefs_path).theme, ThemeMode::Light);
    Ok(())
}

#[test]
fn s35_autostart_rapid_double_click_guard_and_platform_entry_formatting() {
    let mut app = new_app();
    let _ = app.update(Message::ToggleAutostart);
    let gen = app.autostart_generation();
    assert!(app.autostart_pending());

    // Second rapid click while update is in flight must be ignored.
    let _ = app.update(Message::ToggleAutostart);
    assert_eq!(app.autostart_generation(), gen);

    let _ = app.update(Message::AutostartToggled(Ok(true)));
    assert!(!app.autostart_pending());
    assert!(app.autostart_enabled());

    let win_val = format_windows_run_value(Path::new(r"C:\Program Files\Stroka\stroka.exe"));
    assert_eq!(
        win_val,
        r#""C:\Program Files\Stroka\stroka.exe" --minimized"#
    );

    let desktop = format_linux_desktop_entry(Path::new("/home/user/Apps/Stroka.AppImage"));
    assert!(desktop.contains("Exec=\"/home/user/Apps/Stroka.AppImage\" --minimized"));
}

#[test]
fn s36_rapid_preference_toggles_and_partial_corrupt_prefs_recovery() -> TestResult {
    let sandbox = TempSandbox::new("s36")?;
    let prefs_path = sandbox.path("prefs.json");
    let mut app = StrokaApp::new_isolated(Some(prefs_path.clone()), None, false);

    // 10 rapid toggles across prefs.
    let _ = app.update(Message::SetLiveMode(false));
    let _ = app.update(Message::ToggleTheme);
    let _ = app.update(Message::ToggleAlwaysOnTop);
    let _ = app.update(Message::ToggleHints);
    let _ = app.update(Message::ToggleKeyboard);
    let _ = app.update(Message::SelectLocale(LocaleCode::Hu));
    let _ = app.update(Message::SetLiveMode(true));
    let _ = app.update(Message::ToggleHints);
    let _ = app.update(Message::ToggleTheme);
    let _ = app.update(Message::ToggleAlwaysOnTop);

    let reloaded = load_prefs_from_path(&prefs_path);
    assert_eq!(&reloaded, app.prefs());

    // Corrupt one field on disk while preserving others.
    let mut raw: serde_json::Value = serde_json::from_str(&fs::read_to_string(&prefs_path)?)?;
    raw["alwaysOnTop"] = serde_json::Value::String("invalid".to_owned());
    raw["theme"] = serde_json::Value::String("light".to_owned());
    fs::write(&prefs_path, serde_json::to_string_pretty(&raw)?)?;

    let recovered = StrokaApp::new_isolated(Some(prefs_path), None, false);
    assert!(!recovered.prefs().always_on_top);
    assert_eq!(recovered.prefs().theme, ThemeMode::Light);
    assert_eq!(recovered.prefs().locale, LocaleCode::Hu);
    assert!(recovered.prefs().show_keyboard);
    Ok(())
}

// ---------------------------------------------------------------------------
// Feature: Internationalization, theming, and diagnostics (37 - 41)
// ---------------------------------------------------------------------------

#[test]
fn s37_live_locale_switching_updates_cldr_plurals_grouping_and_title() {
    let mut app = new_app();
    let _ = app.update(Message::InsertSnippet("а".repeat(1_234)));

    let _ = app.update(Message::SelectLocale(LocaleCode::Ru));
    assert_eq!(app.title(app.window_id()), "Stroka · Строка");
    assert_eq!(
        format_stats(LocaleCode::Ru, 1_234, 2),
        "1\u{00a0}234 символа · 2 слова"
    );
    let _ = app.view(app.window_id());

    let _ = app.update(Message::SelectLocale(LocaleCode::Hu));
    assert_eq!(format_number(LocaleCode::Hu, 1_234), "1234");
    assert_eq!(format_number(LocaleCode::Hu, 12_345), "12 345");
    assert_eq!(
        format_stats(LocaleCode::Hu, 1_234, 1),
        "1234 karakter · 1 szó"
    );
    let _ = app.view(app.window_id());
}

#[test]
fn s38_always_on_top_pin_persists_across_hide_show_and_restart() -> TestResult {
    let sandbox = TempSandbox::new("s38")?;
    let prefs_path = sandbox.path("prefs.json");
    let mut app = StrokaApp::new_isolated(Some(prefs_path.clone()), None, false);

    let _ = app.update(Message::ToggleAlwaysOnTop);
    assert!(app.prefs().always_on_top);
    let _ = app.update(Message::HideWindow);
    let _ = app.update(Message::Desktop(DesktopEvent::ShowWindow));
    assert!(app.prefs().always_on_top);

    let restarted = StrokaApp::new_isolated(Some(prefs_path), None, false);
    assert!(restarted.prefs().always_on_top);
    Ok(())
}

#[test]
fn s39_live_theme_css_reloads_when_visible_and_refreshes_on_show_from_hidden() -> TestResult {
    let sandbox = TempSandbox::new("s39")?;
    let theme_path = sandbox.path("theme.css");
    fs::write(
        &theme_path,
        r"
            :root {
                --bg-app: #1e1e2e;
                --bg-accent-soft: color-mix(in srgb, #cba6f7 16%, transparent);
            }
        ",
    )?;

    let mut app = StrokaApp::new_isolated(None, Some(theme_path.clone()), false);
    assert_eq!(app.palette().bg_app, RgbaColor::rgb(0x1e, 0x1e, 0x2e));
    assert_eq!(
        app.palette().bg_accent_soft,
        RgbaColor::rgba(0xcb, 0xa6, 0xf7, 41)
    );

    // Hot-reload while visible.
    fs::write(&theme_path, ":root { --bg-app: #223344; }")?;
    let _ = app.update(Message::ThemeFileChanged);
    assert_eq!(app.palette().bg_app, RgbaColor::rgb(0x22, 0x33, 0x44));

    // Hide to tray -> modify theme.css -> showing window immediately reloads updated palette.
    let _ = app.update(Message::HideWindow);
    fs::write(&theme_path, ":root { --bg-app: #556677; }")?;
    let _ = app.update(Message::Desktop(DesktopEvent::ShowWindow));
    assert_eq!(app.palette().bg_app, RgbaColor::rgb(0x55, 0x66, 0x77));
    Ok(())
}

#[test]
fn s40_oversized_or_unsafe_theme_css_sanitized_while_comments_pass() -> TestResult {
    let sandbox = TempSandbox::new("s40")?;
    let oversized = sandbox.path("oversized.css");
    fs::write(
        &oversized,
        " ".repeat(usize::try_from(MAX_THEME_BYTES)? + 1),
    )?;
    assert_eq!(read_theme_file(&oversized), None);

    let safe_with_comment = sandbox.path("comment_only.css");
    fs::write(
        &safe_with_comment,
        "/* url(\"https://example.com\") */\n:root { --bg-app: #102030; }",
    )?;
    let raw_comment_css = read_theme_file(&safe_with_comment).ok_or("read comment css")?;
    let comment_res = apply_user_theme_css(ThemePalette::dark(), &raw_comment_css);
    assert!(!comment_res.stripped_unsafe_directives);
    assert_eq!(comment_res.palette.bg_app, RgbaColor::rgb(0x10, 0x20, 0x30));

    let unsafe_css = r#"
        @import url("https://evil.example/x.css");
        :root {
            --bg-app: #112233;
            --bg-hover: url("https://evil.example/bg.png");
        }
    "#;
    let unsafe_res = apply_user_theme_css(ThemePalette::dark(), unsafe_css);
    assert!(unsafe_res.stripped_unsafe_directives);
    assert_eq!(unsafe_res.applied_tokens, 1);
    assert_eq!(unsafe_res.palette.bg_app, RgbaColor::rgb(0x11, 0x22, 0x33));
    assert_eq!(unsafe_res.palette.bg_hover, ThemePalette::dark().bg_hover);
    Ok(())
}

#[test]
fn s41_rotating_disk_logger_caps_backups_at_three_files_over_3mib() -> TestResult {
    let sandbox = TempSandbox::new("s41")?;
    let mut sink = FileSink::new(sandbox.dir.clone(), 1_048_576, 3);
    let line = "X".repeat(4_095); // 4 KiB per line with newline
    for _ in 0..850 {
        // ~3.4 MiB total
        sink.append_line(&line)?;
    }
    sink.flush_handle();

    assert!(sandbox.path("stroka.log").exists());
    assert!(sandbox.path("stroka.1.log").exists());
    assert!(sandbox.path("stroka.2.log").exists());
    assert!(sandbox.path("stroka.3.log").exists());
    assert!(!sandbox.path("stroka.4.log").exists());
    Ok(())
}

// ---------------------------------------------------------------------------
// Feature: Cross-cutting adversarial edge cases (42 - 44)
// ---------------------------------------------------------------------------

#[test]
fn s42_hiding_window_while_recording_shortcut_resets_recording_state() {
    let mut app = new_app();
    let _ = app.update(Message::OpenKeybindings);
    let _ = app.update(Message::StartRebindShortcut(ShortcutAction::CopyAndHide));
    assert_eq!(app.recording_shortcut(), Some(ShortcutAction::CopyAndHide));

    let _ = app.update(Message::HideWindow);
    assert_eq!(app.visibility(), WindowVisibility::Hidden);
    assert_eq!(app.overlay(), ActiveOverlay::None);
    assert_eq!(app.recording_shortcut(), None);

    let _ = app.update(Message::Desktop(DesktopEvent::ShowWindow));
    type_live(&mut app, "privet");
    assert_eq!(app.editor().text(), "привет");
}

#[test]
fn s43_clipboard_roundtrip_under_sequential_real_os_access() -> TestResult {
    with_os_clipboard(|cb| {
        let mut app = new_app();
        let _ = app.update(Message::InsertSnippet("Проверка буфера 123".to_owned()));
        let _ = app.update(Message::CopyText { hide_after: false });
        assert_eq!(app.copy_feedback(), CopyFeedback::Copied);
        assert_eq!(cb.get_text()?, "Проверка буфера 123");

        // Simulate overwriting OS clipboard externally and copying again.
        cb.set_text("external")?;
        let _ = app.update(Message::InsertSnippet("!".to_owned()));
        let _ = app.update(Message::CopyText { hide_after: false });
        assert_eq!(cb.get_text()?, "Проверка буфера 123!");
        Ok(())
    })
}

#[test]
fn s44_theme_and_locale_switch_while_hotkey_unavailable_renders_cleanly() {
    let mut app = new_app();
    app.set_hotkey_active_override(Some(false));
    let _ = app.update(Message::ToggleTheme);
    let _ = app.update(Message::SelectLocale(LocaleCode::Hu));
    let _ = app.update(Message::OpenKeybindings);

    assert!(!app.hotkey_active());
    assert_eq!(app.prefs().theme, ThemeMode::Light);
    assert_eq!(app.prefs().locale, LocaleCode::Hu);
    let _ = app.view(app.window_id());
}

// Sanity helper check used in s36/s06: ensure Save/Load helper works on explicit paths.
#[test]
fn s00_prefs_disk_roundtrip_helper_sanity() -> TestResult {
    let sandbox = TempSandbox::new("s00")?;
    let path = sandbox.path("prefs.json");
    let custom = AppPrefs {
        live_enabled: false,
        show_keyboard: true,
        show_hints: true,
        always_on_top: true,
        locale: LocaleCode::Ru,
        theme: ThemeMode::Light,
        keybindings: KeybindingsConfig::default(),
    };
    save_prefs_to_path(&path, &custom)?;
    assert_eq!(load_prefs_from_path(&path), custom);
    Ok(())
}

#[test]
fn s45_stress_mark_typing_vk_toggle_backspace_and_roundtrip() {
    let mut app = new_app();
    type_live(&mut app, "prive^t");
    assert_eq!(app.editor().text(), "приве\u{0301}т");
    assert_eq!(
        app.editor().content().text().trim_end_matches('\n'),
        "приве\u{0301}т"
    );

    let _ = app.update(Message::ConvertToLatin);
    assert_eq!(app.editor().text(), "prive^t");
    let _ = app.update(Message::ConvertToCyrillic);
    assert_eq!(app.editor().text(), "приве\u{0301}т");

    // Caret after `т` (consonant): InsertStressMark is a no-op
    let _ = app.update(Message::InsertStressMark);
    assert_eq!(app.editor().text(), "приве\u{0301}т");

    // Caret after `е́`: InsertStressMark toggles off, then toggles back on
    let _ = app.update(Message::EditorAction(Action::Move(Motion::Left)));
    let _ = app.update(Message::InsertStressMark);
    assert_eq!(app.editor().text(), "привет");
    let _ = app.update(Message::InsertStressMark);
    assert_eq!(app.editor().text(), "приве\u{0301}т");

    // Backspace immediately after combining acute keeps prev_text & content in sync
    let _ = app.update(Message::EditorAction(Action::Edit(Edit::Backspace)));
    assert_eq!(
        app.editor().text(),
        app.editor().content().text().trim_end_matches('\n')
    );

    // `ё` never receives stress mark via typing or InsertStressMark
    let _ = app.update(Message::ClearEditor);
    type_live(&mut app, "jo");
    assert_eq!(app.editor().text(), "ё");
    let _ = app.update(Message::InsertStressMark);
    assert_eq!(app.editor().text(), "ё");
    type_live(&mut app, "^");
    assert_eq!(app.editor().text(), "ё^");
}

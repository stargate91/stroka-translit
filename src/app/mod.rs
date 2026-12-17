//! Application state machine (`StrokaApp`), lifecycle coordinator, and daemon entrypoint.

mod shortcuts;
mod window;

use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use iced::widget::{operation, scrollable};
use iced::{
    event, keyboard, mouse, window as iced_window, Element, Size, Subscription, Task, Theme,
};

use crate::autostart::{self, AutostartCoordinator};
use crate::clipboard::ClipboardService;
use crate::desktop::{
    desktop_event_subscription, dispatch_desktop_event, load_window_icon, DesktopController,
    DesktopEvent,
};
use crate::editor_bridge::EditorState;
use crate::i18n::dict;
use crate::keybindings::{
    is_potential_shortcut, is_undo_redo_shortcut, BindingKey, ShortcutAction,
};
use crate::logger;
use crate::prefs::{
    config_dir, flush_prefs, load_prefs, load_prefs_from_path, save_prefs_to_path, AppPrefs,
    ThemeMode,
};
use crate::single_instance::{acquire_single_instance, SingleInstanceStatus};
use crate::theme::{
    apply_user_theme_css, load_palette, read_theme_file, theme_watch_subscription,
    ThemeApplyResult, ThemePalette,
};
use crate::ui::{self, ActiveOverlay, CopyFeedback, Message, ViewModel};

use shortcuts::ShortcutRecorder;
use window::WindowController;
pub use window::WindowVisibility;

/// Default logical window width on first launch.
pub const DEFAULT_WINDOW_WIDTH: f32 = 600.0;
/// Default logical window height on first launch.
pub const DEFAULT_WINDOW_HEIGHT: f32 = 450.0;
/// Maximum Undo/Redo history depth retained per session.
pub const HISTORY_CAPACITY: usize = 100;

/// Pure-Rust `iced` daemon application coordinator for Stroka.
pub struct StrokaApp {
    window: WindowController,
    editor_id: iced::widget::Id,
    editor_scroll_id: iced::widget::Id,
    prefs: AppPrefs,
    palette: ThemePalette,
    editor: EditorState,
    clipboard: ClipboardService,
    vk_shift_on: bool,
    copy_feedback: CopyFeedback,
    feedback_nonce: u64,
    overlay: ActiveOverlay,
    desktop: Option<DesktopController>,
    autostart: AutostartCoordinator,
    recorder: ShortcutRecorder,
    prefs_override_path: Option<PathBuf>,
    theme_override_path: Option<PathBuf>,
    hotkey_active_override: Option<bool>,
}

impl StrokaApp {
    /// Creates an isolated application instance backed by optional custom config/theme paths
    /// on disk for deterministic integration and E2E testing.
    #[must_use]
    pub fn new_isolated(
        prefs_path: Option<PathBuf>,
        theme_path: Option<PathBuf>,
        start_hidden: bool,
    ) -> Self {
        let prefs = prefs_path
            .as_deref()
            .map_or_else(AppPrefs::default, load_prefs_from_path);
        let palette = load_palette_with_override(prefs.theme, theme_path.as_deref()).palette;
        let min_size = ui::min_window_size(prefs.show_hints, prefs.show_keyboard);
        let initial_size = Size::new(
            DEFAULT_WINDOW_WIDTH.max(min_size.width),
            DEFAULT_WINDOW_HEIGHT.max(min_size.height),
        );
        Self {
            window: WindowController::new(iced_window::Id::unique(), initial_size, start_hidden),
            editor_id: iced::widget::Id::unique(),
            editor_scroll_id: iced::widget::Id::unique(),
            prefs,
            palette,
            editor: EditorState::new(HISTORY_CAPACITY),
            clipboard: ClipboardService::new(),
            vk_shift_on: false,
            copy_feedback: CopyFeedback::None,
            feedback_nonce: 0,
            overlay: ActiveOverlay::None,
            desktop: None,
            autostart: AutostartCoordinator::new(),
            recorder: ShortcutRecorder::new(),
            prefs_override_path: prefs_path,
            theme_override_path: theme_path,
            hotkey_active_override: Some(true),
        }
    }

    #[must_use]
    pub const fn window_id(&self) -> iced_window::Id {
        self.window.id()
    }

    #[must_use]
    pub const fn visibility(&self) -> WindowVisibility {
        self.window.visibility()
    }

    #[must_use]
    pub const fn window_size(&self) -> Size {
        self.window.size()
    }

    #[must_use]
    pub const fn maximized(&self) -> bool {
        self.window.maximized()
    }

    #[must_use]
    pub const fn prefs(&self) -> &AppPrefs {
        &self.prefs
    }

    #[must_use]
    pub const fn palette(&self) -> &ThemePalette {
        &self.palette
    }

    #[must_use]
    pub const fn editor(&self) -> &EditorState {
        &self.editor
    }

    pub const fn editor_mut(&mut self) -> &mut EditorState {
        &mut self.editor
    }

    #[must_use]
    pub const fn overlay(&self) -> ActiveOverlay {
        self.overlay
    }

    #[must_use]
    pub const fn recording_shortcut(&self) -> Option<ShortcutAction> {
        self.recorder.recording()
    }

    #[must_use]
    pub fn binding_error(&self) -> Option<&str> {
        self.recorder.error()
    }

    #[must_use]
    pub const fn copy_feedback(&self) -> CopyFeedback {
        self.copy_feedback
    }

    #[must_use]
    pub const fn feedback_nonce(&self) -> u64 {
        self.feedback_nonce
    }

    #[must_use]
    pub const fn vk_shift_on(&self) -> bool {
        self.vk_shift_on
    }

    #[must_use]
    pub const fn autostart_enabled(&self) -> bool {
        self.autostart.is_enabled()
    }

    #[must_use]
    pub const fn autostart_pending(&self) -> bool {
        self.autostart.is_pending()
    }

    #[must_use]
    pub const fn autostart_generation(&self) -> u64 {
        self.autostart.generation()
    }

    #[must_use]
    pub const fn is_titlebar_dragging(&self) -> bool {
        self.window.is_dragging()
    }

    #[must_use]
    pub const fn hotkey_active(&self) -> bool {
        match self.hotkey_active_override {
            Some(v) => v,
            None => match &self.desktop {
                Some(d) => d.hotkey_active,
                None => false,
            },
        }
    }

    pub const fn set_hotkey_active_override(&mut self, active: Option<bool>) {
        self.hotkey_active_override = active;
    }

    fn init_startup_logger() {
        if let Some(dir) = config_dir() {
            let log_dir = dir.join("logs");
            if let Some(log_path) = logger::init(log_dir) {
                logger::info(
                    "startup",
                    &format!("Stroka started; rotating log at {}", log_path.display()),
                );
            } else {
                eprintln!("[stroka] Failed to initialize rotating file logger");
            }
        } else {
            eprintln!("[stroka] Could not resolve config directory; file logging disabled");
        }
    }

    fn boot() -> (Self, Task<Message>) {
        Self::init_startup_logger();

        let prefs = load_prefs();
        let theme_res = load_palette(prefs.theme);
        if theme_res.applied_tokens > 0 {
            logger::info(
                "theme",
                &format!(
                    "Applied {} custom theme token(s) at startup",
                    theme_res.applied_tokens
                ),
            );
        }
        let editor_id = iced::widget::Id::unique();
        let editor_scroll_id = iced::widget::Id::unique();
        let start_hidden = autostart::should_start_minimized(std::env::args());

        let level = if prefs.always_on_top {
            iced_window::Level::AlwaysOnTop
        } else {
            iced_window::Level::Normal
        };

        let min_size = ui::min_window_size(prefs.show_hints, prefs.show_keyboard);
        let initial_size = Size::new(
            DEFAULT_WINDOW_WIDTH.max(min_size.width),
            DEFAULT_WINDOW_HEIGHT.max(min_size.height),
        );

        #[cfg_attr(not(target_os = "windows"), allow(unused_mut))]
        let mut settings = iced_window::Settings {
            size: initial_size,
            min_size: Some(min_size),
            position: iced_window::Position::Centered,
            visible: !start_hidden,
            resizable: true,
            decorations: false,
            level,
            icon: load_window_icon(),
            exit_on_close_request: false,
            ..iced_window::Settings::default()
        };

        #[cfg(target_os = "windows")]
        {
            settings.platform_specific.undecorated_shadow = true;
            settings.platform_specific.corner_preference =
                iced_window::settings::platform::CornerPreference::Round;
        }

        let (window_id, open_task) = iced_window::open(settings);
        let autostart = AutostartCoordinator::new();
        let initial_gen = autostart.generation();
        let mut clipboard = ClipboardService::new();
        clipboard.warm_up();

        let app = Self {
            window: WindowController::new(window_id, initial_size, start_hidden),
            editor_id: editor_id.clone(),
            editor_scroll_id,
            prefs,
            palette: theme_res.palette,
            editor: EditorState::new(HISTORY_CAPACITY),
            clipboard,
            vk_shift_on: false,
            copy_feedback: CopyFeedback::None,
            feedback_nonce: 0,
            overlay: ActiveOverlay::None,
            desktop: None,
            autostart,
            recorder: ShortcutRecorder::new(),
            prefs_override_path: None,
            theme_override_path: None,
            hotkey_active_override: None,
        };

        let open_mapped = open_task.map(Message::WindowOpened);
        let initial_autostart_check = check_autostart_task(initial_gen);
        if start_hidden {
            logger::info("startup", "Started minimized in tray (--minimized)");
            (app, Task::batch([open_mapped, initial_autostart_check]))
        } else {
            (
                app,
                Task::batch([
                    open_mapped,
                    operation::focus(editor_id),
                    initial_autostart_check,
                ]),
            )
        }
    }

    #[must_use]
    pub fn title(&self, _window: iced_window::Id) -> String {
        dict(self.prefs.locale).app.document_title.clone()
    }

    #[must_use]
    pub const fn theme(&self, _window: iced_window::Id) -> Theme {
        match self.prefs.theme {
            ThemeMode::Dark => Theme::Dark,
            ThemeMode::Light => Theme::Light,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(_)
            | Message::WindowResized(..)
            | Message::MaximizedChecked(_)
            | Message::MinimizedChecked(_)
            | Message::ToggleCheckedMinimized(_)
            | Message::WindowCloseRequested(_)
            | Message::HideWindow
            | Message::MinimizeWindow
            | Message::ToggleMaximize
            | Message::TitlebarPressed
            | Message::TitlebarMoved(_)
            | Message::TitlebarReleased
            | Message::ResizeDrag(_)
            | Message::Desktop(_) => self.update_window_and_desktop(message),
            Message::ThemeFileChanged
            | Message::ToggleTheme
            | Message::ToggleAlwaysOnTop
            | Message::ToggleAutostart
            | Message::AutostartStatusLoaded(..)
            | Message::AutostartToggled(_)
            | Message::ToggleAppMenu
            | Message::OpenKeybindings
            | Message::OpenAbout
            | Message::ToggleLangMenu
            | Message::SelectLocale(_)
            | Message::CloseOverlays
            | Message::SetLiveMode(_)
            | Message::ToggleHints
            | Message::ToggleKeyboard => self.update_prefs_and_overlays(message),
            Message::ToggleShift
            | Message::FocusEditor
            | Message::EditorAction(_)
            | Message::InsertSnippet(_)
            | Message::InsertStressMark
            | Message::VirtualBackspace
            | Message::ConvertToCyrillic
            | Message::ConvertToLatin
            | Message::ClearEditor
            | Message::UndoClear
            | Message::CopyText { .. }
            | Message::ClearCopyFeedback(_) => self.update_editor_action(message),
            Message::ShortcutKeyPressed {
                key,
                physical_key,
                modifiers,
            } => self.handle_shortcut_key(&key, physical_key, modifiers),
            Message::StartRebindShortcut(action) => {
                self.recorder.start(action);
                Task::none()
            }
            Message::CancelRebindShortcut => {
                self.recorder.clear();
                Task::none()
            }
            Message::CaptureShortcutKey {
                key,
                physical_key,
                modifiers,
            } => {
                if self.recorder.capture(
                    &key,
                    physical_key,
                    modifiers,
                    &mut self.prefs,
                    self.desktop.as_mut(),
                ) {
                    self.persist_prefs();
                }
                Task::none()
            }
            Message::ResetKeybindings => {
                self.recorder.reset(&mut self.prefs, self.desktop.as_mut());
                self.persist_prefs();
                Task::none()
            }
            Message::Noop => Task::none(),
        }
    }

    fn update_editor_action(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleShift => {
                self.vk_shift_on = !self.vk_shift_on;
                operation::focus(self.editor_id.clone())
            }
            Message::FocusEditor => operation::focus(self.editor_id.clone()),
            Message::EditorAction(action) => {
                let is_edit = action.is_edit();
                self.editor
                    .handle_action(action, self.prefs.live_enabled, monotonic_millis());
                if is_edit {
                    self.follow_caret_bottom_task()
                } else {
                    Task::none()
                }
            }
            Message::InsertSnippet(snippet) => {
                self.editor.insert_snippet(&snippet);
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    self.follow_caret_bottom_task(),
                ])
            }
            Message::InsertStressMark => {
                self.editor.insert_stress_mark();
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    self.follow_caret_bottom_task(),
                ])
            }
            Message::VirtualBackspace => {
                self.editor.virtual_backspace();
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    self.follow_caret_bottom_task(),
                ])
            }
            Message::ConvertToCyrillic => {
                self.editor.to_cyrillic();
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    self.follow_caret_bottom_task(),
                ])
            }
            Message::ConvertToLatin => {
                self.editor.to_latin();
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    self.follow_caret_bottom_task(),
                ])
            }
            Message::ClearEditor => {
                self.editor.clear();
                Task::batch([
                    operation::focus(self.editor_id.clone()),
                    operation::snap_to(
                        self.editor_scroll_id.clone(),
                        scrollable::RelativeOffset::START,
                    ),
                ])
            }
            Message::UndoClear => {
                self.editor.undo_clear();
                operation::focus(self.editor_id.clone())
            }
            Message::CopyText { hide_after } => self.handle_copy(hide_after),
            Message::ClearCopyFeedback(nonce) => {
                if nonce == self.feedback_nonce {
                    self.copy_feedback = CopyFeedback::None;
                }
                Task::none()
            }
            _ => Task::none(),
        }
    }

    fn update_window_and_desktop(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(_id) => {
                logger::debug(
                    "window",
                    &format!(
                        "Main window opened (visibility={:?})",
                        self.window.visibility()
                    ),
                );
                if self.desktop.is_none() {
                    let controller = DesktopController::initialize(
                        self.prefs.locale,
                        self.prefs.keybindings.global_toggle,
                    );
                    self.desktop = Some(controller);
                }
                if self.window.visibility() == WindowVisibility::Visible {
                    operation::focus(self.editor_id.clone())
                } else {
                    Task::none()
                }
            }
            Message::WindowResized(id, size) => self.window.on_resized(id, size),
            Message::MaximizedChecked(maximized) => {
                self.window.on_maximized_checked(maximized);
                Task::none()
            }
            Message::MinimizedChecked(os_minimized) => {
                let was_minimized = self.window.visibility() == WindowVisibility::Minimized;
                self.window.on_minimized_checked(os_minimized);
                if was_minimized && self.window.visibility() == WindowVisibility::Visible {
                    logger::debug("window", "Restored window from OS minimized state");
                }
                Task::none()
            }
            Message::ToggleCheckedMinimized(os_minimized) => {
                logger::debug(
                    "window",
                    &format!(
                        "Resolved tray/hotkey toggle (os_minimized={os_minimized:?}, visibility={:?})",
                        self.window.visibility()
                    ),
                );
                if self.window.should_show_on_toggle(os_minimized) {
                    self.show_and_focus_window()
                } else {
                    self.hide_window()
                }
            }
            Message::WindowCloseRequested(id) if id == self.window.id() => self.hide_window(),
            Message::HideWindow => self.hide_window(),
            Message::MinimizeWindow => {
                logger::debug("window", "Minimizing window");
                self.window.minimize()
            }
            Message::ToggleMaximize => self.window.toggle_maximize(),
            Message::TitlebarPressed => {
                self.window.on_titlebar_pressed();
                Task::none()
            }
            Message::TitlebarMoved(pos) => self.window.on_titlebar_moved(pos),
            Message::TitlebarReleased => {
                self.window.on_titlebar_released();
                Task::none()
            }
            Message::ResizeDrag(direction) => self.window.drag_resize(direction),
            Message::Desktop(event) => self.handle_desktop_event(event),
            _ => Task::none(),
        }
    }

    fn handle_desktop_event(&mut self, event: DesktopEvent) -> Task<Message> {
        match event {
            DesktopEvent::ToggleWindow => {
                if self.window.visibility() == WindowVisibility::Visible {
                    self.window.check_minimized_for_toggle()
                } else {
                    logger::debug(
                        "window",
                        &format!(
                            "Desktop toggle showing window (from={:?})",
                            self.window.visibility()
                        ),
                    );
                    self.show_and_focus_window()
                }
            }
            DesktopEvent::ShowWindow => {
                logger::debug(
                    "window",
                    &format!(
                        "Desktop ShowWindow requested (from={:?})",
                        self.window.visibility()
                    ),
                );
                self.show_and_focus_window()
            }
            DesktopEvent::Quit => {
                logger::info("tray", "Quit requested from tray menu");
                if let Some(path) = &self.prefs_override_path {
                    if let Err(err) = save_prefs_to_path(path, &self.prefs) {
                        logger::warn(
                            "prefs",
                            &format!("failed to flush {} on quit: {err}", path.display()),
                        );
                    }
                } else {
                    flush_prefs();
                }
                logger::flush();
                iced::exit()
            }
        }
    }

    fn update_prefs_and_overlays(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ThemeFileChanged => {
                let applied = self.reload_palette();
                logger::info("theme", &format!("Reloaded theme.css ({applied} token(s))"));
                Task::none()
            }
            Message::ToggleTheme => {
                self.prefs.theme = self.prefs.theme.toggled();
                let _ = self.reload_palette();
                self.persist_prefs();
                let mode = if self.prefs.theme == ThemeMode::Dark {
                    "dark"
                } else {
                    "light"
                };
                logger::info("prefs", &format!("Theme switched to {mode}"));
                Task::none()
            }
            Message::ToggleAlwaysOnTop => {
                self.prefs.always_on_top = !self.prefs.always_on_top;
                self.persist_prefs();
                logger::info(
                    "window",
                    if self.prefs.always_on_top {
                        "Always on top enabled"
                    } else {
                        "Always on top disabled"
                    },
                );
                self.window.set_always_on_top(self.prefs.always_on_top)
            }
            Message::ToggleAutostart => {
                self.autostart
                    .begin_toggle()
                    .map_or_else(Task::none, |target| {
                        Task::perform(
                            autostart::set_enabled_async(target),
                            Message::AutostartToggled,
                        )
                    })
            }
            Message::AutostartStatusLoaded(generation, enabled) => {
                if !self.autostart.on_status_loaded(generation, enabled) {
                    logger::debug(
                        "autostart",
                        &format!(
                            "Ignored stale autostart status generation {generation} (current={})",
                            self.autostart.generation()
                        ),
                    );
                }
                Task::none()
            }
            Message::AutostartToggled(result) => {
                self.autostart.finish_toggle(result);
                Task::none()
            }
            Message::ToggleAppMenu => {
                let toggle_task = self.toggle_overlay(ActiveOverlay::AppMenu);
                if self.overlay == ActiveOverlay::AppMenu && !self.autostart.is_pending() {
                    Task::batch([
                        toggle_task,
                        check_autostart_task(self.autostart.generation()),
                    ])
                } else {
                    toggle_task
                }
            }
            Message::OpenKeybindings => {
                self.set_overlay(ActiveOverlay::ShortcutsModal);
                Task::none()
            }
            Message::OpenAbout => {
                self.set_overlay(ActiveOverlay::AboutModal);
                Task::none()
            }
            Message::ToggleLangMenu => self.toggle_overlay(ActiveOverlay::LanguageMenu),
            Message::SelectLocale(locale) => self.handle_select_locale(locale),
            Message::CloseOverlays => {
                self.set_overlay(ActiveOverlay::None);
                operation::focus(self.editor_id.clone())
            }
            Message::SetLiveMode(live) => {
                if self.prefs.live_enabled != live {
                    self.prefs.live_enabled = live;
                    self.persist_prefs();
                    logger::info(
                        "prefs",
                        &format!(
                            "Typing mode set to {}",
                            if live { "russian" } else { "latin" }
                        ),
                    );
                }
                operation::focus(self.editor_id.clone())
            }
            Message::ToggleHints => self.toggle_panel(false),
            Message::ToggleKeyboard => self.toggle_panel(true),
            _ => Task::none(),
        }
    }

    fn toggle_panel(&mut self, keyboard: bool) -> Task<Message> {
        let (label, visible) = if keyboard {
            self.prefs.show_keyboard = !self.prefs.show_keyboard;
            ("Virtual keyboard", self.prefs.show_keyboard)
        } else {
            self.prefs.show_hints = !self.prefs.show_hints;
            ("Guide panel", self.prefs.show_hints)
        };
        self.persist_prefs();
        let state = if visible { "shown" } else { "hidden" };
        logger::debug("ui", &format!("{label} {state}"));
        let min_size = ui::min_window_size(self.prefs.show_hints, self.prefs.show_keyboard);
        self.window
            .sync_min_size_and_focus(min_size, &self.editor_id)
    }

    fn handle_copy(&mut self, hide_after: bool) -> Task<Message> {
        let content = self.editor.text();
        if content.is_empty() {
            return if hide_after {
                self.hide_window()
            } else {
                Task::none()
            };
        }

        self.feedback_nonce = self.feedback_nonce.wrapping_add(1);
        let nonce = self.feedback_nonce;

        if let Err(err) = self.clipboard.copy_text(content) {
            logger::error(
                "editor",
                &format!("Failed to copy text to clipboard: {err}"),
            );
            self.copy_feedback = CopyFeedback::Error;
            return Task::perform(
                async move {
                    tokio::time::sleep(Duration::from_millis(2600)).await;
                    nonce
                },
                Message::ClearCopyFeedback,
            );
        }

        self.copy_feedback = CopyFeedback::Copied;
        logger::debug(
            "editor",
            &format!(
                "Copied {} char(s) to clipboard (hide_after={hide_after})",
                self.editor.char_count()
            ),
        );
        let reset_task = Task::perform(
            async move {
                tokio::time::sleep(Duration::from_millis(900)).await;
                nonce
            },
            Message::ClearCopyFeedback,
        );

        if hide_after {
            Task::batch([reset_task, self.hide_window()])
        } else {
            reset_task
        }
    }

    fn set_overlay(&mut self, next: ActiveOverlay) {
        self.overlay = next;
        self.recorder.clear();
    }

    fn toggle_overlay(&mut self, target: ActiveOverlay) -> Task<Message> {
        let next = if self.overlay == target {
            ActiveOverlay::None
        } else {
            target
        };
        self.set_overlay(next);
        Task::none()
    }

    fn handle_shortcut_key(
        &mut self,
        key: &keyboard::Key,
        physical_key: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    ) -> Task<Message> {
        if self.recorder.is_recording() {
            return Task::none();
        }

        if let Some(action) = self
            .prefs
            .keybindings
            .match_in_app(key, physical_key, modifiers)
        {
            logger::debug("shortcut", &format!("Triggered in-app shortcut {action:?}"));
            return match action {
                ShortcutAction::OpenKeybindings => {
                    self.toggle_overlay(ActiveOverlay::ShortcutsModal)
                }
                ShortcutAction::SwitchMode => {
                    let next_live = !self.prefs.live_enabled;
                    self.update(Message::SetLiveMode(next_live))
                }
                ShortcutAction::HideWindow => {
                    if self.overlay == ActiveOverlay::None {
                        self.hide_window()
                    } else {
                        self.set_overlay(ActiveOverlay::None);
                        operation::focus(self.editor_id.clone())
                    }
                }
                ShortcutAction::CopyAndHide => self.handle_copy(true),
                ShortcutAction::GlobalToggle => Task::none(),
            };
        }

        if is_undo_redo_shortcut(key, physical_key, modifiers) {
            if modifiers.shift() || BindingKey::Y.matches_iced(key, physical_key) {
                self.editor.redo();
            } else {
                self.editor.undo();
            }
            return operation::focus(self.editor_id.clone());
        }

        Task::none()
    }

    fn persist_prefs(&self) {
        if let Some(path) = &self.prefs_override_path {
            if let Err(err) = save_prefs_to_path(path, &self.prefs) {
                logger::warn(
                    "prefs",
                    &format!("failed to save {}: {err}", path.display()),
                );
            }
        } else {
            #[cfg(not(test))]
            crate::prefs::save_prefs(&self.prefs);
            #[cfg(test)]
            let _ = &self.prefs;
        }
    }

    fn hide_window(&mut self) -> Task<Message> {
        logger::debug(
            "window",
            &format!("Hiding window (from={:?})", self.window.visibility()),
        );
        self.set_overlay(ActiveOverlay::None);
        self.window.hide()
    }

    fn follow_caret_bottom_task(&self) -> Task<Message> {
        if self.editor.is_caret_on_last_line() {
            operation::snap_to(
                self.editor_scroll_id.clone(),
                scrollable::RelativeOffset::END,
            )
        } else {
            Task::none()
        }
    }

    fn handle_select_locale(&mut self, locale: crate::i18n::LocaleCode) -> Task<Message> {
        self.set_overlay(ActiveOverlay::None);
        if locale != self.prefs.locale {
            self.prefs.locale = locale;
            self.persist_prefs();
            if let Some(desktop) = &self.desktop {
                desktop.sync_locale(locale, self.prefs.keybindings.global_toggle);
            }
            logger::info("prefs", &format!("Locale switched to {}", locale.code()));
        }
        operation::focus(self.editor_id.clone())
    }

    fn reload_palette(&mut self) -> usize {
        let res = load_palette_with_override(self.prefs.theme, self.theme_override_path.as_deref());
        if res.stripped_unsafe_directives {
            logger::warn(
                "theme",
                "ignored disallowed @import or url() directive in theme.css",
            );
        }
        self.palette = res.palette;
        res.applied_tokens
    }

    fn show_and_focus_window(&mut self) -> Task<Message> {
        logger::debug(
            "window",
            &format!(
                "Showing and focusing window (from={:?}, chars={})",
                self.window.visibility(),
                self.editor.char_count()
            ),
        );
        let _ = self.reload_palette();
        self.editor.move_caret_to_end();
        self.window.show(&self.editor_id, &self.editor_scroll_id)
    }

    #[must_use]
    pub fn view(&self, _window: iced_window::Id) -> Element<'_, Message> {
        ui::view(&ViewModel {
            editor_id: &self.editor_id,
            editor_scroll_id: &self.editor_scroll_id,
            editor_content: self.editor.content(),
            window_width: self.window.size().width,
            char_count: self.editor.char_count(),
            word_count: self.editor.word_count(),
            selected_chars: self.editor.selected_chars(),
            prefs: &self.prefs,
            palette: &self.palette,
            maximized: self.window.maximized(),
            titlebar_pressed: self.window.is_dragging(),
            hotkey_active: self.hotkey_active(),
            autostart_enabled: self.autostart.is_enabled(),
            vk_shift_on: self.vk_shift_on,
            can_undo_clear: self.editor.can_undo_clear(),
            copy_feedback: self.copy_feedback,
            overlay: self.overlay,
            recording_shortcut: self.recorder.recording(),
            binding_error: self.recorder.error(),
        })
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let keyboard_sub = if self.recorder.is_recording() {
            event::listen_with(|evt, _status, _id| match evt {
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key,
                    physical_key,
                    modifiers,
                    ..
                }) => Some(Message::CaptureShortcutKey {
                    key,
                    physical_key,
                    modifiers,
                }),
                _ => None,
            })
        } else {
            event::listen_with(|evt, status, _id| match evt {
                iced::Event::Keyboard(keyboard::Event::KeyPressed {
                    key,
                    physical_key,
                    modifiers,
                    ..
                }) if status != event::Status::Captured
                    && is_potential_shortcut(&key, physical_key, modifiers) =>
                {
                    Some(Message::ShortcutKeyPressed {
                        key,
                        physical_key,
                        modifiers,
                    })
                }
                _ => None,
            })
        };

        let mut subs = vec![
            iced_window::open_events().map(Message::WindowOpened),
            iced_window::resize_events().map(|(id, size)| Message::WindowResized(id, size)),
            iced_window::close_requests().map(Message::WindowCloseRequested),
            desktop_event_subscription().map(Message::Desktop),
            keyboard_sub,
        ];
        if self.window.visibility() != WindowVisibility::Hidden {
            subs.push(theme_watch_subscription().map(|()| Message::ThemeFileChanged));
        }
        if self.window.is_dragging() {
            subs.push(event::listen_with(|evt, _status, _id| match evt {
                iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                    Some(Message::TitlebarReleased)
                }
                _ => None,
            }));
        }
        Subscription::batch(subs)
    }
}

fn load_palette_with_override(
    mode: ThemeMode,
    theme_override_path: Option<&std::path::Path>,
) -> ThemeApplyResult {
    if let Some(path) = theme_override_path {
        let base = ThemePalette::for_mode(mode);
        if let Some(css) = read_theme_file(path) {
            return apply_user_theme_css(base, &css);
        }
        return ThemeApplyResult {
            palette: base,
            applied_tokens: 0,
            stripped_unsafe_directives: false,
        };
    }
    load_palette(mode)
}

fn check_autostart_task(generation: u64) -> Task<Message> {
    Task::perform(autostart::check_enabled_async(), move |enabled| {
        Message::AutostartStatusLoaded(generation, enabled)
    })
}

fn monotonic_millis() -> u64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let elapsed = START.get_or_init(Instant::now).elapsed();
    u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
}

/// Runs the production single-instance lock + `iced` desktop daemon.
///
/// # Errors
///
/// Returns `iced::Error` if the GUI event loop fails to initialize or exits with an error.
pub fn run() -> iced::Result {
    logger::install_panic_hook();
    let notify_existing = !autostart::should_start_minimized(std::env::args());
    let _instance_guard = match acquire_single_instance(notify_existing, || {
        dispatch_desktop_event(DesktopEvent::ShowWindow);
    }) {
        SingleInstanceStatus::Primary(None) => {
            logger::warn(
                "instance",
                "Continuing startup without active single-instance IPC lock",
            );
            None
        }
        SingleInstanceStatus::Primary(guard) => guard,
        SingleInstanceStatus::Secondary => return Ok(()),
    };

    let result = iced::daemon(StrokaApp::boot, StrokaApp::update, StrokaApp::view)
        .title(StrokaApp::title)
        .theme(StrokaApp::theme)
        .subscription(StrokaApp::subscription)
        .antialiasing(true)
        .run();

    match &result {
        Ok(()) => logger::info("app", "Stroka exited cleanly"),
        Err(err) => logger::error(
            "app",
            &format!("Stroka UI runtime exited with error: {err}"),
        ),
    }
    logger::flush();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_app() -> StrokaApp {
        StrokaApp::new_isolated(None, None, false)
    }

    #[test]
    fn hide_shortcut_closes_overlay_before_hiding_window_and_qwertz_undo_works() {
        let mut app = test_app();
        let _ = app.update(Message::OpenAbout);
        assert_eq!(app.overlay(), ActiveOverlay::AboutModal);

        let esc = keyboard::Key::Named(keyboard::key::Named::Escape);
        let phys_esc = keyboard::key::Physical::Code(keyboard::key::Code::Escape);
        let _ = app.update(Message::ShortcutKeyPressed {
            key: esc.clone(),
            physical_key: phys_esc,
            modifiers: keyboard::Modifiers::empty(),
        });
        assert_eq!(app.overlay(), ActiveOverlay::None);
        assert_eq!(app.visibility(), WindowVisibility::Visible);

        let _ = app.update(Message::ShortcutKeyPressed {
            key: esc,
            physical_key: phys_esc,
            modifiers: keyboard::Modifiers::empty(),
        });
        assert_eq!(app.visibility(), WindowVisibility::Hidden);

        // SwitchMode toggles live_enabled.
        let f2 = keyboard::Key::Named(keyboard::key::Named::F2);
        let phys_f2 = keyboard::key::Physical::Code(keyboard::key::Code::F2);
        assert!(app.prefs().live_enabled);
        let _ = app.update(Message::ShortcutKeyPressed {
            key: f2,
            physical_key: phys_f2,
            modifiers: keyboard::Modifiers::empty(),
        });
        assert!(!app.prefs().live_enabled);

        // QWERTZ Ctrl+Z (physical KeyY) performs Undo; Ctrl+Y (physical KeyZ) performs Redo.
        let _ = app.update(Message::InsertSnippet("привет".to_owned()));
        assert_eq!(app.editor().text(), "привет");

        let _ = app.update(Message::ShortcutKeyPressed {
            key: keyboard::Key::Character("z".into()),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyY),
            modifiers: keyboard::Modifiers::CTRL,
        });
        assert_eq!(app.editor().text(), "");

        let _ = app.update(Message::ShortcutKeyPressed {
            key: keyboard::Key::Character("y".into()),
            physical_key: keyboard::key::Physical::Code(keyboard::key::Code::KeyZ),
            modifiers: keyboard::Modifiers::CTRL,
        });
        assert_eq!(app.editor().text(), "привет");
    }

    #[test]
    fn copy_feedback_nonce_and_autostart_wiring_preserve_invariants() {
        let mut app = test_app();

        app.copy_feedback = CopyFeedback::Copied;
        app.feedback_nonce = 7;
        let _ = app.update(Message::ClearCopyFeedback(6));
        assert_eq!(app.copy_feedback(), CopyFeedback::Copied);
        let _ = app.update(Message::ClearCopyFeedback(7));
        assert_eq!(app.copy_feedback(), CopyFeedback::None);

        let _ = app.update(Message::ToggleAutostart);
        let pending_gen = app.autostart_generation();
        assert!(app.autostart_pending());
        let _ = app.update(Message::ToggleAutostart);
        assert_eq!(app.autostart_generation(), pending_gen);
        let _ = app.update(Message::AutostartStatusLoaded(0, true));
        assert!(!app.autostart_enabled());
        let _ = app.update(Message::AutostartStatusLoaded(pending_gen, true));
        assert!(app.autostart_enabled());
        let _ = app.update(Message::AutostartToggled(Ok(false)));
        assert!(!app.autostart_pending());
        assert!(!app.autostart_enabled());
    }
}

//! Pure-Rust `iced` UI view composition, messages, and main workspace layout.

mod overlays;
mod styles;
mod titlebar;

use iced::widget::{
    button, column, container, mouse_area, row, scrollable, space, stack, text, text_editor,
    Column, Row,
};
use iced::{keyboard, mouse, Alignment, Background, Border, Color, Element, Fill, Length, Shadow};

use crate::i18n::{dict, format_selection, format_stats, LocaleCode};
use crate::keybindings::{KeybindingsConfig, ShortcutAction};
use crate::keyboard::RUSSIAN_KEYBOARD_ROWS;
use crate::prefs::AppPrefs;
use crate::theme::ThemePalette;
use crate::translit::MAPPING_HINTS;

use self::overlays::{build_about_modal_overlay, build_shortcuts_modal_overlay};
use self::styles::{
    build_vk_key, chip_button, primary_copy_button, stroka_scrollbar_style, subtle_button, to_color,
};
use self::titlebar::{build_app_menu_overlay, build_lang_menu_overlay, build_titlebar};

/// Default pointer travel threshold (logical pixels) before titlebar drag activates OS window move.
pub const TITLEBAR_DRAG_THRESHOLD_PX: f32 = 4.0;
/// Base minimum window width in logical pixels.
pub const MIN_WINDOW_WIDTH: f32 = 480.0;
/// Base minimum window height in logical pixels when optional drawers are collapsed.
pub const MIN_WINDOW_HEIGHT: f32 = 320.0;

/// Computes the minimum window size required so the editor, optional drawers, and footer never clip.
#[must_use]
pub const fn min_window_size(show_hints: bool, show_keyboard: bool) -> iced::Size {
    let min_height = match (show_hints, show_keyboard) {
        (false, false) => MIN_WINDOW_HEIGHT,
        (true, false) => 400.0,
        (false, true) => 440.0,
        (true, true) => 510.0,
    };
    iced::Size::new(MIN_WINDOW_WIDTH, min_height)
}

/// Returns `true` when pointer movement from `origin` to `current` reaches `threshold` pixels.
#[must_use]
pub fn exceeds_drag_threshold(origin: iced::Point, current: iced::Point, threshold: f32) -> bool {
    (current.x - origin.x).hypot(current.y - origin.y) >= threshold
}

/// Semantic copy feedback banner state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopyFeedback {
    None,
    Copied,
    Error,
}

/// Active modal or popover overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveOverlay {
    None,
    AppMenu,
    LanguageMenu,
    ShortcutsModal,
    AboutModal,
}

/// All interactive UI and lifecycle messages handled by `StrokaApp`.
#[derive(Debug, Clone)]
pub enum Message {
    Noop,
    FocusEditor,
    EditorAction(text_editor::Action),
    InsertSnippet(String),
    InsertStressMark,
    VirtualBackspace,
    ToggleShift,
    SetLiveMode(bool),
    ToggleHints,
    ToggleKeyboard,
    ConvertToCyrillic,
    ConvertToLatin,
    ClearEditor,
    UndoClear,
    CopyText {
        hide_after: bool,
    },
    ClearCopyFeedback(u64),
    ToggleAlwaysOnTop,
    ToggleTheme,
    ToggleAutostart,
    ToggleAppMenu,
    OpenKeybindings,
    OpenAbout,
    ToggleLangMenu,
    CloseOverlays,
    SelectLocale(LocaleCode),
    TitlebarPressed,
    TitlebarMoved(iced::Point),
    TitlebarReleased,
    ResizeDrag(iced::window::Direction),
    ToggleMaximize,
    MinimizeWindow,
    HideWindow,
    WindowOpened(iced::window::Id),
    WindowResized(iced::window::Id, iced::Size),
    WindowCloseRequested(iced::window::Id),
    MaximizedChecked(bool),
    MinimizedChecked(Option<bool>),
    ToggleCheckedMinimized(Option<bool>),
    AutostartStatusLoaded(u64, bool),
    AutostartToggled(Result<bool, String>),
    Desktop(crate::desktop::DesktopEvent),
    ThemeFileChanged,
    ShortcutKeyPressed {
        key: keyboard::Key,
        physical_key: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    },
    StartRebindShortcut(ShortcutAction),
    CancelRebindShortcut,
    CaptureShortcutKey {
        key: keyboard::Key,
        physical_key: keyboard::key::Physical,
        modifiers: keyboard::Modifiers,
    },
    ResetKeybindings,
}

/// View-only snapshot passed to UI builders.
#[allow(clippy::struct_excessive_bools)]
pub struct ViewModel<'a> {
    pub editor_id: &'a iced::widget::Id,
    pub editor_scroll_id: &'a iced::widget::Id,
    pub editor_content: &'a text_editor::Content,
    pub window_width: f32,
    pub char_count: usize,
    pub word_count: usize,
    pub selected_chars: usize,
    pub prefs: &'a AppPrefs,
    pub palette: &'a ThemePalette,
    pub maximized: bool,
    pub titlebar_pressed: bool,
    pub hotkey_active: bool,
    pub autostart_enabled: bool,
    pub vk_shift_on: bool,
    pub can_undo_clear: bool,
    pub copy_feedback: CopyFeedback,
    pub overlay: ActiveOverlay,
    pub recording_shortcut: Option<ShortcutAction>,
    pub binding_error: Option<&'a str>,
}

fn build_toolbar<'a>(vm: &ViewModel<'a>) -> Element<'a, Message> {
    let pal = vm.palette;
    let strings = dict(vm.prefs.locale);

    let bg_surface = to_color(pal.bg_surface);
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let border_subtle = to_color(pal.border_subtle);
    let border_accent = to_color(pal.border_accent);
    let text_muted = to_color(pal.text_muted);
    let text_primary = to_color(pal.text_primary);
    let text_accent = to_color(pal.text_accent);

    let seg_btn = |label: &'a str, selected: bool, target_live: bool| -> Element<'a, Message> {
        button(text(label).size(13))
            .padding([4, 12])
            .on_press(Message::SetLiveMode(target_live))
            .style(move |_theme, status| {
                let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
                let (bg, bcol, fg) = if selected {
                    (bg_surface_2, border_accent, text_accent)
                } else if hovered {
                    (Color::TRANSPARENT, Color::TRANSPARENT, text_primary)
                } else {
                    (Color::TRANSPARENT, Color::TRANSPARENT, text_muted)
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: fg,
                    border: Border {
                        color: bcol,
                        width: 1.0,
                        radius: 4.0.into(),
                    },
                    shadow: Shadow::default(),
                    snap: true,
                }
            })
            .into()
    };

    let segmented = container(
        row![
            seg_btn(&strings.toolbar.mode_russian, vm.prefs.live_enabled, true),
            seg_btn(&strings.toolbar.mode_latin, !vm.prefs.live_enabled, false),
        ]
        .spacing(2),
    )
    .padding(2)
    .style(move |_theme| container::Style {
        background: Some(Background::Color(bg_surface)),
        border: Border {
            color: border_subtle,
            width: 1.0,
            radius: 6.0.into(),
        },
        ..container::Style::default()
    });

    let right_toggles = row![
        subtle_button(
            &strings.toolbar.map_label,
            vm.prefs.show_hints,
            Some(Message::ToggleHints),
            pal,
        ),
        subtle_button(
            &strings.toolbar.keys_label,
            vm.prefs.show_keyboard,
            Some(Message::ToggleKeyboard),
            pal,
        ),
    ]
    .spacing(6);

    row![
        segmented,
        space::horizontal().width(Length::Fill),
        right_toggles,
    ]
    .align_y(Alignment::Center)
    .into()
}

fn build_hints_panel<'a>(vm: &ViewModel<'a>) -> Element<'a, Message> {
    let pal = vm.palette;
    let bg_surface = to_color(pal.bg_surface);
    let border_subtle = to_color(pal.border_subtle);

    let chips = Row::with_children(
        MAPPING_HINTS
            .iter()
            .map(|hint| chip_button(hint.lat, hint.cyr, pal)),
    )
    .spacing(6)
    .width(Fill)
    .wrap()
    .vertical_spacing(6);

    container(chips)
        .width(Fill)
        .padding(10)
        .style(move |_theme| container::Style {
            background: Some(Background::Color(bg_surface)),
            border: Border {
                color: border_subtle,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

fn build_virtual_keyboard<'a>(vm: &ViewModel<'a>) -> Element<'a, Message> {
    let pal = vm.palette;
    let strings = dict(vm.prefs.locale);
    let bg_surface = to_color(pal.bg_surface);
    let border_subtle = to_color(pal.border_subtle);

    let mut rows_col = Column::new().spacing(4);
    for key_row in RUSSIAN_KEYBOARD_ROWS {
        let mut r = Row::new().spacing(4);
        for key in key_row {
            let glyph = key.glyph(vm.vk_shift_on);
            r = r.push(build_vk_key(
                glyph,
                1,
                false,
                false,
                Message::InsertSnippet(glyph.to_owned()),
                pal,
            ));
        }
        rows_col = rows_col.push(r);
    }

    let bottom_row = row![
        build_vk_key(
            &strings.keyboard.shift,
            2,
            true,
            vm.vk_shift_on,
            Message::ToggleShift,
            pal,
        ),
        build_vk_key(
            &strings.keyboard.space,
            4,
            true,
            false,
            Message::InsertSnippet(" ".to_owned()),
            pal,
        ),
        build_vk_key("´", 1, false, false, Message::InsertStressMark, pal,),
        build_vk_key(
            &strings.keyboard.backspace,
            2,
            true,
            false,
            Message::VirtualBackspace,
            pal,
        ),
    ]
    .spacing(4);

    rows_col = rows_col.push(bottom_row);

    container(rows_col)
        .width(Fill)
        .padding(8)
        .style(move |_theme| container::Style {
            background: Some(Background::Color(bg_surface)),
            border: Border {
                color: border_subtle,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        })
        .into()
}

/// Resolves an `iced` text-editor key press against open overlays and custom shortcuts.
#[must_use]
pub fn editor_key_binding(
    key_press: text_editor::KeyPress,
    overlay_open: bool,
    keybindings: &KeybindingsConfig,
) -> Option<text_editor::Binding<Message>> {
    if overlay_open
        || keybindings.blocks_editor_key(
            &key_press.key,
            key_press.physical_key,
            key_press.modifiers,
        )
    {
        None
    } else {
        text_editor::Binding::from_key_press(key_press)
    }
}

fn build_editor<'a>(vm: &ViewModel<'a>) -> Element<'a, Message> {
    let pal = vm.palette;
    let strings = dict(vm.prefs.locale);

    let bg_surface = to_color(pal.bg_surface);
    let border_subtle = to_color(pal.border_subtle);
    let border_accent = to_color(pal.border_accent);
    let text_primary = to_color(pal.text_primary);
    let text_muted = to_color(pal.text_muted);
    let selection_bg = to_color(pal.bg_accent_soft);
    let card_border = if vm.overlay == ActiveOverlay::None {
        border_accent
    } else {
        border_subtle
    };

    let keybindings = vm.prefs.keybindings;
    let overlay_open = vm.overlay != ActiveOverlay::None;
    let editor_min_height = match (vm.prefs.show_hints, vm.prefs.show_keyboard) {
        (true, true) => 68.0,
        (true, false) | (false, true) => 96.0,
        (false, false) => 136.0,
    };

    let editor = text_editor(vm.editor_content)
        .id(vm.editor_id.clone())
        .placeholder(&strings.editor.placeholder)
        .height(Length::Shrink)
        .min_height(editor_min_height)
        .size(16)
        .padding(12)
        .on_action(Message::EditorAction)
        .key_binding(move |key_press| editor_key_binding(key_press, overlay_open, &keybindings))
        .style(move |_theme, _status| text_editor::Style {
            background: Background::Color(Color::TRANSPARENT),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 0.0.into(),
            },
            placeholder: text_muted,
            value: text_primary,
            selection: selection_bg,
        });

    let scroller = scrollable(editor)
        .id(vm.editor_scroll_id.clone())
        .width(Fill)
        .height(Length::Shrink)
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(5)
                .scroller_width(5)
                .margin(3),
        ))
        .spacing(2)
        .style(move |_theme, status| stroka_scrollbar_style(pal, status));

    let editor_card = container(scroller)
        .width(Fill)
        .height(Length::Shrink)
        .padding(1)
        .style(move |_theme| container::Style {
            background: Some(Background::Color(bg_surface)),
            border: Border {
                color: card_border,
                width: 1.0,
                radius: 8.0.into(),
            },
            ..container::Style::default()
        });

    mouse_area(container(editor_card).width(Fill).height(Fill))
        .on_press(Message::FocusEditor)
        .into()
}

fn build_footer_meta<'a>(
    vm: &ViewModel<'a>,
    stats_text: String,
    selection_text: Option<String>,
) -> Element<'a, Message> {
    let pal = vm.palette;
    let strings = dict(vm.prefs.locale);

    let border_subtle = to_color(pal.border_subtle);
    let text_muted = to_color(pal.text_muted);
    let text_primary = to_color(pal.text_primary);
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let bg_danger = to_color(pal.bg_danger_soft);
    let border_danger = to_color(pal.border_danger);
    let text_danger = to_color(pal.text_danger);

    let mut meta = row![text(stats_text).size(12).color(text_muted)]
        .spacing(8)
        .align_y(Alignment::Center);

    if let Some(sel) = selection_text {
        meta = meta.push(text(sel).size(12).color(text_primary));
    }

    if vm.copy_feedback == CopyFeedback::Error {
        meta = meta.push(
            container(
                text(&strings.actions.copy_error)
                    .size(11)
                    .color(text_danger),
            )
            .padding([2, 8])
            .style(move |_theme| container::Style {
                background: Some(Background::Color(bg_danger)),
                border: Border {
                    color: border_danger,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                ..container::Style::default()
            }),
        );
    } else if vm.can_undo_clear {
        meta = meta.push(
            button(
                text(&strings.actions.undo_clear)
                    .size(11)
                    .color(text_primary),
            )
            .padding([2, 8])
            .on_press(Message::UndoClear)
            .style(move |_theme, _status| button::Style {
                background: Some(Background::Color(bg_surface_2)),
                text_color: text_primary,
                border: Border {
                    color: border_subtle,
                    width: 1.0,
                    radius: 4.0.into(),
                },
                shadow: Shadow::default(),
                snap: true,
            }),
        );
    }

    meta.into()
}

#[allow(clippy::cast_precision_loss)]
fn estimate_text_width(text_len_chars: usize, px_per_char: f32) -> f32 {
    (text_len_chars as f32) * px_per_char
}

fn footer_uses_two_rows(
    vm: &ViewModel<'_>,
    stats_text: &str,
    selection_text: Option<&str>,
    copy_label: &str,
) -> bool {
    let strings = dict(vm.prefs.locale);
    let mut meta_width = estimate_text_width(stats_text.chars().count(), 7.2);
    if let Some(sel) = selection_text {
        meta_width += 8.0 + estimate_text_width(sel.chars().count(), 7.2);
    }
    if vm.copy_feedback == CopyFeedback::Error {
        meta_width += 26.0 + estimate_text_width(strings.actions.copy_error.chars().count(), 7.0);
    } else if vm.can_undo_clear {
        meta_width += 26.0 + estimate_text_width(strings.actions.undo_clear.chars().count(), 7.0);
    }

    let action_chars = strings.actions.to_cyrillic.chars().count()
        + strings.actions.to_latin.chars().count()
        + strings.actions.clear.chars().count()
        + copy_label.chars().count();
    let actions_width = 130.0 + estimate_text_width(action_chars, 8.0);
    let required_width = 32.0 + 10.0 + meta_width + actions_width + 32.0;

    vm.window_width < required_width
}

fn build_footer<'a>(vm: &ViewModel<'a>) -> Element<'a, Message> {
    let pal = vm.palette;
    let strings = dict(vm.prefs.locale);
    let border_subtle = to_color(pal.border_subtle);

    let has_text = vm.char_count > 0;
    let stats_text = format_stats(vm.prefs.locale, vm.char_count, vm.word_count);
    let selection_text =
        (vm.selected_chars > 0).then(|| format_selection(vm.prefs.locale, vm.selected_chars));

    let copy_label = match vm.copy_feedback {
        CopyFeedback::Copied => strings.actions.copied.as_str(),
        CopyFeedback::None | CopyFeedback::Error => strings.actions.copy.as_str(),
    };
    let two_rows = footer_uses_two_rows(vm, &stats_text, selection_text.as_deref(), copy_label);
    let meta = build_footer_meta(vm, stats_text, selection_text);

    let actions = row![
        subtle_button(
            &strings.actions.to_cyrillic,
            false,
            has_text.then_some(Message::ConvertToCyrillic),
            pal,
        ),
        subtle_button(
            &strings.actions.to_latin,
            false,
            has_text.then_some(Message::ConvertToLatin),
            pal,
        ),
        subtle_button(
            &strings.actions.clear,
            false,
            has_text.then_some(Message::ClearEditor),
            pal,
        ),
        primary_copy_button(copy_label, vm.copy_feedback, has_text, pal),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    // Put Fill on `meta` (or stack into 2 rows when narrow) so `iced` always lays out `actions`
    // in pass 1 with full available width, preventing the rightmost Copy button from clamping.
    let footer_body: Element<'a, Message> = if two_rows {
        column![
            meta,
            row![space::horizontal().width(Fill), actions].align_y(Alignment::Center),
        ]
        .spacing(8)
        .width(Fill)
        .into()
    } else {
        row![container(meta).width(Fill), actions]
            .spacing(10)
            .align_y(Alignment::Center)
            .width(Fill)
            .into()
    };

    column![
        container(space().width(Fill).height(Length::Fixed(1.0))).style(move |_theme| {
            container::Style {
                background: Some(Background::Color(border_subtle)),
                ..container::Style::default()
            }
        }),
        container(footer_body).width(Fill).padding([10, 16]),
    ]
    .into()
}

fn build_resize_handles<'a>() -> Element<'a, Message> {
    const EDGE: f32 = 5.0;
    const CORNER: f32 = 10.0;

    let handle = |width: Length,
                  height: Length,
                  dir: iced::window::Direction,
                  cursor: mouse::Interaction|
     -> Element<'a, Message> {
        mouse_area(space().width(width).height(height))
            .interaction(cursor)
            .on_press(Message::ResizeDrag(dir))
            .into()
    };

    let top_row = row![
        handle(
            Length::Fixed(CORNER),
            Length::Fixed(EDGE),
            iced::window::Direction::NorthWest,
            mouse::Interaction::ResizingDiagonallyDown,
        ),
        handle(
            Fill,
            Length::Fixed(EDGE),
            iced::window::Direction::North,
            mouse::Interaction::ResizingVertically,
        ),
        handle(
            Length::Fixed(CORNER),
            Length::Fixed(EDGE),
            iced::window::Direction::NorthEast,
            mouse::Interaction::ResizingDiagonallyUp,
        ),
    ];

    let mid_row = row![
        handle(
            Length::Fixed(EDGE),
            Fill,
            iced::window::Direction::West,
            mouse::Interaction::ResizingHorizontally,
        ),
        space().width(Fill).height(Fill),
        handle(
            Length::Fixed(EDGE),
            Fill,
            iced::window::Direction::East,
            mouse::Interaction::ResizingHorizontally,
        ),
    ];

    let bottom_row = row![
        handle(
            Length::Fixed(CORNER),
            Length::Fixed(EDGE),
            iced::window::Direction::SouthWest,
            mouse::Interaction::ResizingDiagonallyUp,
        ),
        handle(
            Fill,
            Length::Fixed(EDGE),
            iced::window::Direction::South,
            mouse::Interaction::ResizingVertically,
        ),
        handle(
            Length::Fixed(CORNER),
            Length::Fixed(EDGE),
            iced::window::Direction::SouthEast,
            mouse::Interaction::ResizingDiagonallyDown,
        ),
    ];

    column![top_row, mid_row, bottom_row]
        .width(Fill)
        .height(Fill)
        .into()
}

/// Builds the complete root element tree for the Stroka window.
#[must_use]
pub fn view<'a>(vm: &ViewModel<'a>) -> Element<'a, Message> {
    let pal = vm.palette;
    let bg_app = to_color(pal.bg_app);

    let mut body_col = Column::new().spacing(10).push(build_toolbar(vm));

    if vm.prefs.show_hints {
        body_col = body_col.push(build_hints_panel(vm));
    }

    body_col = body_col.push(build_editor(vm));

    if vm.prefs.show_keyboard {
        body_col = body_col.push(build_virtual_keyboard(vm));
    }

    let main_shell = container(
        column![
            build_titlebar(vm),
            container(body_col.height(Fill))
                .width(Fill)
                .height(Fill)
                .padding([12, 16]),
            build_footer(vm),
        ]
        .width(Fill)
        .height(Fill),
    )
    .width(Fill)
    .height(Fill)
    .style(move |_theme| container::Style {
        background: Some(Background::Color(bg_app)),
        ..container::Style::default()
    });

    match vm.overlay {
        ActiveOverlay::ShortcutsModal => stack![
            main_shell,
            build_shortcuts_modal_overlay(
                vm.prefs.locale,
                &vm.prefs.keybindings,
                vm.recording_shortcut,
                vm.hotkey_active,
                vm.binding_error,
                vm.palette,
            )
        ]
        .into(),
        ActiveOverlay::AboutModal => stack![
            main_shell,
            build_about_modal_overlay(vm.prefs.locale, vm.palette)
        ]
        .into(),
        ActiveOverlay::AppMenu => stack![
            main_shell,
            build_app_menu_overlay(
                vm.prefs.locale,
                vm.autostart_enabled,
                vm.hotkey_active,
                vm.prefs.keybindings.open_keybindings.format(),
                vm.palette,
            )
        ]
        .into(),
        ActiveOverlay::LanguageMenu => stack![
            main_shell,
            build_lang_menu_overlay(vm.prefs.locale, vm.palette)
        ]
        .into(),
        ActiveOverlay::None if !vm.maximized => stack![main_shell, build_resize_handles()].into(),
        ActiveOverlay::None => main_shell.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_threshold_triggers_only_after_minimum_movement() {
        let origin = iced::Point::new(100.0, 20.0);
        assert!(!exceeds_drag_threshold(
            origin,
            iced::Point::new(102.0, 21.0),
            TITLEBAR_DRAG_THRESHOLD_PX
        ));
        assert!(exceeds_drag_threshold(
            origin,
            iced::Point::new(104.0, 20.0),
            TITLEBAR_DRAG_THRESHOLD_PX
        ));
        assert!(exceeds_drag_threshold(
            origin,
            iced::Point::new(103.0, 23.0),
            TITLEBAR_DRAG_THRESHOLD_PX
        ));
    }

    #[test]
    fn min_window_size_scales_with_open_drawers() {
        let base = min_window_size(false, false);
        let hints = min_window_size(true, false);
        let keyboard = min_window_size(false, true);
        let both = min_window_size(true, true);

        assert!((base.width - MIN_WINDOW_WIDTH).abs() < f32::EPSILON);
        assert!((base.height - MIN_WINDOW_HEIGHT).abs() < f32::EPSILON);
        assert!(hints.height > base.height);
        assert!(keyboard.height > hints.height);
        assert!(both.height > keyboard.height);
    }

    #[test]
    fn footer_stacks_into_two_rows_for_russian_or_narrow_windows() {
        let ed_id = iced::widget::Id::unique();
        let scroll_id = iced::widget::Id::unique();
        let content = text_editor::Content::new();
        let pal = ThemePalette::dark();
        let mut prefs = AppPrefs {
            locale: LocaleCode::Ru,
            ..AppPrefs::default()
        };

        let uses_two_rows = |window_width: f32,
                             prefs: &AppPrefs,
                             char_count: usize,
                             selected_chars: usize|
         -> bool {
            let vm = ViewModel {
                editor_id: &ed_id,
                editor_scroll_id: &scroll_id,
                editor_content: &content,
                window_width,
                char_count,
                word_count: 2,
                selected_chars,
                prefs,
                palette: &pal,
                maximized: false,
                titlebar_pressed: false,
                hotkey_active: true,
                autostart_enabled: false,
                vk_shift_on: false,
                can_undo_clear: false,
                copy_feedback: CopyFeedback::None,
                overlay: ActiveOverlay::None,
                recording_shortcut: None,
                binding_error: None,
            };
            let stats = format_stats(prefs.locale, char_count, vm.word_count);
            let sel = (selected_chars > 0).then(|| format_selection(prefs.locale, selected_chars));
            footer_uses_two_rows(
                &vm,
                &stats,
                sel.as_deref(),
                dict(prefs.locale).actions.copy.as_str(),
            )
        };

        // Russian at default 600px wraps cleanly so Copy never gets squished.
        assert!(uses_two_rows(600.0, &prefs, 10, 0));
        assert!(!uses_two_rows(700.0, &prefs, 10, 0));

        // English fits single row at 600px unless extra badges or huge counters push width over.
        prefs.locale = LocaleCode::En;
        assert!(!uses_two_rows(600.0, &prefs, 10, 0));
        assert!(uses_two_rows(480.0, &prefs, 10, 0));
        assert!(uses_two_rows(600.0, &prefs, 10, 5));
        assert!(uses_two_rows(600.0, &prefs, 12_345_678, 0));
    }
}

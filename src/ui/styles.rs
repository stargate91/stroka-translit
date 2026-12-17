//! Embedded SVG assets with cached handles and stateless palette-driven widget builders.

use std::sync::OnceLock;

use iced::widget::{
    button, container, row,
    scrollable::{self, AutoScroll, Rail, Scroller},
    svg, text,
};
use iced::{Alignment, Background, Border, Color, Element, Fill, Font, Length, Shadow};

use crate::css_color::RgbaColor;
use crate::i18n::LocaleCode;
use crate::theme::ThemePalette;
use crate::translit::STRESS_MARK_STR;
use crate::ui::{CopyFeedback, Message};

const LOGO_SVG: &[u8] = include_bytes!("../../assets/stroka-logo.svg");

/// Logical square dimension (px) of icon-only titlebar and modal chrome buttons.
pub const ICON_BUTTON_SIZE: f32 = 24.0;

const PIN_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#FFFFFF" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M7.6 1.8L10.2 4.4L8.3 6.3L8.5 8.2L6.9 6.6L3.6 9.9L2.1 8.4L5.4 5.1L3.8 3.5L5.7 3.7L7.6 1.8Z"/></svg>"##;
const MINIMIZE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#FFFFFF" stroke-width="1.35" stroke-linecap="round"><path d="M2.5 6H9.5"/></svg>"##;
const MAXIMIZE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#FFFFFF" stroke-width="1.35" stroke-linecap="round" stroke-linejoin="round"><rect x="2.5" y="2.5" width="7" height="7" rx="1"/></svg>"##;
const RESTORE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#FFFFFF" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><rect x="2.2" y="4" width="5.8" height="5.8" rx="0.9"/><path d="M4.3 4V3.1A0.9 0.9 0 0 1 5.2 2.2H8.9A0.9 0.9 0 0 1 9.8 3.1V6.8A0.9 0.9 0 0 1 8.9 7.7H8"/></svg>"##;
const CLOSE_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#FFFFFF" stroke-width="1.35" stroke-linecap="round"><path d="M3 3L9 9M9 3L3 9"/></svg>"##;
const SUN_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#FFFFFF" stroke-width="1.25" stroke-linecap="round"><circle cx="6" cy="6" r="2.2"/><path d="M6 1.5V2.5M6 9.5V10.5M1.5 6H2.5M9.5 6H10.5M2.8 2.8L3.5 3.5M8.5 8.5L9.2 9.2M9.2 2.8L8.5 3.5M3.5 8.5L2.8 9.2"/></svg>"##;
const MOON_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#FFFFFF" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M8.8 7.5A3.6 3.6 0 0 1 4.5 3.2A3.7 3.7 0 1 0 8.8 7.5Z"/></svg>"##;
const MENU_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12" fill="none" stroke="#FFFFFF" stroke-width="1.3" stroke-linecap="round"><path d="M2 3.2H10M2 6H10M2 8.8H10"/></svg>"##;

const FLAG_EN_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 12"><rect width="18" height="12" fill="#012169"/><path d="M0 0L18 12M18 0L0 12" stroke="#FFF" stroke-width="2.2"/><path d="M0 0L18 12M18 0L0 12" stroke="#C8102E" stroke-width="1.1"/><path d="M9 0V12M0 6H18" stroke="#FFF" stroke-width="3.4"/><path d="M9 0V12M0 6H18" stroke="#C8102E" stroke-width="2"/></svg>"##;
const FLAG_HU_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 12"><rect width="18" height="4" y="0" fill="#CE2939"/><rect width="18" height="4" y="4" fill="#FFF"/><rect width="18" height="4" y="8" fill="#477050"/></svg>"##;
const FLAG_RU_SVG: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 12"><rect width="18" height="4" y="0" fill="#FFF"/><rect width="18" height="4" y="4" fill="#0039A6"/><rect width="18" height="4" y="8" fill="#D52B1E"/></svg>"##;

/// Symbolic chrome icon variants cached across frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChromeIcon {
    Pin,
    Minimize,
    Maximize,
    Restore,
    Close,
    Sun,
    Moon,
    Menu,
}

fn cached_svg(cell: &OnceLock<svg::Handle>, bytes: &'static [u8]) -> svg::Handle {
    cell.get_or_init(|| svg::Handle::from_memory(bytes)).clone()
}

#[must_use]
pub fn logo_handle() -> svg::Handle {
    static HANDLE: OnceLock<svg::Handle> = OnceLock::new();
    cached_svg(&HANDLE, LOGO_SVG)
}

#[must_use]
pub fn flag_handle(locale: LocaleCode) -> svg::Handle {
    static EN: OnceLock<svg::Handle> = OnceLock::new();
    static HU: OnceLock<svg::Handle> = OnceLock::new();
    static RU: OnceLock<svg::Handle> = OnceLock::new();
    match locale {
        LocaleCode::En => cached_svg(&EN, FLAG_EN_SVG),
        LocaleCode::Hu => cached_svg(&HU, FLAG_HU_SVG),
        LocaleCode::Ru => cached_svg(&RU, FLAG_RU_SVG),
    }
}

#[must_use]
pub fn chrome_icon_handle(icon: ChromeIcon) -> svg::Handle {
    static PIN: OnceLock<svg::Handle> = OnceLock::new();
    static MIN: OnceLock<svg::Handle> = OnceLock::new();
    static MAX: OnceLock<svg::Handle> = OnceLock::new();
    static RESTORE: OnceLock<svg::Handle> = OnceLock::new();
    static CLOSE: OnceLock<svg::Handle> = OnceLock::new();
    static SUN: OnceLock<svg::Handle> = OnceLock::new();
    static MOON: OnceLock<svg::Handle> = OnceLock::new();
    static MENU: OnceLock<svg::Handle> = OnceLock::new();

    match icon {
        ChromeIcon::Pin => cached_svg(&PIN, PIN_SVG),
        ChromeIcon::Minimize => cached_svg(&MIN, MINIMIZE_SVG),
        ChromeIcon::Maximize => cached_svg(&MAX, MAXIMIZE_SVG),
        ChromeIcon::Restore => cached_svg(&RESTORE, RESTORE_SVG),
        ChromeIcon::Close => cached_svg(&CLOSE, CLOSE_SVG),
        ChromeIcon::Sun => cached_svg(&SUN, SUN_SVG),
        ChromeIcon::Moon => cached_svg(&MOON, MOON_SVG),
        ChromeIcon::Menu => cached_svg(&MENU, MENU_SVG),
    }
}

#[must_use]
pub fn to_color(c: RgbaColor) -> Color {
    Color::from_rgba8(c.r, c.g, c.b, f32::from(c.a) / 255.0)
}

pub fn tinted_icon<'a>(icon: ChromeIcon, size: f32, tint: Color) -> svg::Svg<'a> {
    svg(chrome_icon_handle(icon))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(tint) })
}

pub fn chip_button<'a>(
    lat: &'static str,
    cyr: &'static str,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let bg_hover = to_color(pal.bg_hover);
    let border_subtle = to_color(pal.border_subtle);
    let border_strong = to_color(pal.border_strong);
    let muted = to_color(pal.text_muted);
    let primary = to_color(pal.text_primary);

    let (display_cyr, on_press) = if cyr == STRESS_MARK_STR {
        ("´", Message::InsertStressMark)
    } else {
        (cyr, Message::InsertSnippet(cyr.to_owned()))
    };

    button(
        row![
            text(lat).size(11).color(muted).font(Font::MONOSPACE),
            text(display_cyr).size(13).color(primary),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding([3, 7])
    .on_press(on_press)
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        button::Style {
            background: Some(Background::Color(if hovered {
                bg_hover
            } else {
                bg_surface_2
            })),
            text_color: primary,
            border: Border {
                color: if hovered {
                    border_strong
                } else {
                    border_subtle
                },
                width: 1.0,
                radius: 4.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    })
    .into()
}

pub fn subtle_button<'a>(
    label: &'a str,
    active: bool,
    on_press: Option<Message>,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_surface = to_color(pal.bg_surface);
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let bg_accent_soft = to_color(pal.bg_accent_soft);
    let border_subtle = to_color(pal.border_subtle);
    let border_strong = to_color(pal.border_strong);
    let border_accent = to_color(pal.border_accent);
    let text_primary = to_color(pal.text_primary);
    let text_accent = to_color(pal.text_accent);
    let text_muted = to_color(pal.text_muted);

    let mut btn = button(text(label).size(13).wrapping(text::Wrapping::None)).padding([5, 11]);
    if let Some(msg) = on_press {
        btn = btn.on_press(msg);
    }

    btn.style(move |_theme, status| {
        let (bg, border_color, fg) = match status {
            button::Status::Disabled => (bg_surface, border_subtle, text_muted),
            button::Status::Hovered | button::Status::Pressed if active => {
                (bg_accent_soft, border_accent, text_accent)
            }
            button::Status::Hovered | button::Status::Pressed => {
                (bg_surface_2, border_strong, text_primary)
            }
            button::Status::Active if active => (bg_accent_soft, border_accent, text_accent),
            button::Status::Active => (bg_surface, border_subtle, text_primary),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 6.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    })
    .into()
}

pub fn primary_copy_button<'a>(
    label: &'a str,
    feedback: CopyFeedback,
    enabled: bool,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_accent = to_color(pal.bg_accent);
    let bg_accent_hover = to_color(pal.bg_accent_hover);
    let on_accent = to_color(pal.color_on_accent);
    let bg_success = to_color(pal.bg_success_soft);
    let border_success = to_color(pal.border_success);
    let text_success = to_color(pal.text_success);
    let bg_danger = to_color(pal.bg_danger_soft);
    let border_danger = to_color(pal.border_danger);
    let text_danger = to_color(pal.text_danger);
    let bg_surface = to_color(pal.bg_surface);
    let border_subtle = to_color(pal.border_subtle);
    let text_muted = to_color(pal.text_muted);

    let mut btn = button(text(label).size(13).wrapping(text::Wrapping::None)).padding([5, 13]);
    if enabled {
        btn = btn.on_press(Message::CopyText { hide_after: false });
    }

    btn.style(move |_theme, status| {
        let (bg, border_color, fg) = match feedback {
            CopyFeedback::Copied => (bg_success, border_success, text_success),
            CopyFeedback::Error => (bg_danger, border_danger, text_danger),
            CopyFeedback::None => match status {
                button::Status::Disabled => (bg_surface, border_subtle, text_muted),
                button::Status::Hovered | button::Status::Pressed => {
                    (bg_accent_hover, Color::TRANSPARENT, on_accent)
                }
                button::Status::Active => (bg_accent, Color::TRANSPARENT, on_accent),
            },
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: 6.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    })
    .into()
}

pub fn win_icon_button<'a>(
    icon: ChromeIcon,
    active: bool,
    is_close: bool,
    msg: Message,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let bg_accent_soft = to_color(pal.bg_accent_soft);
    let border_accent = to_color(pal.border_accent);
    let bg_danger = to_color(pal.bg_danger_soft);
    let text_danger = to_color(pal.text_danger);
    let text_muted = to_color(pal.text_muted);
    let text_primary = to_color(pal.text_primary);
    let text_accent = to_color(pal.text_accent);

    let tint = if active { text_accent } else { text_primary };

    button(
        container(tinted_icon(icon, 12.0, tint))
            .width(Length::Fixed(ICON_BUTTON_SIZE))
            .height(Length::Fixed(ICON_BUTTON_SIZE))
            .center_x(Length::Fixed(ICON_BUTTON_SIZE))
            .center_y(Length::Fixed(ICON_BUTTON_SIZE)),
    )
    .padding(0)
    .on_press(msg)
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, border_col, fg) = if is_close && hovered {
            (bg_danger, Color::TRANSPARENT, text_danger)
        } else if active {
            (bg_accent_soft, border_accent, text_accent)
        } else if hovered {
            (bg_surface_2, Color::TRANSPARENT, text_primary)
        } else {
            (Color::TRANSPARENT, Color::TRANSPARENT, text_muted)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_col,
                width: 1.0,
                radius: 5.0.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    })
    .into()
}

pub fn build_vk_key<'a>(
    label: &'a str,
    fill_portion: u16,
    is_fn: bool,
    is_active: bool,
    msg: Message,
    pal: &ThemePalette,
) -> Element<'a, Message> {
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let bg_hover = to_color(pal.bg_hover);
    let bg_accent_soft = to_color(pal.bg_accent_soft);
    let border_subtle = to_color(pal.border_subtle);
    let border_strong = to_color(pal.border_strong);
    let border_accent = to_color(pal.border_accent);
    let text_primary = to_color(pal.text_primary);
    let text_muted = to_color(pal.text_muted);
    let text_accent = to_color(pal.text_accent);

    button(
        container(text(label).size(if is_fn { 11 } else { 14 }))
            .width(Fill)
            .height(Length::Fixed(28.0))
            .center_x(Fill)
            .center_y(Length::Fixed(28.0)),
    )
    .width(Length::FillPortion(fill_portion))
    .padding(0)
    .on_press(msg)
    .style(move |_theme, status| {
        let hovered = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let (bg, bcol, fg) = if is_active {
            (bg_accent_soft, border_accent, text_accent)
        } else if hovered {
            (bg_hover, border_strong, text_primary)
        } else {
            (
                bg_surface_2,
                border_subtle,
                if is_fn { text_muted } else { text_primary },
            )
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
}

/// Custom Stroka pill scrollbar styled directly from `ThemePalette` tokens.
#[must_use]
pub fn stroka_scrollbar_style(pal: &ThemePalette, status: scrollable::Status) -> scrollable::Style {
    let bg_surface_2 = to_color(pal.bg_surface_2);
    let bg_popover = to_color(pal.bg_popover);
    let border_strong = to_color(pal.border_strong);
    let border_accent = to_color(pal.border_accent);
    let text_primary = to_color(pal.text_primary);
    let text_muted = to_color(pal.text_muted);

    let (thumb_hovered, thumb_dragged) = match status {
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered,
            ..
        } => (is_vertical_scrollbar_hovered, false),
        scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged,
            ..
        } => (false, is_vertical_scrollbar_dragged),
        scrollable::Status::Active { .. } => (false, false),
    };

    let rail_bg = if thumb_hovered || thumb_dragged {
        Some(Background::Color(bg_surface_2))
    } else {
        Some(Background::Color(Color {
            a: bg_surface_2.a * 0.45,
            ..bg_surface_2
        }))
    };

    let scroller_color = if thumb_dragged {
        text_primary
    } else if thumb_hovered {
        text_muted
    } else {
        border_strong
    };

    let rail = Rail {
        background: rail_bg,
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 999.0.into(),
        },
        scroller: Scroller {
            background: Background::Color(scroller_color),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: 999.0.into(),
            },
        },
    };

    scrollable::Style {
        container: container::Style::default(),
        vertical_rail: rail,
        horizontal_rail: rail,
        gap: None,
        auto_scroll: AutoScroll {
            background: Background::Color(bg_popover),
            border: Border {
                color: border_accent,
                width: 1.0,
                radius: 999.0.into(),
            },
            shadow: Shadow::default(),
            icon: text_primary,
        },
    }
}

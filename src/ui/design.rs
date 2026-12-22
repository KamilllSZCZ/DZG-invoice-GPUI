//! Shared visual roles for GPUI Kit controls and workspace surfaces.
use super::*;
use gpui_kit::component::{Icon, Sizable};

pub(super) const ORANGE: u32 = 0xff6f00;
pub(super) const VIOLET: u32 = 0x9c27b0;
pub(super) const INK: u32 = 0x141518;
pub(super) const CAPTION: f32 = 12.;
pub(super) const BODY: f32 = 14.;
pub(super) const HEADING: f32 = 18.;
pub(super) const TITLE: f32 = 25.;
pub(super) const RADIUS: f32 = 7.;
pub(super) const CARD_RADIUS: f32 = 12.;

pub(super) struct Spacing {
    pub gap: Pixels,
    pub inset: Pixels,
    pub nav_height: Pixels,
}
impl Spacing {
    pub fn new(compact: bool) -> Self {
        let (gap, inset, nav_height) = if compact {
            (8., 16., 32.)
        } else {
            (16., 24., 38.)
        };
        Self {
            gap: px(gap),
            inset: px(inset),
            nav_height: px(nav_height),
        }
    }
}

struct Palette {
    canvas: u32,
    sidebar: u32,
    surface: u32,
    active: u32,
    border: u32,
    text: u32,
    muted: u32,
    focus: u32,
    accent: u32,
    success: u32,
    warning: u32,
    error: u32,
}
const DARK: Palette = Palette {
    canvas: 0x101114,
    sidebar: 0x15161a,
    surface: 0x1b1d22,
    active: 0x24262d,
    border: 0x30323a,
    text: 0xf5f5f7,
    muted: 0xa1a1aa,
    focus: 0xff913e,
    accent: 0xd9a0ef,
    success: 0x55d88b,
    warning: 0xf7b849,
    error: 0xff8989,
};
const LIGHT: Palette = Palette {
    canvas: 0xf5f6f9,
    sidebar: 0xfbfbfd,
    surface: 0xffffff,
    active: 0xe9ebf1,
    border: 0xdadce4,
    text: 0x191b21,
    muted: 0x535866,
    focus: 0xa34000,
    accent: 0x802294,
    success: 0x126438,
    warning: 0x854700,
    error: 0xb4232a,
};

pub fn apply_theme(p: &AppPreferences, cx: &mut App) {
    match p.theme.as_deref() {
        Some("system") => Theme::sync_system_appearance(None, cx),
        Some("light") => Theme::change(ThemeMode::Light, None, cx),
        _ => Theme::change(ThemeMode::Dark, None, cx),
    }
    Theme::update(cx, |t| {
        let p = if t.is_dark() { DARK } else { LIGHT };
        // Never start the Win32 cursor timer during a native modal loop.
        t.cursor_blink = gpui_kit::base::input::CursorBlink::steady();
        t.font_family = "Segoe UI".into();
        t.font_size = px(16.);
        t.radius = px(RADIUS);
        t.radius_lg = px(CARD_RADIUS);
        t.background = rgb(p.canvas).into();
        t.foreground = rgb(p.text).into();
        t.muted_foreground = rgb(p.muted).into();
        t.sidebar = rgb(p.sidebar).into();
        t.sidebar_foreground = t.foreground;
        t.title_bar = t.sidebar;
        t.border = rgb(p.border).into();
        t.title_bar_border = t.border;
        t.sidebar_border = t.border;
        t.table = rgb(p.surface).into();
        t.popover = t.table;
        t.popover_foreground = t.foreground;
        t.muted = rgb(p.active).into();
        t.list_hover = t.muted;
        t.accent = t.muted;
        t.accent_foreground = t.foreground;
        t.primary = rgb(ORANGE).into();
        t.primary_foreground = rgb(INK).into();
        t.ring = rgb(p.focus).into();
        t.caret = t.ring;
        t.link = rgb(p.accent).into();
        t.selection = Hsla::from(rgb(VIOLET)).opacity(0.28);
        t.input = rgb(if t.is_dark() { 0x454954 } else { 0xbac0cd }).into();
        t.button_primary = t.primary;
        t.button_primary_foreground = t.primary_foreground;
        t.button_primary_hover = rgb(0xff8933).into();
        t.button_primary_active = rgb(0xf26700).into();
        t.button = t.table;
        t.button_foreground = t.foreground;
        t.button_hover = t.muted;
        t.button_active = t.border;
        t.success = rgb(0x22c55e).into();
        t.warning = rgb(0xf59e0b).into();
        t.danger = rgb(0xef4444).into();
        t.success_foreground = rgb(p.success).into();
        t.warning_foreground = rgb(p.warning).into();
        t.danger_foreground = rgb(p.error).into();
        t.button_danger = rgb(0xb4232a).into();
        t.button_danger_hover = rgb(0x9e1d23).into();
        t.button_danger_active = rgb(0x82181d).into();
        t.button_danger_foreground = rgb(0xffffff).into();
    });
}

pub(super) fn icon(name: Glyph, size: f32, color: Hsla) -> Icon {
    Icon::new(name).with_size(px(size)).text_color(color)
}
pub(super) fn caption(t: &Theme) -> Div {
    div().text_size(px(CAPTION)).text_color(t.muted_foreground)
}
pub(super) fn heading() -> Div {
    div()
        .text_size(px(HEADING))
        .font_weight(FontWeight::SEMIBOLD)
}
pub(super) fn card(t: &Theme) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .min_w_0()
        .bg(t.table)
        .border_1()
        .border_color(t.border)
        .rounded(px(CARD_RADIUS))
}
pub(super) fn badge(t: &Theme, issued: bool) -> Div {
    let (label, tint, fg) = if issued {
        ("Wystawiona", t.success, t.success_foreground)
    } else {
        ("Szkic", t.warning, t.warning_foreground)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap_1p5()
        .rounded_full()
        .px_2()
        .py_1()
        .bg(tint.opacity(0.09))
        .text_size(px(CAPTION))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(div().size(px(6.)).rounded_full().bg(tint))
        .child(label)
}
pub(super) fn table_row(t: &Theme) -> Div {
    let hover = t.muted;
    div()
        .flex()
        .items_center()
        .flex_none()
        .gap_3()
        .px_4()
        .py_3()
        .border_t_1()
        .border_color(t.border)
        .hover(move |d| d.bg(hover))
}
pub(super) fn table_header(t: &Theme) -> Div {
    caption(t)
        .flex()
        .flex_none()
        .items_center()
        .gap_3()
        .px_4()
        .py_2()
        .font_weight(FontWeight::SEMIBOLD)
}
pub(super) fn empty(t: &Theme, glyph: Glyph, title: &'static str, hint: &'static str) -> Div {
    card(t)
        .items_center()
        .gap_2()
        .px_4()
        .py_8()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(CARD_RADIUS))
                .size(px(48.))
                .mb_1()
                .bg(t.link.opacity(0.10))
                .child(icon(glyph, 24., t.link)),
        )
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(caption(t).text_center().child(hint))
}
pub(super) fn loading(t: &Theme, label: &'static str) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap_3()
        .p_5()
        .text_color(t.muted_foreground)
        .child(gpui_kit::component::spinner::Spinner::new().color(t.ring))
        .child(label)
}

#[cfg(test)]
mod tests {
    use super::{DARK, INK, LIGHT, ORANGE};
    fn luminance(c: u32) -> f64 {
        let channel = |s: u32| {
            let v = f64::from((c >> s) & 255) / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0)
    }
    #[test]
    fn text_contrast() {
        fn check(a: u32, b: u32) {
            let (x, y) = (luminance(a), luminance(b));
            assert!(
                (x.max(y) + 0.05) / (x.min(y) + 0.05) >= 4.5,
                "{a:x} on {b:x}"
            );
        }
        for p in [DARK, LIGHT] {
            for bg in [p.canvas, p.sidebar, p.surface, p.active] {
                for fg in [
                    p.text, p.muted, p.accent, p.error, p.warning, p.success, p.focus,
                ] {
                    check(fg, bg)
                }
            }
        }
        for bg in [ORANGE, 0xff8933, 0xf26700] {
            check(INK, bg)
        }
        for bg in [0xb4232a, 0x9e1d23, 0x82181d] {
            check(0xffffff, bg);
        }
    }
}

use super::*;
use gpui_kit::component::{
    Sizable,
    menu::{DropdownMenu, PopupMenuItem},
};
use std::time::Duration;

fn glyph(page: Page) -> Glyph {
    match page {
        Page::Home => Glyph::LayoutDashboard,
        Page::Invoice => Glyph::FilePlus,
        Page::History => Glyph::ReceiptText,
        Page::Drafts => Glyph::FilePenLine,
        Page::Help => Glyph::BookOpen,
        Page::About => Glyph::Info,
        Page::Customers | Page::CustomerEditor => Glyph::Users,
        Page::Catalog | Page::ItemEditor => Glyph::Package,
        Page::Company => Glyph::Settings,
        Page::Defaults => Glyph::SlidersHorizontal,
        Page::Series => Glyph::ListOrdered,
        Page::Appearance => Glyph::Palette,
        Page::Preferences => Glyph::Settings2,
        Page::Backup => Glyph::DatabaseBackup,
    }
}

impl Workspace {
    pub(super) fn jump(&mut self, dest: Page, w: &mut Window, cx: &mut Context<Self>) {
        if dest != self.form.page || matches!(dest, Page::Invoice | Page::History) {
            self.confirm_discard(w, cx, move |v, w, cx| v.navigate(dest, w, cx));
        }
    }
    pub(super) fn title_bar(&self, t: &Theme) -> TitleBar {
        TitleBar::new().child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .pl_2()
                .text_size(px(13.))
                .child(img(self.mark.clone()).size(px(21.)))
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Dual Zone Garage"),
                )
                .child(div().w(px(1.)).h(px(14.)).mx_1().bg(t.border))
                .child(caption(t).child("Faktury")),
        )
    }
    pub(super) fn sidebar(&self, narrow: bool, spacing: &Spacing, cx: &Context<Self>) -> Div {
        let t = Theme::global(cx);
        let rail = narrow || self.collapsed;
        let mut nav = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .id("nav-scroll")
            .overflow_y_scroll()
            .px_3()
            .py_3()
            .gap_1();
        for (i, (dest, label)) in MENU.into_iter().enumerate() {
            let group = match dest {
                Page::Home => Some("PRZEGLĄD"),
                Page::Invoice => Some("DOKUMENTY"),
                Page::Customers => Some("KARTOTEKI"),
                Page::Backup => Some("SYSTEM"),
                _ => None,
            };
            if dest == Page::Help {
                nav = nav
                    .child(div().flex_1())
                    .child(div().h(px(1.)).bg(t.border).my_2());
            }
            if let Some(group) = group {
                if !rail {
                    nav = nav.child(
                        caption(t)
                            .font_weight(FontWeight::SEMIBOLD)
                            .px_3()
                            .py_1()
                            .when(i > 0, |d| d.mt_2())
                            .child(group),
                    );
                } else if i != 0 {
                    nav = nav.child(div().h(px(1.)).bg(t.border).my_1());
                }
            }
            let active = self.form.page.parent() == dest
                || (dest == Page::Company && self.form.page.settings());
            let color = if active { t.ring } else { t.muted_foreground };
            let mut item = Button::new(("nav", i))
                .ghost()
                .tab_stop(true)
                .aria_selected(active)
                .accessibility_label(label)
                .w_full()
                .h(spacing.nav_height)
                .rounded(px(RADIUS))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .flex_1()
                        .min_w_0()
                        .when(rail, |d| d.justify_center())
                        .child(icon(glyph(dest), 17., color))
                        .when(!rail, |d| {
                            d.child(
                                div()
                                    .text_size(px(BODY))
                                    .text_color(if active { t.ring } else { t.foreground })
                                    .child(label),
                            )
                        }),
                )
                .when(active, |b| {
                    b.bg(t.primary.opacity(0.10))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .on_click(cx.listener(move |v, _, w, cx| v.jump(dest, w, cx)));
            if rail {
                item = item.tooltip(label)
            }
            nav = nav.child(item);
        }
        let footer = div()
            .flex()
            .items_center()
            .flex_none()
            .gap_2()
            .h(px(48.))
            .border_t_1()
            .border_color(t.border)
            .when(rail, |d| d.justify_center())
            .when(!rail, |d| d.px_5())
            .child(div().size(px(7.)).bg(t.success).rounded_full())
            .when(!rail, |d| {
                d.child(caption(t).child("Tryb lokalny"))
                    .child(div().flex_1())
                    .child(caption(t).child(concat!("v", env!("CARGO_PKG_VERSION"))))
            });
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(if rail { 66. } else { 226. }))
            .bg(t.sidebar)
            .border_r_1()
            .border_color(t.border)
            .child(nav)
            .child(footer)
    }
    pub(super) fn topbar(&self, narrow: bool, spacing: &Spacing, cx: &Context<Self>) -> Div {
        let page = self.form.page;
        let t = Theme::global(cx);
        let title = match page {
            Page::Invoice if self.editor.as_ref().is_some_and(|e| e.id.is_some()) => {
                "Edycja szkicu"
            }
            p if p.settings() => "Ustawienia",
            Page::CustomerEditor => "Dane kontrahenta",
            Page::ItemEditor => "Pozycja katalogowa",
            _ => MENU
                .iter()
                .find(|(p, _)| *p == page)
                .map(|(_, label)| *label)
                .unwrap_or_default(),
        };
        let view = cx.weak_entity();
        let quick = tool("shortcuts", Glyph::Ellipsis, "Skróty do ustawień")
            .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                for (dest, label) in crate::form::SETTINGS
                    .into_iter()
                    .chain([(Page::Backup, "Kopie zapasowe")])
                    .filter(|(p, _)| matches!(p, Page::Company | Page::Preferences | Page::Backup))
                {
                    let view = view.clone();
                    menu = menu.item(PopupMenuItem::new(label).icon(glyph(dest)).on_click(
                        move |_, w, cx| {
                            let _ = view.update(cx, |v, cx| v.jump(dest, w, cx));
                        },
                    ));
                }
                menu
            });
        let mut bar = div()
            .flex()
            .items_center()
            .flex_none()
            .gap_3()
            .px(spacing.inset)
            .py_3()
            .border_b_1()
            .border_color(t.border);
        if !narrow {
            bar = bar.child(
                tool(
                    "collapse",
                    Glyph::PanelLeft,
                    if self.collapsed {
                        "Rozwiń menu"
                    } else {
                        "Zwiń menu"
                    },
                )
                .on_click(cx.listener(|v, _, _, cx| {
                    v.collapsed = !v.collapsed;
                    cx.notify()
                })),
            );
        }
        bar = bar
            .child(
                div()
                    .text_size(px(TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(div().flex_1());
        if matches!(page, Page::Home | Page::History | Page::Drafts) {
            bar = bar.child(
                button("create-invoice", "Nowa faktura", true)
                    .icon(Glyph::Plus)
                    .on_click(cx.listener(|v, _, w, cx| v.jump(Page::Invoice, w, cx))),
            );
        }
        bar.child(
            tool("commands", Glyph::Search, "Szukaj funkcji (Ctrl + K)")
                .on_click(cx.listener(|v, _, w, cx| v.commands(w, cx))),
        )
        .child(quick)
    }
    pub(super) fn toast(&self, cx: &Context<Self>) -> impl IntoElement {
        let t = Theme::global(cx);
        let (glyph, color) = if self.error {
            (Glyph::CircleAlert, t.danger_foreground)
        } else {
            (Glyph::CircleCheck, t.success_foreground)
        };
        div()
            .flex()
            .items_center()
            .flex_none()
            .px_4()
            .py_2()
            .gap_3()
            .bg(t.table)
            .border_t_1()
            .border_color(t.border)
            .child(icon(glyph, 18., color))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_color(color)
                    .child(self.notice.clone()),
            )
            .child(
                tool("close-toast", Glyph::X, "Zamknij komunikat")
                    .small()
                    .on_click(cx.listener(|v, _, _, cx| v.changed(cx))),
            )
            .with_animation(
                "notice-in",
                Animation::new(Duration::from_millis(130)),
                |d, delta| d.opacity(0.5 + delta * 0.5),
            )
    }
}

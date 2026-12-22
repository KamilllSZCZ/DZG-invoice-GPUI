use super::*;
impl Workspace {
    pub(super) fn dashboard(&self, panel: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let t = Theme::global(cx);
        let company = self
            .saved
            .company
            .name
            .as_deref()
            .filter(|n| !n.trim().is_empty());
        let mut cards = div().flex().flex_none().gap_4();
        for (dest, glyph, caption_text, value, hint, color) in [
            (
                Page::Company,
                Glyph::Building2,
                "Sprzedawca",
                company.unwrap_or("Uzupełnij dane firmy"),
                "Otwórz dane firmy",
                t.link,
            ),
            (
                Page::Series,
                Glyph::Hash,
                "Następny numer faktury",
                self.preview.as_str(),
                "Otwórz ustawienia numeracji",
                t.ring,
            ),
        ] {
            let hover = t.muted;
            let focus = t.ring;
            cards = cards.child(
                card(t)
                    .flex_1()
                    .id(("dashboard", dest as usize))
                    .p_5()
                    .gap_3()
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .focusable()
                    .tab_stop(true)
                    .focus_visible(move |d| d.border_color(focus))
                    .tooltip(move |w, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(hint).build(w, cx)
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex()
                                    .size(px(32.))
                                    .rounded(px(9.))
                                    .bg(color.opacity(0.11))
                                    .items_center()
                                    .justify_center()
                                    .child(icon(glyph, 17., color)),
                            )
                            .child(caption(t).child(caption_text))
                            .child(div().flex_1())
                            .child(icon(Glyph::ArrowUpRight, 15., t.muted_foreground)),
                    )
                    .child(heading().truncate().child(value.to_owned()))
                    .on_click(cx.listener(move |v, _, w, cx| v.jump(dest, w, cx)))
                    .on_key_down(cx.listener(move |v, e: &KeyDownEvent, w, cx| {
                        if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                            v.jump(dest, w, cx)
                        }
                    })),
            );
        }
        panel.child(cards).child(
            div()
                .mt_2()
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .child(heading().child("Ostatnie dokumenty"))
                .child(
                    button("history-link", "Historia i szkice", false)
                        .ghost()
                        .icon(Glyph::FileClock)
                        .on_click(cx.listener(|v, _, w, cx| v.jump(Page::History, w, cx))),
                ),
        )
    }
}

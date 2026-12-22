use super::*;
use dualzone_garage_lib::{
    models::invoice::Summary,
    services::{
        directories::display_price,
        register::{self, Period},
    },
};
use gpui_kit::component::Sizable;

impl Workspace {
    pub(super) fn load_dashboard(&mut self, cx: &mut Context<Self>) {
        let period = self.period;
        self.query(
            cx,
            move |db| register::overview(db, period, jiff::Zoned::now().date()),
            |v, data| v.overview = data,
        );
    }
    fn shortcut(
        &self,
        page: Page,
        label: &'static str,
        glyph: Glyph,
        cx: &Context<Self>,
    ) -> Button {
        button(("jump", page as usize), label, false)
            .icon(glyph)
            .on_click(cx.listener(move |v, _, w, cx| v.jump(page, w, cx)))
    }
    fn recents(&self, items: &[Summary], issued: bool, cx: &Context<Self>) -> Div {
        let t = Theme::global(cx);
        let (title, dest, none) = if issued {
            (
                "Ostatnio wystawione",
                Page::History,
                "Nie wystawiono jeszcze faktury.",
            )
        } else {
            (
                "Ostatnio edytowane szkice",
                Page::Drafts,
                "Nie masz zapisanych szkiców.",
            )
        };
        let mut list = card(t).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px_4()
                .py_2()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(
                    button(("all", dest as usize), "Pokaż wszystkie", false)
                        .ghost()
                        .small()
                        .on_click(cx.listener(move |v, _, w, cx| v.jump(dest, w, cx))),
                ),
        );
        if items.is_empty() {
            list = list.child(caption(t).px_4().pb_4().child(none));
        }
        for item in items {
            let id = item.id;
            let number = item
                .number
                .clone()
                .unwrap_or_else(|| format!("Szkic #{id}"));
            let customer = if item.customer.is_empty() {
                "Bez nabywcy".into()
            } else {
                item.customer.clone()
            };
            let mut row = table_row(t).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(customer),
                    )
                    .child(
                        caption(t)
                            .truncate()
                            .child(format!("{number}    {}", item.date)),
                    ),
            );
            if let Some(gross) = item.gross {
                row = row.child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                    "{} {}",
                    display_price(gross),
                    item.currency
                )));
            }
            list = list.child(
                row.child(badge(t, issued)).child(
                    button(
                        ("recent", id as usize),
                        if issued { "Podgląd" } else { "Edytuj" },
                        false,
                    )
                    .on_click(cx.listener(move |v, _, w, cx| v.open_document(id, issued, w, cx))),
                ),
            );
        }
        list
    }
    pub(super) fn dashboard(&self, mut panel: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let t = Theme::global(cx);
        let company = &self.saved.company;
        let ready = [&company.name, &company.address]
            .iter()
            .all(|v| v.as_deref().is_some_and(|s| !s.trim().is_empty()));
        let mut periods = tabs(t);
        for (label, period) in [
            ("Ten miesiąc", Period::Month),
            ("Ten rok", Period::Year),
            ("Cały okres", Period::All),
        ] {
            periods = periods.child(tab(label, label, self.period == period, t).on_click(
                cx.listener(move |v, _, _, cx| {
                    v.period = period;
                    v.load_dashboard(cx);
                    cx.notify();
                }),
            ));
        }
        let title = company
            .name
            .as_deref()
            .filter(|v| !v.is_empty())
            .unwrap_or("Dual Zone Garage");
        panel = panel.child(
            div()
                .flex()
                .flex_none()
                .flex_wrap()
                .gap_3()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .min_w_0()
                        .child(caption(t).child(format!(
                            "Dzień dobry  ·  {}",
                            jiff::Zoned::now().strftime("%d.%m.%Y")
                        )))
                        .child(heading().child(title.to_owned())),
                )
                .child(periods),
        );
        if !ready {
            panel =
                panel.child(
                    card(t)
                        .p_4()
                        .gap_2()
                        .child(heading().child("Zacznij od danych sprzedawcy"))
                        .child(caption(t).child(
                            "Uzupełnij nazwę i adres firmy. Szkic możesz zapisać już teraz.",
                        ))
                        .child(div().flex().child(self.shortcut(
                            Page::Company,
                            "Uzupełnij dane firmy",
                            Glyph::Building2,
                            cx,
                        ))),
                );
        }
        if self.loading {
            return panel.child(loading(t, "Wczytywanie podsumowania…"));
        }
        if self.error && self.overview.totals.is_empty() {
            return panel;
        }
        let data = &self.overview;
        let stat = |glyph, color, label: &'static str, value: String| {
            card(t)
                .flex_1()
                .gap_2()
                .p_4()
                .child(
                    caption(t)
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon(glyph, 16., color))
                        .child(label),
                )
                .child(heading().truncate().child(value))
        };
        panel = panel.child(
            div()
                .flex()
                .flex_none()
                .gap_3()
                .child(stat(
                    Glyph::ReceiptText,
                    t.ring,
                    "Faktury w okresie",
                    data.issued.to_string(),
                ))
                .child(stat(
                    Glyph::FilePenLine,
                    t.link,
                    "Wszystkie szkice",
                    data.drafts.to_string(),
                ))
                .child(stat(
                    Glyph::Hash,
                    t.muted_foreground,
                    "Kolejny numer",
                    self.preview.clone(),
                )),
        );
        let mut totals = card(t).child(
            table_header(t)
                .child(div().w(px(76.)).child("Waluta"))
                .children(["Netto", "VAT", "Brutto"].map(|s| div().flex_1().text_right().child(s))),
        );
        if data.totals.is_empty() {
            totals = totals.child(
                caption(t)
                    .border_t_1()
                    .border_color(t.border)
                    .p_4()
                    .child("W tym okresie nie wystawiono faktur."),
            );
        }
        for (currency, sum) in &data.totals {
            totals = totals.child(
                table_row(t)
                    .child(div().w(px(76.)).child(currency.clone()))
                    .children([sum.net, sum.vat, sum.gross].into_iter().enumerate().map(
                        |(i, amount)| {
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_right()
                                .when(i == 2, |d| {
                                    d.font_weight(FontWeight::BOLD)
                                        .text_color(t.success_foreground)
                                })
                                .child(display_price(amount))
                        },
                    )),
            );
        }
        panel
            .child(totals)
            .child(
                div()
                    .flex()
                    .flex_none()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .child(self.shortcut(
                        Page::CustomerEditor,
                        "Dodaj kontrahenta",
                        Glyph::Users,
                        cx,
                    ))
                    .child(self.shortcut(Page::Catalog, "Katalog", Glyph::Package, cx))
                    .child(self.shortcut(Page::Backup, "Kopie zapasowe", Glyph::DatabaseBackup, cx))
                    .child(caption(t).child(format!(
                        "Ostatni eksport  ·  {}",
                        data.backup.as_deref().unwrap_or("brak informacji")
                    ))),
            )
            .child(self.recents(&data.recent, true, cx))
            .child(self.recents(&data.working, false, cx))
    }
}

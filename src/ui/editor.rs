use super::*;
use dualzone_garage_lib::{
    models::invoice::Draft,
    services::{
        calculation::{Line, calculate, totals},
        directories::{self, Directory, Entry, display_price},
    },
};
use gpui_kit::component::input::InputState;

type Field = Entity<InputState>;
fn input(value: String, w: &mut Window, cx: &mut Context<Workspace>) -> Field {
    let field = cx.new(|cx| InputState::new(w, cx).default_value(value));
    cx.subscribe(&field, |v, _, ev, cx| {
        if matches!(ev, gpui_kit::component::input::InputEvent::Change) {
            v.changed(cx)
        }
    })
    .detach();
    field
}
fn value(f: &Field, cx: &App) -> String {
    f.read(cx).value().to_string()
}
fn field(label: &'static str, f: &Field, kind: Option<Numeric>, cx: &App) -> Div {
    labelled(label, cx).child(text_input(f, label, kind, cx))
}
fn labelled(label: &'static str, cx: &App) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_1()
        .min_w_0()
        .gap_1()
        .child(caption(Theme::global(cx)).child(label))
}
fn row() -> Div {
    div().flex().flex_none().gap_3().items_center()
}
struct Position {
    fields: [Field; 5],
}
impl Position {
    fn new(l: Line, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        Self {
            fields: [l.name, l.unit, l.quantity, l.net_price, l.tax].map(|s| input(s, w, cx)),
        }
    }
    fn data(&self, cx: &App) -> Line {
        let [name, unit, quantity, net_price, tax] = self.fields.each_ref().map(|f| value(f, cx));
        Line {
            name,
            unit,
            quantity,
            net_price,
            tax,
        }
    }
}
pub(super) struct Editor {
    pub id: Option<i64>,
    original: Draft,
    customer: Option<i64>,
    fields: [Field; 13],
    lines: Vec<Position>,
    scroll: ScrollHandle,
}
impl Editor {
    pub fn new(id: Option<i64>, d: Draft, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let original = d.clone();
        let fields = [
            d.buyer.name,
            d.buyer.address,
            d.buyer.tax_id,
            d.buyer.email,
            d.buyer.phone,
            d.issued,
            d.sold,
            d.due,
            d.method,
            d.currency,
            d.place,
            d.vat_status,
            d.notes,
        ]
        .map(|s| input(s, w, cx));
        Self {
            id,
            original,
            fields,
            customer: d.customer_id,
            lines: d
                .lines
                .into_iter()
                .map(|l| Position::new(l, w, cx))
                .collect(),
            scroll: ScrollHandle::new(),
        }
    }
    pub fn data(&self, cx: &App) -> Draft {
        let [
            name,
            address,
            tax_id,
            email,
            phone,
            issued,
            sold,
            due,
            method,
            currency,
            place,
            vat_status,
            notes,
        ] = self.fields.each_ref().map(|f| value(f, cx));
        Draft {
            buyer: directories::Customer {
                name,
                address,
                tax_id,
                email,
                phone,
            },
            customer_id: self.customer,
            issued,
            sold,
            due,
            method,
            currency,
            place,
            vat_status,
            notes,
            lines: self.lines.iter().map(|l| l.data(cx)).collect(),
        }
    }
    pub fn dirty(&self, cx: &App) -> bool {
        self.data(cx) != self.original
    }
    fn add_line(&mut self, line: Line, w: &mut Window, cx: &mut Context<Workspace>) {
        self.lines.push(Position::new(line, w, cx));
        self.scroll.scroll_to_bottom();
    }
    fn remove_line(&mut self, index: usize, id: EntityId) -> bool {
        if self
            .lines
            .get(index)
            .is_some_and(|line| line.fields[0].entity_id() == id)
        {
            self.lines.remove(index);
            return true;
        }
        false
    }

    pub fn summary(&self, cx: &App) -> Div {
        let lines = self
            .lines
            .iter()
            .map(|line| line.data(cx))
            .collect::<Vec<_>>();
        let total = match totals(&lines) {
            Ok(total) => total,
            Err(error) => return div().text_sm().child(error.message),
        };
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_3()
            .child(format!("Netto {}", display_price(total.net)))
            .child(format!("VAT {}", display_price(total.vat)))
            .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                "Brutto {} {}",
                display_price(total.gross),
                value(&self.fields[9], cx)
            )))
    }
    pub fn saved(&mut self, id: i64, data: Draft) {
        self.id = Some(id);
        self.original = data;
    }
}
impl Workspace {
    fn pick(&self, dir: Directory, label: &'static str, cx: &Context<Self>) -> Button {
        button(label, label, false).on_click(cx.listener(move |v, _, w, cx| {
            if v.editor.is_none() || w.has_active_dialog(cx) {
                return;
            }
            v.operation(
                w,
                cx,
                move |db| directories::list(db, dir, ""),
                move |v, rows, w, cx| v.open_picker(dir, rows, w, cx),
            );
        }))
    }
    fn open_picker(
        &self,
        dir: Directory,
        rows: Vec<(i64, Entry)>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = &self.editor else { return };
        let editor_id = editor.fields[5].entity_id();
        let title = match dir {
            Directory::Customers => "Wybierz kontrahenta",
            Directory::Catalog => "Wybierz usługę lub produkt",
        };
        let view = cx.weak_entity();
        let items = std::rc::Rc::new(rows);
        w.open_dialog(cx, move |dialog, w, cx| {
            let t = Theme::global(cx);
            let mut list = div()
                .id("picker-list")
                .overflow_y_scroll()
                .max_h(w.viewport_size().height * 0.52)
                .flex()
                .flex_col()
                .text_size(px(BODY));
            if items.is_empty() {
                list = list.child(empty(
                    t,
                    Glyph::BookUser,
                    "Kartoteka jest pusta",
                    "Możesz wpisać dane ręcznie.",
                ));
            }
            for (i, (_, item)) in items.iter().enumerate() {
                let detail = match item {
                    Entry::Customer(c) => format!("{}   {}", c.tax_id, c.address),
                    Entry::Item(a) => format!(
                        "{} / {}   •   {}",
                        display_price(a.price_grosz),
                        a.unit,
                        a.tax_label
                    ),
                };
                let view = view.clone();
                let items = items.clone();
                list = list.child(
                    table_row(t)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(item.name().to_owned()),
                                )
                                .child(caption(t).child(detail)),
                        )
                        .child(
                            button(("pick", i), "Wybierz", false).on_click(move |_, w, cx| {
                                if !w.has_active_dialog(cx) {
                                    return;
                                }
                                w.close_dialog(cx);
                                let _ = view.update(cx, |v, cx| {
                                    let Some(ed) = v
                                        .editor
                                        .as_mut()
                                        .filter(|ed| ed.fields[5].entity_id() == editor_id)
                                    else {
                                        return;
                                    };
                                    let Some((id, item)) = items.get(i).cloned() else {
                                        return;
                                    };
                                    match item {
                                        Entry::Customer(c) => {
                                            ed.customer = Some(id);
                                            for (index, s) in
                                                [c.name, c.address, c.tax_id, c.email, c.phone]
                                                    .into_iter()
                                                    .enumerate()
                                            {
                                                ed.fields[index] = input(s, w, cx)
                                            }
                                        }
                                        Entry::Item(a) => ed.add_line(
                                            Line {
                                                name: a.name,
                                                unit: a.unit,
                                                quantity: "1".into(),
                                                net_price: display_price(a.price_grosz),
                                                tax: a.tax_label,
                                            },
                                            w,
                                            cx,
                                        ),
                                    }

                                    v.changed(cx);
                                });
                            }),
                        ),
                );
            }
            dialog
                .title(heading().child(title))
                .w(px(560.))
                .child(list)
                .footer(
                    button("close-picker", "Wróć do formularza", false)
                        .on_click(|_, w, cx| w.close_dialog(cx)),
                )
        });
    }
    pub(super) fn invoice_panel(&self, mut p: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let Some(ed) = &self.editor else { return p };
        let f = &ed.fields;
        let t = Theme::global(cx);
        let date = |label, f| labelled(label, cx).child(date_picker(f, label, cx));
        p = p
            .track_scroll(&ed.scroll)
            .child(row().child(heading().child("Nabywca")).child(self.pick(
                Directory::Customers,
                "Z kartoteki",
                cx,
            )))
            .child(
                row()
                    .child(field("Nazwa", &f[0], None, cx))
                    .child(field("Adres", &f[1], None, cx)),
            )
            .child(
                row()
                    .child(field("NIP", &f[2], None, cx))
                    .child(field("E-mail", &f[3], None, cx))
                    .child(field("Telefon", &f[4], None, cx)),
            )
            .child(heading().child("Dokument"))
            .child(
                row()
                    .child(date("Data wystawienia", &f[5]))
                    .child(date("Data sprzedaży", &f[6]))
                    .child(date("Termin płatności", &f[7])),
            )
            .child(
                row()
                    .child(field("Metoda płatności", &f[8], None, cx))
                    .child(field("Waluta", &f[9], None, cx))
                    .child(field("Miejsce wystawienia", &f[10], None, cx)),
            )
            .child(
                row()
                    .child(field("Status VAT sprzedawcy", &f[11], None, cx))
                    .child(field("Uwagi", &f[12], None, cx)),
            )
            .child(
                row()
                    .child(heading().child("Pozycje"))
                    .child(self.pick(Directory::Catalog, "Z katalogu", cx))
                    .child(
                        button("add-line", "Dodaj pozycję", false).on_click(cx.listener(
                            |v, _, w, cx| {
                                let Some(ed) = v.editor.as_mut() else { return };
                                ed.add_line(
                                    Line {
                                        quantity: "1".into(),
                                        ..Default::default()
                                    },
                                    w,
                                    cx,
                                );
                                v.changed(cx);
                            },
                        )),
                    ),
            );
        for (i, l) in ed.lines.iter().enumerate() {
            let [name, unit, qty, price, tax] = &l.fields;
            let line_id = name.entity_id();
            let gross = calculate(&l.data(cx))
                .map(|r| format!("Brutto   {}", display_price(r.amounts.gross)))
                .unwrap_or_default();
            p =
                p.child(
                    div()
                        .flex_none()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .border_t_1()
                        .border_color(t.border)
                        .pt_3()
                        .child(
                            row()
                                .child(field("Nazwa pozycji", name, None, cx))
                                .child(gross)
                                .child(destructive(("remove-line", i), "Usuń").on_click(
                                    cx.listener(move |v, _, _, cx| {
                                        if let Some(ed) = &mut v.editor
                                            && ed.remove_line(i, line_id)
                                        {
                                            v.changed(cx)
                                        }
                                    }),
                                )),
                        )
                        .child(
                            row()
                                .child(field("Jednostka", unit, None, cx))
                                .child(field("Ilość", qty, Some(Numeric::Quantity), cx))
                                .child(field("Cena netto", price, Some(Numeric::Price), cx))
                                .child(field("VAT % / zw / np", tax, None, cx)),
                        ),
                );
        }
        p
    }
}

#[cfg(test)]
pub(super) fn exercise_focused_dialog(view: &Entity<Workspace>, w: &mut Window, cx: &mut App) {
    view.update(cx, |v, cx| {
        v.navigate(Page::Invoice, w, cx);
        let ed = v.editor.as_mut().unwrap();
        for _ in 0..7 {
            ed.add_line(Line::default(), w, cx);
        }
        let first = ed.lines[0].fields[0].entity_id();
        assert!(ed.remove_line(0, first));
        assert!(!ed.remove_line(0, first));
        assert_eq!(ed.lines.len(), 6);
        for f in ed.fields.iter().chain(ed.lines[0].fields.iter()) {
            exercise_input!(f, w, cx);
        }
    });
    w.refresh();
    w.draw(cx).clear(cx);
    view.update(cx, |v, cx| {
        let ed = v.editor.as_ref().unwrap();
        let offset = ed.scroll.offset();
        assert!(offset.y < px(0.));
        let field = ed.lines.last().unwrap().fields[0].clone();
        field.update(cx, |state, cx| {
            state.focus(w, cx);
            state.set_value("Niezapisany tekst", w, cx);
        });
        assert!(!v.can_leave(cx));
        assert!(gpui_kit::base::Theme::global(cx).cursor_blink.is_steady());
        let main_thread = std::thread::current().id();
        v.dialog(
            w,
            cx,
            move || {
                assert_ne!(std::thread::current().id(), main_thread);
                if std::env::var_os("DZ_TEST_NATIVE_DIALOG").is_some() {
                    return files::confirm("Test GPUI • wybierz Nie, aby zachować tekst.");
                }
                // Cross the old 500 ms cursor timer boundary before cancelling.
                std::thread::sleep(std::time::Duration::from_millis(650));
                false
            },
            move |v, accepted, w, cx| {
                assert_eq!(std::thread::current().id(), main_thread);
                assert!(!accepted && !v.dialog_open);
                assert_eq!(
                    v.editor
                        .as_ref()
                        .unwrap()
                        .data(cx)
                        .lines
                        .last()
                        .unwrap()
                        .name,
                    "Niezapisany tekst"
                );
                assert_eq!(v.editor.as_ref().unwrap().scroll.offset(), offset);
                assert!(field.read(cx).focus_handle(cx).is_focused(w));
                RENDERED.store(true, std::sync::atomic::Ordering::SeqCst);
                // Let Windows release the accessibility tree before the test thread exits.
                // The normal on_window_closed handler quits after the last window closes.
                w.blur(cx);
                w.remove_window();
            },
        );
        assert!(v.dialog_open);
        assert!(!v.request_close(w, cx));
        v.navigate(Page::Home, w, cx);
        assert!(v.form.page == Page::Invoice);
        v.dialog(
            w,
            cx,
            || panic!("duplicate dialog"),
            |_, _: (), _, _| unreachable!(),
        );
    });
}

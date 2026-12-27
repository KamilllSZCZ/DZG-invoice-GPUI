use super::*;
use dualzone_garage_lib::services::invoices;
use dualzone_garage_lib::{
    models::invoice::Draft,
    services::{
        calculation::{self, Line, calculate, quantity, tax_rate, totals},
        directories::{self, Directory, Entry, display_price},
    },
};
use gpui_kit::component::{
    Disableable, Sizable,
    input::{InputState, TextareaState},
};
#[derive(Clone, Copy)]
enum LineAction {
    Up,
    Down,
    Duplicate,
    Remove,
}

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
fn multiline(value: String, w: &mut Window, cx: &mut Context<Workspace>) -> Entity<TextareaState> {
    let field = cx.new(|cx| TextareaState::new(w, cx).rows(2).default_value(value));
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
    fields: [Field; 6],
    description: Entity<TextareaState>,
}
impl Position {
    fn new(l: Line, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        Self {
            description: multiline(l.description, w, cx),
            fields: [l.name, l.unit, l.quantity, l.net_price, l.tax, l.discount]
                .map(|s| input(s, w, cx)),
        }
    }
    fn data(&self, cx: &App) -> Line {
        let [name, unit, quantity, net_price, tax, discount] =
            self.fields.each_ref().map(|f| value(f, cx));
        Line {
            name,
            unit,
            quantity,
            net_price,
            tax,
            discount,
            description: self.description.read(cx).value().to_string(),
        }
    }
}
pub(super) struct Editor {
    pub id: Option<i64>,
    pub(super) autosave: autosave::Autosave,
    original: Draft,
    customer: Option<i64>,
    fields: [Field; 13],
    extra_notes: Entity<TextareaState>,
    lines: Vec<Position>,
    scroll: ScrollHandle,
    pub(super) validate: bool,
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
            autosave: Default::default(),
            fields,
            extra_notes: multiline(d.extra_notes, w, cx),
            customer: d.customer_id,
            lines: d
                .lines
                .into_iter()
                .map(|l| Position::new(l, w, cx))
                .collect(),
            scroll: ScrollHandle::new(),
            validate: false,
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
            extra_notes: self.extra_notes.read(cx).value().to_string(),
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
    fn set_buyer(
        &mut self,
        id: i64,
        c: directories::Customer,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        self.customer = Some(id);
        for (i, s) in [c.name, c.address, c.tax_id, c.email, c.phone]
            .into_iter()
            .enumerate()
        {
            self.fields[i] = input(s, w, cx);
        }
    }
    fn edit_line(
        &mut self,
        i: usize,
        id: EntityId,
        action: LineAction,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        if self
            .lines
            .get(i)
            .is_none_or(|l| l.fields[0].entity_id() != id)
        {
            return;
        }
        match action {
            LineAction::Up if i > 0 => self.lines.swap(i - 1, i),
            LineAction::Down if i + 1 < self.lines.len() => self.lines.swap(i, i + 1),
            LineAction::Duplicate => {
                let line = self.lines[i].data(cx);
                self.lines.insert(i + 1, Position::new(line, w, cx));
            }
            LineAction::Remove => {
                self.remove_line(i, id);
            }
            _ => (),
        }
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
        self.autosave = Default::default();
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
        let search = cx.new(|cx| InputState::new(w, cx).placeholder("Szukaj w kartotece…"));
        let choices = items.clone();
        let focus = search.clone();
        cx.subscribe_in(&search, w, move |v, field, ev, w, cx| {
            use gpui_kit::component::input::InputEvent;
            if !w.has_active_dialog(cx) {
                return;
            }
            match ev {
                InputEvent::Change => w.refresh(),
                InputEvent::PressEnter { .. } => {
                    let query = field.read(cx).value();
                    if let Some((id, entry)) = choices.iter().find(|(_, item)| item.matches(&query))
                    {
                        w.close_dialog(cx);
                        v.choose_entry(editor_id, *id, entry.clone(), w, cx);
                    }
                }
                _ => (),
            }
        })
        .detach();
        w.open_dialog(cx, move |dialog, w, cx| {
            let t = Theme::global(cx);
            let mut list = div()
                .id("picker-list")
                .overflow_y_scroll()
                .max_h(w.viewport_size().height * 0.44)
                .flex()
                .flex_col()
                .text_size(px(BODY));
            let query = search.read(cx).value();
            let matches = items
                .iter()
                .enumerate()
                .filter(|(_, (_, item))| item.matches(&query))
                .collect::<Vec<_>>();
            if matches.is_empty() {
                list = list.child(empty(
                    t,
                    Glyph::BookUser,
                    "Brak pasujących wpisów",
                    "Możesz wpisać dane ręcznie.",
                ));
            }
            for (i, (_, item)) in matches {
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
                            button(("pick", i), "Wybierz", false)
                                .accessibility_label(format!("Wybierz {}", item.name()))
                                .on_click(move |_, w, cx| {
                                    if !w.has_active_dialog(cx) {
                                        return;
                                    }
                                    w.close_dialog(cx);
                                    let _ = view.update(cx, |v, cx| {
                                        if let Some((id, entry)) = items.get(i) {
                                            v.choose_entry(editor_id, *id, entry.clone(), w, cx);
                                        }
                                    });
                                }),
                        ),
                );
            }
            dialog
                .on_ok(|_, _, _| false)
                .title(heading().child(title))
                .w(px(560.))
                .child(search_input(&search, "Szukaj w kartotece", t))
                .child(list)
                .footer(
                    button("close-picker", "Wróć do formularza", false)
                        .on_click(|_, w, cx| w.close_dialog(cx)),
                )
        });
        w.on_next_frame(move |w, cx| {
            if w.has_active_dialog(cx) {
                focus.update(cx, |field, cx| field.focus(w, cx));
            }
        });
    }
    fn choose_entry(
        &mut self,
        editor_id: EntityId,
        id: i64,
        item: Entry,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(ed) = self
            .editor
            .as_mut()
            .filter(|ed| ed.fields[5].entity_id() == editor_id)
        else {
            return;
        };

        match item {
            Entry::Customer(c) => ed.set_buyer(id, c, w, cx),
            Entry::Item(a) => ed.add_line(
                Line {
                    name: a.name,
                    unit: a.unit,
                    quantity: "1".into(),
                    net_price: display_price(a.price_grosz),
                    tax: a.tax_label,
                    ..Default::default()
                },
                w,
                cx,
            ),
        }

        self.changed(cx);
    }
    fn store_buyer(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(ed) = &self.editor else { return };
        let buyer = ed.data(cx).buyer;
        let entry = Entry::Customer(buyer.clone());
        if let Err(e) = entry.validate() {
            return self.fail(e, cx);
        }
        if self
            .buyers
            .iter()
            .any(|(_, v)| matches!(v,Entry::Customer(c) if directories::similar(&buyer,c)))
        {
            return self.fail(AppError::new("directory_error","Podobny kontrahent już istnieje. Sprawdź propozycje lub wybierz go z kartoteki."),cx);
        }
        self.operation(
            w,
            cx,
            move |db| {
                let id = directories::save_entry(db, None, entry.clone())?;
                Ok((id, entry))
            },
            |v, (id, entry), _, cx| {
                if let Some(ed) = &mut v.editor {
                    ed.customer = Some(id);
                }
                v.buyers.push((id, entry));
                v.schedule_autosave(cx);
                v.error = false;
                v.notice = "Zapisano kontrahenta w kartotece.".into();
            },
        );
    }
    pub(super) fn invoice_panel(
        &self,
        mut p: Stateful<Div>,
        narrow: bool,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let Some(ed) = &self.editor else { return p };
        let f = &ed.fields;
        let t = Theme::global(cx);
        let data = ed.data(cx);
        let errors = invoices::field_errors(&data);
        let error = |msg: &'static str| caption(t).text_color(t.danger_foreground).child(msg);
        let control = |i: usize, label: &'static str| {
            let mut field = labelled(label, cx);
            if (5..=7).contains(&i) {
                field = field.child(date_picker(&f[i], label, cx));
            } else {
                field = field.child(text_input(&f[i], label, None, cx));
            }
            if let Some(message) = errors[i]
                && ed.validate
            {
                field = field.child(error(message));
            }
            field
        };
        let company = &self.saved.company;
        let mut seller = card(t)
            .p_4()
            .gap_2()
            .child(
                row()
                    .child(icon(Glyph::Building2, 18., t.link))
                    .child(heading().child("Sprzedawca")),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(company.name.clone().unwrap_or_default()),
            )
            .child(caption(t).child(company.address.clone().unwrap_or_default()));
        if let Some(nip) = &company.tax_id {
            seller = seller.child(caption(t).child(format!("NIP  {nip}")));
        }
        if [&company.name, &company.address]
            .iter()
            .any(|v| v.as_deref().is_none_or(|s| s.trim().is_empty()))
        {
            seller = seller
                .child(error("Uzupełnij dane firmy przed wystawieniem."))
                .child(
                    button("seller", "Dane firmy", false)
                        .on_click(cx.listener(|v, _, w, cx| v.jump(Page::Company, w, cx))),
                );
        }
        let mut buyer = card(t)
            .p_4()
            .gap_3()
            .child(
                row()
                    .flex_wrap()
                    .child(heading().child("Nabywca"))
                    .child(div().flex_1())
                    .child(self.pick(Directory::Customers, "Z kartoteki", cx).small())
                    .child(
                        button("store-buyer", "Dodaj do kartoteki", false)
                            .small()
                            .disabled(
                                self.loading
                                    || data.buyer.name.trim().is_empty()
                                    || ed.customer.is_some(),
                            )
                            .on_click(cx.listener(|v, _, w, cx| v.store_buyer(w, cx))),
                    ),
            )
            .child(row().child(control(0, "Nazwa")).child(control(2, "NIP")));
        if ed.customer.is_none() {
            let q = if data.buyer.name.trim().is_empty() {
                data.buyer.tax_id.trim()
            } else {
                data.buyer.name.trim()
            };
            if !q.is_empty() {
                for (id, entry) in self
                    .buyers
                    .iter()
                    .filter(|(_, e)| {
                        e.matches(q)
                            || matches!(e,Entry::Customer(c) if directories::similar(c,&data.buyer))
                    })
                    .take(4)
                {
                    let Entry::Customer(c) = entry else { continue };
                    let id = *id;
                    let c = c.clone();
                    buyer = buyer.child(
                        row()
                            .child(
                                caption(t)
                                    .flex_1()
                                    .truncate()
                                    .child(format!("{}   {}   {}", c.name, c.tax_id, c.address)),
                            )
                            .child(
                                button(("suggestion", id as usize), "Wybierz", false)
                                    .small()
                                    .on_click(cx.listener(move |v, _, w, cx| {
                                        if let Some(ed) = &mut v.editor {
                                            ed.set_buyer(id, c.clone(), w, cx);
                                            v.changed(cx);
                                        }
                                    })),
                            ),
                    );
                }
            }
        } else {
            buyer = buyer.child(
                row()
                    .child(
                        caption(t)
                            .text_color(t.success_foreground)
                            .child("Powiązano z kartoteką"),
                    )
                    .child(button("unlink", "Odłącz", false).small().ghost().on_click(
                        cx.listener(|v, _, _, cx| {
                            if let Some(ed) = &mut v.editor {
                                ed.customer = None;
                                v.changed(cx)
                            }
                        }),
                    )),
            );
        }
        buyer = buyer.child(row().child(control(1, "Adres"))).child(
            row()
                .child(control(3, "E-mail"))
                .child(control(4, "Telefon")),
        );
        let parties = if narrow {
            div()
                .flex()
                .flex_none()
                .flex_col()
                .gap_3()
                .child(seller)
                .child(buyer)
        } else {
            div()
                .flex()
                .flex_none()
                .gap_3()
                .child(seller.w(px(238.)))
                .child(buyer.flex_1())
        };
        p = p.track_scroll(&ed.scroll).child(parties).child(
            card(t)
                .p_4()
                .gap_3()
                .child(
                    row()
                        .flex_wrap()
                        .child(heading().child("Dokument i płatność"))
                        .child(div().flex_1())
                        .child(payment_menu(&f[8], false, None, cx))
                        .child(payment_menu(&f[7], true, Some(&f[5]), cx)),
                )
                .child(
                    row()
                        .child(control(5, "Data wystawienia"))
                        .child(control(6, "Data sprzedaży"))
                        .child(control(7, "Termin płatności")),
                )
                .child(
                    row()
                        .child(control(8, "Metoda płatności"))
                        .child(control(9, "Waluta"))
                        .child(control(10, "Miejsce wystawienia")),
                )
                .child(
                    row()
                        .child(control(11, "Status VAT sprzedawcy"))
                        .child(control(12, "Uwagi")),
                ),
        );
        let mut table = card(t).child(
            row()
                .p_3()
                .child(heading().child("Pozycje"))
                .child(div().flex_1())
                .child(self.pick(Directory::Catalog, "Z katalogu", cx))
                .child(
                    button("add-line", "Dodaj pozycję", false)
                        .icon(Glyph::Plus)
                        .on_click(cx.listener(|v, _, w, cx| {
                            if let Some(ed) = &mut v.editor {
                                ed.add_line(
                                    Line {
                                        quantity: "1".into(),
                                        ..Default::default()
                                    },
                                    w,
                                    cx,
                                );
                                v.changed(cx);
                            }
                        })),
                ),
        );
        if ed.lines.is_empty() {
            table = table.child(
                caption(t)
                    .px_4()
                    .pb_4()
                    .when(ed.validate, |d| d.text_color(t.danger_foreground))
                    .child("Dodaj pozycję ręcznie lub wybierz ją z katalogu."),
            );
        }
        for (i, l) in ed.lines.iter().enumerate() {
            let [name, unit, qty, price, tax, discount] = &l.fields;
            let id = name.entity_id();
            let line = &data.lines[i];
            let calculated = calculate(line);
            let mut actions = row().gap_1();
            for (hint, glyph, action, disabled) in [
                ("Przenieś wyżej", Glyph::ArrowUp, LineAction::Up, i == 0),
                (
                    "Przenieś niżej",
                    Glyph::ArrowDown,
                    LineAction::Down,
                    i + 1 == ed.lines.len(),
                ),
                (
                    "Duplikuj pozycję",
                    Glyph::Copy,
                    LineAction::Duplicate,
                    false,
                ),
                ("Usuń pozycję", Glyph::X, LineAction::Remove, false),
            ] {
                actions = actions.child(
                    tool((hint, i), glyph, hint)
                        .small()
                        .disabled(disabled)
                        .when(matches!(action, LineAction::Remove), |b| {
                            b.text_color(t.danger_foreground)
                        })
                        .on_click(cx.listener(move |v, _, w, cx| {
                            if let Some(ed) = &mut v.editor {
                                ed.edit_line(i, id, action, w, cx);
                                v.changed(cx);
                            }
                        })),
                );
            }
            let labelled_field = |label, input: &Field, kind, invalid: bool, hint: &'static str| {
                let control = field(label, input, kind, cx);
                if ed.validate && invalid {
                    control.child(error(hint))
                } else {
                    control
                }
            };
            let mut block = div()
                .flex()
                .flex_col()
                .flex_none()
                .p_3()
                .gap_2()
                .border_t_1()
                .border_color(t.border)
                .child(
                    row()
                        .child(caption(t).child(format!("{:02}", i + 1)))
                        .child(labelled_field(
                            "Nazwa pozycji",
                            name,
                            None,
                            line.name.trim().is_empty(),
                            "Wpisz nazwę.",
                        ))
                        .child(actions),
                )
                .child(
                    row()
                        .child(labelled_field(
                            "Jednostka",
                            unit,
                            None,
                            line.unit.trim().is_empty(),
                            "Podaj jednostkę.",
                        ))
                        .child(labelled_field(
                            "Ilość",
                            qty,
                            Some(Numeric::Quantity),
                            quantity(&line.quantity).is_err(),
                            "Podaj ilość większą od zera.",
                        ))
                        .child(labelled_field(
                            "Cena netto",
                            price,
                            Some(Numeric::Price),
                            directories::price(&line.net_price).is_err(),
                            "Sprawdź cenę netto.",
                        ))
                        .child(labelled_field(
                            "Rabat %",
                            discount,
                            None,
                            calculation::discount_rate(&line.discount).is_err(),
                            "Od 0 do 100%.",
                        ))
                        .child(labelled_field(
                            "VAT % / zw / np",
                            tax,
                            None,
                            tax_rate(&line.tax).is_err(),
                            "Od 0 do 100%, zw lub np.",
                        )),
                )
                .child(
                    labelled("Opis pozycji (opcjonalny)", cx)
                        .child(notes_field(&l.description, "Opis pozycji")),
                );
            match calculated {
                Ok(calc) => {
                    block = block.child(caption(t).text_right().child(format!(
                        "Netto {}     VAT {}     Brutto {} {}",
                        display_price(calc.amounts.net),
                        display_price(calc.amounts.vat),
                        display_price(calc.amounts.gross),
                        data.currency
                    )))
                }
                Err(e) if ed.validate => {
                    block = block.child(caption(t).text_color(t.danger_foreground).child(e.message))
                }
                _ => (),
            }
            table = table.child(block);
        }
        p = p.child(table);
        if !data.lines.is_empty()
            && let Ok(rows) = calculation::rows(&data.lines)
            && let Ok(rates) = calculation::by_tax(&data.lines, &rows)
        {
            let mut breakdown = card(t)
                .p_4()
                .gap_2()
                .child(heading().child(format!("Zestawienie VAT   {}", data.currency)));
            for (rate, a) in rates {
                breakdown = breakdown.child(
                    row()
                        .flex_wrap()
                        .child(
                            div()
                                .w(px(70.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(rate),
                        )
                        .child(format!("Netto {}", display_price(a.net)))
                        .child(format!("VAT {}", display_price(a.vat)))
                        .child(format!("Brutto {}", display_price(a.gross))),
                );
            }
            p = p.child(breakdown);
        }
        p.child(
            card(t)
                .p_4()
                .gap_2()
                .child(heading().child("Dodatkowe uwagi na fakturze"))
                .child(notes_field(&ed.extra_notes, "Dodatkowe uwagi na fakturze")),
        )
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
        ed.edit_line(0, first, LineAction::Duplicate, w, cx);
        let copy = ed.lines[1].fields[0].entity_id();
        assert_ne!(first, copy);
        ed.edit_line(1, copy, LineAction::Up, w, cx);
        assert_eq!(ed.lines[0].fields[0].entity_id(), copy);
        ed.edit_line(0, copy, LineAction::Down, w, cx);
        ed.edit_line(1, copy, LineAction::Remove, w, cx);
        assert!(ed.remove_line(0, first));
        assert!(!ed.remove_line(0, first));
        assert_eq!(ed.lines.len(), 6);
        for f in ed.fields.iter().chain(ed.lines[0].fields.iter()) {
            exercise_input!(f, w, cx);
        }
    });
    w.refresh();
    w.draw(cx).clear(cx);
    let ed = view.read(cx).editor.as_ref().unwrap();
    let fields = [
        ed.lines.last().unwrap().description.clone(),
        ed.extra_notes.clone(),
    ];
    for field in fields {
        let handle = field.read(cx).focus_handle(cx);
        let original = field.read(cx).value().to_string();
        for key in ["tab", "shift-tab"] {
            w.focus(&handle, cx);
            w.draw(cx).clear(cx);
            assert!(handle.is_focused(w));
            w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            assert!(!handle.is_focused(w) && w.focused(cx).is_some(), "{key}");
            assert_eq!(field.read(cx).value().as_ref(), original);
        }
    }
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
        v.schedule_autosave(cx);
        let main_thread = std::thread::current().id();
        v.dialog(
            w,
            cx,
            move || {
                assert_ne!(std::thread::current().id(), main_thread);
                if std::env::var_os("DZ_TEST_NATIVE_DIALOG").is_some() {
                    return files::confirm(
                        "Test GPUI • Łąka & Syn • wybierz Nie, aby zachować tekst.",
                    );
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
                finish_after_autosave(cx.entity(), w, std::time::Instant::now());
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

#[cfg(test)]
fn finish_after_autosave(view: Entity<Workspace>, w: &mut Window, start: std::time::Instant) {
    w.on_next_frame(move |w, cx| {
        let v = view.read(cx);
        assert!(!v.error, "{}", v.notice);
        assert!(start.elapsed().as_secs() < 10, "Checkpoint not written");
        if !v.editor.as_ref().unwrap().autosave.stored() {
            finish_after_autosave(view, w, start);
            return;
        }
        // Windows UI Automation can still be reading the bounds of the restored
        // field after the dialog closes. Keep the HWND alive through those events.
        w.spawn(cx, async move |cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(650))
                .await;
            cx.update(|w, _| {
                // Simulate exit without discarding the checkpoint.
                RENDERED.store(true, std::sync::atomic::Ordering::SeqCst);
                w.remove_window();
            })
            .unwrap();
        })
        .detach();
    });
}

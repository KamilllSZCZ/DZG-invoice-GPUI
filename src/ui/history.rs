use super::*;
use dualzone_garage_lib::{
    models::invoice::{Draft, Invoice, Summary},
    services::{calculation::totals, directories::display_price, document::Document, invoices},
};
use gpui_kit::component::input::InputState;

struct Preview {
    document: Arc<Document>,
    index: usize,
    image: Arc<Image>,
    number: String,
}
impl Preview {
    fn image(doc: &Document, index: usize) -> Result<Arc<Image>, AppError> {
        Ok(Arc::new(Image::from_bytes(
            ImageFormat::Png,
            doc.png(index, 1)?,
        )))
    }
    fn new(i: &Invoice) -> Result<Self, AppError> {
        let document = Document::new(i)?;
        Ok(Self {
            image: Self::image(&document, 0)?,
            document: Arc::new(document),
            index: 0,
            number: i.number.clone(),
        })
    }
    fn export(document: &Document) -> Result<bool, AppError> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name("Faktura.pdf")
            .save_file()
        else {
            return Ok(false);
        };
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
        {
            return Err(AppError::new("pdf", "Wybierz nazwę z rozszerzeniem .pdf."));
        }
        let mut tmp = tempfile::NamedTempFile::new_in(
            path.parent()
                .ok_or_else(|| AppError::new("pdf", "Nieprawidłowa ścieżka."))?,
        )?;
        std::io::Write::write_all(&mut tmp, &document.pdf()?)?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(true)
    }
}
pub(super) struct History {
    filters: [Entity<InputState>; 3],
    rows: Vec<Summary>,
    issued: Option<bool>,
    page: usize,
    preview: Option<Preview>,
}
impl History {
    pub fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        use gpui_kit::component::input::InputEvent;
        let filters = ["Numer lub nabywca", "Od RRRR-MM-DD", "Do RRRR-MM-DD"]
            .map(|s| cx.new(|cx| InputState::new(w, cx).placeholder(s)));
        for f in &filters {
            cx.subscribe(f, |v, _, ev, cx| {
                if v.form.page != Page::History || v.dialog_open || v.history.preview.is_some() {
                    return;
                }
                match ev {
                    InputEvent::Change => v.changed(cx),
                    InputEvent::PressEnter { .. } => {
                        v.changed(cx);
                        v.load_documents(cx)
                    }
                    _ => (),
                }
            })
            .detach();
        }
        Self {
            filters,
            rows: vec![],
            issued: None,
            page: 0,
            preview: None,
        }
    }
}
impl Workspace {
    pub(super) fn change_document_page(
        &mut self,
        page: Page,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.editor = if page == Page::Invoice {
            Some(editor::Editor::new(
                None,
                Draft::new(&self.saved.document_defaults),
                w,
                cx,
            ))
        } else {
            None
        };
        self.history.preview = None;
        if matches!(page, Page::History | Page::Home) {
            self.load_documents(cx)
        }
    }
    pub(super) fn load_documents(&mut self, cx: &mut Context<Self>) {
        let home = self.form.page == Page::Home;
        let [query, from, to] = self.history.filters.each_ref().map(|f| {
            if home {
                String::new()
            } else {
                f.read(cx).value().to_string()
            }
        });
        self.history.rows.clear();
        self.history.page = 0;
        self.page_scroll.set_offset(Point::default());
        self.query(
            cx,
            move |db| invoices::history(db, &query, &from, &to, home.then_some(5)),
            |v, rows| v.history.rows = rows,
        );
    }

    fn open_document(&mut self, id: i64, issued: bool, w: &mut Window, cx: &mut Context<Self>) {
        if issued {
            self.operation(
                w,
                cx,
                move |db| Preview::new(&invoices::issued(db, id)?),
                |v, preview, w, cx| {
                    v.navigate(Page::History, w, cx);
                    v.history.preview = Some(preview);
                },
            );
        } else {
            self.operation(
                w,
                cx,
                move |db| invoices::draft(db, id),
                move |v, draft, w, cx| {
                    v.navigate(Page::Invoice, w, cx);
                    v.editor = Some(editor::Editor::new(Some(id), draft, w, cx));
                },
            );
        }
    }

    fn submit(
        &mut self,
        issue: bool,
        confirm: impl FnOnce(&mut Self, String, Option<i64>, Draft, &mut Window, &mut Context<Self>),
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AppError> {
        if self.dialog_open {
            return Ok(());
        }
        if w.has_active_dialog(cx) {
            return Ok(());
        }
        let Some(ed) = self.editor.as_ref() else {
            return Ok(());
        };
        let data = ed.data(cx);
        let id = ed.id;
        if !issue {
            self.operation(
                w,
                cx,
                move |db| {
                    let id = invoices::save(db, id, &data)?;
                    Ok((id, data))
                },
                |v, (id, data), _, _| {
                    if let Some(ed) = &mut v.editor {
                        ed.saved(id, data);
                    }
                    v.notice = "Zapisano szkic.".into();
                    v.error = false;
                },
            );
            return Ok(());
        }
        invoices::validate(&data)?;
        if [&self.saved.company.name, &self.saved.company.address]
            .iter()
            .any(|s| s.as_deref().unwrap_or("").trim().is_empty())
        {
            return Err(AppError::new(
                "invoice",
                "Uzupełnij nazwę i adres sprzedawcy w danych firmy.",
            ));
        }
        let total = totals(&data.lines)?;
        let rates = data
            .lines
            .iter()
            .map(|l| l.tax.as_str())
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>()
            .join(", ");
        let seller = self.saved.company.name.as_deref().unwrap_or_default();
        let message = format!(
            "Wystawić nieodwracalnie fakturę z datą {}?\n\nSprzedawca   {seller}\nStatus VAT   {}\nNabywca   {}\nStawki lub oznaczenia   {rates}\nBrutto   {} {}\n\nPotwierdź dane i stawki. Wystawionego dokumentu nie można edytować.",
            data.issued,
            data.vat_status,
            data.buyer.name,
            display_price(total.gross),
            data.currency
        );
        confirm(self, message, id, data, w, cx);
        Ok(())
    }
    fn finish_issue(
        &mut self,
        id: Option<i64>,
        data: Draft,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Never allow an edit during confirmation to change the approved invoice.
        if self
            .editor
            .as_ref()
            .is_none_or(|ed| ed.id != id || ed.data(cx) != data)
        {
            self.fail(
                AppError::new(
                    "invoice",
                    "Dane zmieniły się. Sprawdź fakturę i potwierdź ją ponownie.",
                ),
                cx,
            );
            return;
        }
        self.operation(
            w,
            cx,
            move |db| {
                let invoice = invoices::issue(db, id, &data)?;
                // A preview failure cannot roll back an already committed invoice.
                let preview = Preview::new(&invoice);
                Ok((invoice.number, preview, Assets::number(db)))
            },
            |v, (number, preview, next), w, cx| {
                v.history = History::new(w, cx);
                v.navigate(Page::History, w, cx);
                v.apply_number(next, cx);
                match preview {
                    Ok(preview) => v.history.preview = Some(preview),
                    Err(e) => v.fail(e, cx),
                }
                v.notice = format!("Wystawiono {number}. {}", v.notice)
                    .trim_end()
                    .to_owned();
            },
        );
    }
    pub(super) fn invoice_actions(&self, bottom: Div, cx: &Context<Self>) -> Div {
        let mut b = bottom;
        for (label, issue) in [("Zapisz szkic", false), ("Wystaw fakturę", true)] {
            b = b.child(
                button(label, label, issue).on_click(cx.listener(move |v, _, w, cx| {
                    if let Err(e) = v.submit(
                        issue,
                        |v, message, id, data, w, cx| {
                            v.ask(message, w, cx, move |v, w, cx| {
                                v.finish_issue(id, data, w, cx)
                            })
                        },
                        w,
                        cx,
                    ) {
                        v.fail(e, cx)
                    }
                    cx.notify();
                })),
            );
        }
        b
    }
    pub(super) fn records(&self, mut p: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let t = Theme::global(cx);
        let history = self.form.page == Page::History;
        if history {
            if let Some(preview) = &self.history.preview {
                return self.preview_panel(p, preview, cx);
            }
            let [query, from, to] = &self.history.filters;
            let mut group = tabs(t);
            for (label, filter) in [
                ("Wszystkie", None),
                ("Wystawione", Some(true)),
                ("Szkice", Some(false)),
            ] {
                group = group.child(
                    tab(label, label, self.history.issued == filter, t).on_click(cx.listener(
                        move |v, _, _, cx| {
                            v.history.issued = filter;
                            v.history.page = 0;
                            v.page_scroll.set_offset(Point::default());
                            cx.notify()
                        },
                    )),
                );
            }
            p = p.child(div().flex().flex_none().child(group)).child(
                div()
                    .flex()
                    .flex_none()
                    .child(search_input(query, "Numer lub nabywca", t)),
            );
            let mut row = div().flex().flex_none().items_center().gap_2();
            for (label, field) in [("Od", from), ("Do", to)] {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(date_picker(field, label, cx)),
                );
            }
            p = p.child(
                row.child(
                    button("filter", "Szukaj", true).on_click(cx.listener(|v, _, _, cx| {
                        v.notice.clear();
                        v.error = false;
                        v.load_documents(cx);
                        cx.notify()
                    })),
                )
                .child(
                    button("reset", "Wyczyść", false).on_click(cx.listener(|v, _, w, cx| {
                        v.history = History::new(w, cx);
                        v.notice.clear();
                        v.error = false;
                        v.load_documents(cx);
                        cx.notify()
                    })),
                ),
            );
        }
        if self.loading {
            return p.child(loading(t, "Wczytywanie dokumentów…"));
        }
        let status = if history { self.history.issued } else { None };
        let matches = |item: &&Summary| status.is_none_or(|issued| item.number.is_some() == issued);
        let count = self.history.rows.iter().filter(matches).count();
        if count == 0 {
            let (title, hint) = if history {
                ("Brak wyników", "Zmień filtry lub wybierz inną zakładkę.")
            } else {
                (
                    "Nie masz jeszcze dokumentów",
                    "Tutaj pojawi się pięć ostatnich faktur i szkiców.",
                )
            };
            return p.child(empty(t, Glyph::FileStack, title, hint));
        }
        let mut table = card(t).child(
            table_header(t)
                .child(div().flex_1().child("Dokument i nabywca"))
                .child(div().w(px(100.)).child("Status"))
                .child(div().w(px(120.)).text_right().child("Brutto"))
                .child(
                    div()
                        .w(px(if history { 176. } else { 84. }))
                        .text_right()
                        .child("Działania"),
                ),
        );
        for (n, item) in page_rows(self.history.rows.iter().filter(matches), self.history.page) {
            let id = item.id;
            let issued = item.number.is_some();
            let number = item
                .number
                .clone()
                .unwrap_or_else(|| format!("Szkic #{id}"));
            let row = table_row(t)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(number))
                        .child(caption(t).child(format!("{}    {}", item.date, item.customer))),
                )
                .child(div().flex().w(px(100.)).flex_none().child(badge(t, issued)))
                .child(
                    div()
                        .w(px(120.))
                        .flex_none()
                        .text_right()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(
                            item.gross
                                .map(|g| format!("{} {}", display_price(g), item.currency))
                                .unwrap_or_else(|| "—".into()),
                        ),
                );
            let mut actions = div()
                .flex()
                .flex_none()
                .items_center()
                .justify_end()
                .gap_1()
                .w(px(if history { 176. } else { 84. }))
                .child(
                    button(
                        ("view", n),
                        if issued { "Podgląd" } else { "Edytuj" },
                        false,
                    )
                    .on_click(cx.listener(move |v, _, w, cx| {
                        v.open_document(id, issued, w, cx);
                    })),
                );
            if !issued && self.form.page == Page::History {
                actions = actions.child(destructive(("remove-draft", n), "Usuń szkic").on_click(
                    cx.listener(move |v, _, w, cx| {
                        v.ask("Usunąć ten szkic?".into(), w, cx, move |v, w, cx| {
                            v.operation(
                                w,
                                cx,
                                move |db| invoices::delete_draft(db, id),
                                |v, (), _, cx| v.load_documents(cx),
                            );
                        });
                    }),
                ));
            }
            table = table.child(row.child(actions));
        }
        p = p.child(table);
        if count > PAGE_SIZE {
            p = p.child(pagination(
                count,
                self.history.page,
                |v, page| {
                    v.history.page = page;
                    v.page_scroll.set_offset(Point::default());
                },
                cx,
            ));
        }
        p
    }
    fn preview_panel(
        &self,
        p: Stateful<Div>,
        preview: &Preview,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let mut bar = div()
            .flex()
            .flex_none()
            .gap_2()
            .items_center()
            .flex_wrap()
            .child(
                button("back", "Historia", false).on_click(cx.listener(|v, _, _, cx| {
                    v.history.preview = None;
                    v.notice.clear();
                    cx.notify()
                })),
            )
            .child(format!(
                "{}    {} / {}",
                preview.number,
                preview.index + 1,
                preview.document.count()
            ));
        for (label, idx) in [
            ("Poprzednia", preview.index.checked_sub(1)),
            ("Następna", Some(preview.index + 1)),
        ] {
            if let Some(idx) = idx.filter(|&i| i < preview.document.count()) {
                bar = bar.child(button(label, label, false).on_click(cx.listener(
                    move |v, _, w, cx| {
                        let Some(doc) = v.history.preview.as_ref().map(|p| p.document.clone())
                        else {
                            return;
                        };
                        v.operation(
                            w,
                            cx,
                            move |_| Preview::image(&doc, idx),
                            move |v, image, _, _| {
                                if let Some(p) = &mut v.history.preview {
                                    p.index = idx;
                                    p.image = image;
                                }
                            },
                        );
                    },
                )));
            }
        }
        for (label, print) in [("Zapisz PDF", false), ("Drukuj", true)] {
            bar = bar.child(button(label, label, !print).on_click(cx.listener(
                move |v, _, w, cx| {
                    let Some(doc) = v.history.preview.as_ref().map(|p| p.document.clone()) else {
                        return;
                    };
                    v.dialog(
                        w,
                        cx,
                        move || {
                            if print {
                                files::print_document(&doc)
                            } else {
                                Preview::export(&doc)
                            }
                        },
                        move |v, result, _, cx| match result {
                            Ok(true) => {
                                v.error = false;
                                v.notice = if print {
                                    "Przekazano do druku."
                                } else {
                                    "Zapisano PDF."
                                }
                                .into()
                            }
                            Ok(false) => (),
                            Err(e) => v.fail(e, cx),
                        },
                    );
                },
            )));
        }
        p.child(bar).child(
            img(preview.image.clone())
                .w_full()
                .max_w(px(800.))
                .flex_none()
                .aspect_ratio(800. / 1132.)
                .object_fit(ObjectFit::Contain),
        )
    }
}
#[cfg(test)]
pub(super) fn exercise_documents(
    view: &Entity<Workspace>,
    w: &mut Window,
    cx: &mut App,
    step: usize,
) {
    use dualzone_garage_lib::services::{calculation::Line, directories::Customer};
    view.update(cx, |v, cx| {
        match step {
            0 => {
                for filter in &v.history.filters {
                    exercise_input!(filter, w, cx);
                }
                v.navigate(Page::Company, w, cx);
                v.form.set_test_field("name", "Test", w, cx);
                v.form.set_test_field("address", "Adres", w, cx);
                assert!(!v.can_leave(cx));
                v.save_form(w, cx);
                assert!(v.dialog_open);
            }
            1 => {
                assert!(v.can_leave(cx));
                assert_eq!(v.saved.company.name.as_deref(), Some("Test"));
                assert_eq!(v.saved.company.address.as_deref(), Some("Adres"));
                v.navigate(Page::Invoice, w, cx);
                let d = Draft {
                    buyer: Customer {
                        name: "Test Łódź".into(),
                        address: "Test 1".into(),
                        ..Default::default()
                    },
                    issued: "2026-03-01".into(),
                    sold: "2026-03-01".into(),
                    due: "2026-03-10".into(),
                    method: "Test".into(),
                    currency: "PLN".into(),
                    vat_status: "Test".into(),
                    lines: vec![Line {
                        name: "Towar".into(),
                        quantity: "1,5".into(),
                        unit: "szt.".into(),
                        net_price: "12".into(),
                        tax: "23".into(),
                    }],
                    ..Default::default()
                };
                v.editor = Some(editor::Editor::new(None, d, w, cx));
                for _ in 0..2 {
                    v.submit(false, |_, _, _, _, _, _| panic!(), w, cx).unwrap();
                }
                assert!(v.dialog_open && !v.request_close(w, cx));
            }
            2 => {
                assert!(v.can_leave(cx));
                v.navigate(Page::History, w, cx);
            }
            3 => {
                assert_eq!(v.history.rows.len(), 1);
                let id = v.history.rows[0].id;
                v.open_document(id, false, w, cx);
            }
            4 => {
                let id = v.editor.as_ref().unwrap().id.unwrap();
                v.submit(true, |_, _, _, _, _, _| (), w, cx).unwrap();
                assert!(invoices::draft(&v.db, id).is_ok());
                v.submit(
                    true,
                    |v, message, id, data, w, cx| {
                        assert!(message.contains("22,14"));
                        v.finish_issue(id, data, w, cx);
                    },
                    w,
                    cx,
                )
                .unwrap();
                v.submit(true, |_, _, _, _, _, _| panic!("duplicate issue"), w, cx)
                    .unwrap();
            }
            5 => {
                assert!(v.history.preview.is_some(), "{}", v.notice);
                assert!(v.editor.is_none());
                assert_eq!(v.history.rows.len(), 1);
                assert!(v.history.rows[0].number.is_some());
                assert_eq!(v.history.rows[0].gross, Some(2214));
                v.navigate(Page::Home, w, cx);
            }
            6 => {
                assert!(v.form.page == Page::Home);
                assert_eq!(v.history.rows.len(), 1);
                assert_eq!(v.history.rows[0].gross, Some(2214));
            }
            _ => unreachable!(),
        }
        cx.notify();
    });
}

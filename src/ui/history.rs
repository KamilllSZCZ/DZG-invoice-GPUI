use super::*;
use dualzone_garage_lib::{
    models::invoice::{Draft, Invoice, Summary},
    services::{calculation::totals, directories::display_price, document::Document, invoices},
};
use gpui_kit::component::{
    Sizable,
    input::InputState,
    menu::{DropdownMenu, PopupMenuItem},
};
use register::{Filter, Sort};
#[derive(Clone, Copy)]
enum Action {
    View,
    Export,
    Print,
    Copy,
    Delete,
}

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
    filters: [Entity<InputState>; 5],
    rows: Vec<Summary>,
    filter: Filter,
    count: usize,
    page: usize,
    preview: Option<Preview>,
}
impl History {
    pub(super) fn previewing(&self) -> bool {
        self.preview.is_some()
    }
    pub fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        use gpui_kit::component::input::InputEvent;
        let filters = [
            "Numer lub nabywca",
            "Od RRRR-MM-DD",
            "Do RRRR-MM-DD",
            "Kontrahent",
            "Waluta",
        ]
        .map(|s| cx.new(|cx| InputState::new(w, cx).placeholder(s)));
        for f in &filters {
            cx.subscribe(f, |v, _, ev, cx| {
                if !matches!(v.form.page, Page::History | Page::Drafts)
                    || v.dialog_open
                    || v.history.preview.is_some()
                {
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
            filter: Filter::default(),
            count: 0,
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
        match page {
            Page::Home => self.load_dashboard(cx),
            Page::History | Page::Drafts => {
                self.history = History::new(w, cx);
                if page == Page::Drafts {
                    self.history.filter.sort = Sort::Recent;
                }
                self.load_documents(cx)
            }
            _ => (),
        }
    }
    fn load_documents(&mut self, cx: &mut Context<Self>) {
        let [query, from, to, buyer, currency] = self
            .history
            .filters
            .each_ref()
            .map(|f| f.read(cx).value().to_string());
        self.history.filter = Filter {
            query,
            from,
            to,
            buyer,
            currency,
            issued: Some(self.form.page == Page::History),
            ..self.history.filter.clone()
        };
        self.document_page(0, cx);
    }
    fn document_page(&mut self, page: usize, cx: &mut Context<Self>) {
        self.history.rows.clear();
        self.history.page = page;
        let filter = self.history.filter.clone();
        self.page_scroll.set_offset(Point::default());
        self.query(
            cx,
            move |db| register::search(db, &filter, page, PAGE_SIZE),
            |v, data| {
                v.history.count = data.count;
                v.history.rows = data.rows;
            },
        );
    }

    pub(super) fn open_document(
        &mut self,
        id: i64,
        issued: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if issued {
            self.operation(
                w,
                cx,
                move |db| Preview::new(&invoices::issued(db, id)?),
                |v, preview, w, cx| {
                    if v.form.page != Page::History {
                        v.navigate(Page::History, w, cx);
                    }
                    v.page_scroll.set_offset(Point::default());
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
            self.pause_autosave();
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
        if let Some(editor) = &mut self.editor {
            editor.validate = true;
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
        self.pause_autosave();
        self.operation(
            w,
            cx,
            move |db| {
                let invoice = invoices::issue(db, id, &data)?;
                // A preview failure cannot roll back an already committed invoice.
                let preview = Preview::new(&invoice);
                Ok((
                    invoice.number,
                    preview,
                    Assets::number(db),
                    numbering::get_numbering_settings(db),
                ))
            },
            |v, (number, preview, next, series), w, cx| {
                v.history = History::new(w, cx);
                v.navigate(Page::History, w, cx);
                v.apply_number(next, cx);
                match series {
                    Ok(series) => v.saved.numbering = series,
                    Err(error) => v.fail(error, cx),
                }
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
        let mut b = div().flex().flex_none().items_center().gap_2().child(
            button("preview-draft", "Podgląd", false).on_click(cx.listener(|v, _, w, cx| {
                let Some(ed) = &mut v.editor else { return };
                ed.validate = true;
                let data = ed.data(cx);
                v.operation(
                    w,
                    cx,
                    move |db| Preview::new(&invoices::preview(db, &data)?),
                    |v, preview, _, _| {
                        v.notice.clear();
                        v.error = false;
                        v.history.preview = Some(preview);
                    },
                );
            })),
        );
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
        bottom.child(b)
    }
    fn run_action(
        &mut self,
        action: Action,
        id: i64,
        issued: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.dialog_open {
            return;
        }
        match action {
            Action::View => self.open_document(id, issued, w, cx),
            Action::Copy => self.operation(
                w,
                cx,
                move |db| {
                    let draft_id = invoices::copy_as_draft(db, id)?;
                    Ok((draft_id, invoices::draft(db, draft_id)?))
                },
                |v, (id, d), w, cx| {
                    v.navigate(Page::Invoice, w, cx);
                    v.editor = Some(editor::Editor::new(Some(id), d, w, cx));
                    v.notice = "Utworzono szkic. Sprawdź daty, ceny i dane nabywcy.".into();
                },
            ),
            Action::Delete => self.ask("Usunąć ten szkic?".into(), w, cx, move |v, w, cx| {
                v.operation(
                    w,
                    cx,
                    move |db| invoices::delete_draft(db, id),
                    |v, (), _, cx| v.load_documents(cx),
                );
            }),
            Action::Export | Action::Print => {
                let print = matches!(action, Action::Print);
                self.operation(
                    w,
                    cx,
                    move |db| {
                        let doc = Document::new(&invoices::issued(db, id)?)?;
                        if print {
                            files::print_document(&doc)
                        } else {
                            Preview::export(&doc)
                        }
                    },
                    move |v, done, _, cx| {
                        if done {
                            v.changed(cx);
                            v.notice = if print {
                                "Przekazano do druku."
                            } else {
                                "Zapisano PDF."
                            }
                            .into();
                        }
                    },
                );
            }
        }
    }
    pub(super) fn records(&self, mut p: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let t = Theme::global(cx);
        if let Some(preview) = &self.history.preview {
            return self.preview_panel(p, preview, cx);
        }
        let issued = self.form.page == Page::History;
        let [query, from, to, buyer, currency] = &self.history.filters;
        let filters = card(t)
            .p_3()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(search_input(
                        query,
                        "Numer lub nabywca",
                        t,
                    )))
                    .child(div().flex_1().min_w_0().child(text_input(
                        buyer,
                        "Kontrahent",
                        None,
                        cx,
                    )))
                    .child(
                        div()
                            .w(px(90.))
                            .child(text_input(currency, "Waluta", None, cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(div().flex_1().min_w_0().child(date_picker(from, "Od", cx)))
                    .child(div().flex_1().min_w_0().child(date_picker(to, "Do", cx)))
                    .child(
                        button("filter", "Szukaj", true).on_click(cx.listener(|v, _, _, cx| {
                            v.changed(cx);
                            v.load_documents(cx)
                        })),
                    )
                    .child(
                        button("clear", "Wyczyść", false)
                            .on_click(cx.listener(|v, _, w, cx| v.navigate(v.form.page, w, cx))),
                    ),
            );
        p = p.child(filters);
        if self.loading {
            return p.child(loading(t, "Wczytywanie dokumentów…"));
        }
        if self.error && self.history.rows.is_empty() {
            return p;
        }
        if self.history.rows.is_empty() {
            return p.child(empty(
                t,
                Glyph::FileStack,
                if issued {
                    "Brak faktur"
                } else {
                    "Brak wersji roboczych"
                },
                "Sprawdź filtry lub rozpocznij nową fakturę.",
            ));
        }
        let mut head = table_header(t);
        for (sort, title, width) in [
            (Sort::Number, if issued { "Numer" } else { "Szkic" }, 86.),
            (Sort::Date, "Data", 86.),
            (Sort::Buyer, "Nabywca", 0.),
            (Sort::Currency, "Waluta", 67.),
            (Sort::Gross, "Brutto", 88.),
        ] {
            if !issued && sort == Sort::Gross {
                continue;
            }
            let current = self.history.filter.sort == sort;
            let mut field = button(title, title, false)
                .small()
                .ghost()
                .px_1()
                .when(current, |b| {
                    b.icon(if self.history.filter.ascending {
                        Glyph::ArrowUp
                    } else {
                        Glyph::ArrowDown
                    })
                    .text_color(t.ring)
                });
            field = field.on_click(cx.listener(move |v, _, _, cx| {
                let filter = &mut v.history.filter;
                filter.ascending = filter.sort != sort || !filter.ascending;
                filter.sort = sort;
                v.document_page(0, cx);
            }));
            head = head.child(
                div()
                    .flex()
                    .when(width > 0., |d| d.w(px(width)).flex_none())
                    .when(width == 0., |d| d.flex_1().min_w_0())
                    .child(field),
            );
        }
        let mut table = card(t).child(head.child(div().w(px(67.)).text_right().child("Akcje")));
        for item in &self.history.rows {
            let id = item.id;
            let view = cx.weak_entity();
            let menu = tool(("actions", id as usize), Glyph::Ellipsis, "Akcje dokumentu")
                .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                    let actions: &[(&str, Action)] = if issued {
                        &[
                            ("Podgląd", Action::View),
                            ("Zapisz PDF", Action::Export),
                            ("Drukuj", Action::Print),
                            ("Utwórz szkic", Action::Copy),
                        ]
                    } else {
                        &[("Edytuj", Action::View), ("Usuń szkic", Action::Delete)]
                    };
                    for &(label, action) in actions {
                        let view = view.clone();
                        menu = menu.item(PopupMenuItem::new(label).on_click(move |_, w, cx| {
                            let _ =
                                view.update(cx, |v, cx| v.run_action(action, id, issued, w, cx));
                        }));
                    }
                    menu
                });
            let row = table_row(t)
                .child(
                    div()
                        .w(px(86.))
                        .flex_none()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(item.number.clone().unwrap_or_else(|| format!("#{id}"))),
                )
                .child(div().w(px(86.)).flex_none().child(item.date.clone()))
                .child(div().flex_1().min_w_0().child(item.customer.clone()))
                .child(div().w(px(67.)).flex_none().child(item.currency.clone()))
                .when(issued, |d| {
                    d.child(
                        div()
                            .w(px(88.))
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(item.gross.map(display_price).unwrap_or_default()),
                    )
                })
                .child(
                    div()
                        .flex()
                        .w(px(67.))
                        .flex_none()
                        .justify_end()
                        .child(
                            tool(
                                ("open", id as usize),
                                if issued {
                                    Glyph::Eye
                                } else {
                                    Glyph::FilePenLine
                                },
                                if issued { "Podgląd" } else { "Edytuj" },
                            )
                            .on_click(
                                cx.listener(move |v, _, w, cx| v.open_document(id, issued, w, cx)),
                            ),
                        )
                        .child(menu),
                );
            table = table.child(row);
        }
        p = p.child(table);
        if self.history.count > PAGE_SIZE {
            p = p.child(pagination(
                self.history.count,
                self.history.page,
                |v, page, cx| v.document_page(page, cx),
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
                button(
                    "back",
                    if self.form.page == Page::Invoice {
                        "Wróć do edycji"
                    } else {
                        "Faktury"
                    },
                    false,
                )
                .on_click(cx.listener(|v, _, _, cx| {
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
        if self.form.page != Page::Invoice {
            for (label, print) in [("Zapisz PDF", false), ("Drukuj", true)] {
                bar = bar.child(button(label, label, !print).on_click(cx.listener(
                    move |v, _, w, cx| {
                        let Some(doc) = v.history.preview.as_ref().map(|p| p.document.clone())
                        else {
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
                    lines: vec![
                        Line {
                            name: "Towar".into(),
                            quantity: "1,5".into(),
                            unit: "szt.".into(),
                            net_price: "12,99".into(),
                            tax: "23".into(),
                            description: "Opis części i zakres prac.".into(),
                            discount: "10".into(),
                        },
                        Line {
                            name: "Usługa".into(),
                            quantity: "1,25".into(),
                            unit: "h".into(),
                            net_price: "100".into(),
                            tax: "8%".into(),
                            discount: "12,50%".into(),
                            ..Default::default()
                        },
                    ],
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
                v.navigate(Page::Drafts, w, cx);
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
                        assert!(message.contains("139,70"));
                        assert_eq!(data.lines[1].discount, "12,50%");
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
                assert_eq!(v.saved.numbering[0].next_counter, 2);
                assert_eq!(v.history.rows.len(), 1);
                assert!(v.history.rows[0].number.is_some());
                assert_eq!(v.history.rows[0].gross, Some(13970));
                v.navigate(Page::Home, w, cx);
            }
            6 => {
                assert!(v.form.page == Page::Home);
                assert_eq!(v.overview.recent.len(), 1);
                assert_eq!(v.overview.recent[0].gross, Some(13970));
            }
            _ => unreachable!(),
        }
        cx.notify();
    });
}

use super::*;
use dualzone_garage_lib::{
    models::invoice::{Draft, Invoice, Summary},
    services::{calculation::totals, directories::display_price, document::Document, invoices},
};
use gpui_kit::component::input::{Input, InputState};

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
    preview: Option<Preview>,
}
impl History {
    pub fn new(w: &mut Window, cx: &mut App) -> Self {
        Self {
            filters: ["Numer lub nabywca", "Od RRRR-MM-DD", "Do RRRR-MM-DD"]
                .map(|s| cx.new(|cx| InputState::new(w, cx).placeholder(s))),
            rows: vec![],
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
    pub(super) fn load_documents(&mut self, cx: &App) {
        let home = self.form.page == Page::Home;
        let [query, from, to] = self.history.filters.each_ref().map(|f| {
            if home {
                String::new()
            } else {
                f.read(cx).value().to_string()
            }
        });
        self.history.rows.clear();
        match invoices::history(&self.db, &query, &from, &to, home.then_some(5)) {
            Ok(rows) => self.history.rows = rows,
            Err(e) => self.fail(e),
        }
    }
    fn show_invoice(&mut self, i: Invoice, w: &mut Window, cx: &mut Context<Self>) {
        self.navigate(Page::History, w, cx);
        match Preview::new(&i) {
            Ok(preview) => self.history.preview = Some(preview),
            Err(e) => self.fail(e),
        }
    }
    fn submit(
        &mut self,
        issue: bool,
        confirm: impl FnOnce(&mut Self, String, &mut Window, &mut Context<Self>),
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), AppError> {
        let Some(ed) = self.editor.as_mut().filter(|ed| !ed.picking()) else {
            return Ok(());
        };
        let data = ed.data(cx);
        if !issue {
            let id = invoices::save(&self.db, ed.id, &data)?;
            ed.saved(id, data);
            self.notice = "Zapisano szkic.".into();
            self.error = false;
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
        confirm(self, message, w, cx);
        Ok(())
    }
    fn finish_issue(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<(), AppError> {
        let Some(ed) = self.editor.as_ref() else {
            return Ok(());
        };
        let i = invoices::issue(&self.db, ed.id, &ed.data(cx))?;
        let number = i.number.clone();
        self.refresh_assets();
        self.history = History::new(w, cx);
        self.show_invoice(i, w, cx);
        if self.error {
            self.notice = format!("Wystawiono {number}. {}", self.notice)
        } else {
            self.notice = format!("Wystawiono {number}.")
        }
        Ok(())
    }
    pub(super) fn invoice_actions(&self, bottom: Div, cx: &Context<Self>) -> Div {
        let mut b = bottom;
        for (label, issue) in [("Zapisz szkic", false), ("Wystaw fakturę", true)] {
            b = b.child(
                button(label, label, issue).on_click(cx.listener(move |v, _, w, cx| {
                    if let Err(e) = v.submit(
                        issue,
                        |v, message, w, cx| {
                            v.ask(message, w, cx, |v, w, cx| {
                                if let Err(e) = v.finish_issue(w, cx) {
                                    v.fail(e)
                                }
                            })
                        },
                        w,
                        cx,
                    ) {
                        v.fail(e)
                    }
                    cx.notify();
                })),
            );
        }
        b
    }
    pub(super) fn records(&self, mut p: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        if self.form.page == Page::History {
            if let Some(preview) = &self.history.preview {
                return self.preview_panel(p, preview, cx);
            }
            let mut row = div().flex().flex_none().items_center().gap_2();
            for f in &self.history.filters {
                row = row.child(div().flex_1().min_w_0().child(Input::new(f)))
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
        if self.history.rows.is_empty() {
            return p.child("Brak dokumentów do wyświetlenia.");
        }
        for (n, item) in self.history.rows.iter().enumerate() {
            let id = item.id;
            let issued = item.number.is_some();
            let number = item
                .number
                .clone()
                .unwrap_or_else(|| format!("Szkic #{id}"));
            let mut row = div()
                .flex()
                .flex_none()
                .items_center()
                .gap_3()
                .py_2()
                .border_t_1()
                .border_color(rgb(0x656571))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(number))
                        .child(format!("{}    {}", item.date, item.customer)),
                )
                .child(
                    item.gross
                        .map(|g| format!("{} {}", display_price(g), item.currency))
                        .unwrap_or_default(),
                )
                .child(
                    button(
                        ("view", n),
                        if issued { "Podgląd" } else { "Edytuj" },
                        false,
                    )
                    .on_click(cx.listener(move |v, _, w, cx| {
                        if issued {
                            match invoices::issued(&v.db, id) {
                                Ok(i) => v.show_invoice(i, w, cx),
                                Err(e) => v.fail(e),
                            }
                        } else {
                            match invoices::draft(&v.db, id) {
                                Ok(d) => {
                                    v.navigate(Page::Invoice, w, cx);
                                    v.editor = Some(editor::Editor::new(Some(id), d, w, cx))
                                }
                                Err(e) => v.fail(e),
                            }
                        }
                        cx.notify()
                    })),
                );
            if !issued && self.form.page == Page::History {
                row = row.child(button(("remove-draft", n), "Usuń szkic", false).on_click(
                    cx.listener(move |v, _, w, cx| {
                        v.ask("Usunąć ten szkic?".into(), w, cx, move |v, _, cx| {
                            match invoices::delete_draft(&v.db, id) {
                                Ok(()) => v.load_documents(cx),
                                Err(e) => v.fail(e),
                            }
                        });
                    }),
                ));
            }
            p = p.child(row);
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
                    move |v, _, _, cx| {
                        let p = v.history.preview.as_mut().unwrap();
                        match Preview::image(&p.document, idx) {
                            Ok(image) => {
                                p.index = idx;
                                p.image = image
                            }
                            Err(e) => v.fail(e),
                        }
                        cx.notify()
                    },
                )));
            }
        }
        for (label, print) in [("Zapisz PDF", false), ("Drukuj", true)] {
            bar = bar.child(button(label, label, !print).on_click(cx.listener(
                move |v, _, w, cx| {
                    let doc = v.history.preview.as_ref().unwrap().document.clone();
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
                        move |v, result, _, _| match result {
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
                            Err(e) => v.fail(e),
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
pub(super) fn exercise_documents(view: &Entity<Workspace>, w: &mut Window, cx: &mut App) {
    use dualzone_garage_lib::services::{calculation::Line, directories::Customer};
    let draw = |w: &mut Window, cx: &mut App| {
        w.refresh();
        w.draw(cx).clear(cx)
    };
    view.update(cx, |v, cx| {
        settings::save_company_settings(
            &v.db,
            SellerProfile {
                name: Some("Test".into()),
                address: Some("Adres".into()),
                ..Default::default()
            },
        )
        .unwrap();
        v.reload(w, cx).unwrap();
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
        v.submit(false, |_, _, _, _| panic!(), w, cx).unwrap();
        assert!(v.can_leave(cx));
        cx.notify()
    });
    draw(w, cx);
    view.update(cx, |v, cx| {
        v.navigate(Page::History, w, cx);
        assert_eq!(v.history.rows.len(), 1);
        cx.notify()
    });
    draw(w, cx);
    view.update(cx, |v, cx| {
        let id = v.history.rows[0].id;
        let draft = invoices::draft(&v.db, id).unwrap();
        v.navigate(Page::Invoice, w, cx);
        v.editor = Some(editor::Editor::new(Some(id), draft, w, cx));
        v.submit(true, |_, _, _, _| (), w, cx).unwrap();
        assert!(invoices::draft(&v.db, id).is_ok());
        v.submit(
            true,
            |v, message, w, cx| {
                assert!(message.contains("22,14"));
                v.finish_issue(w, cx).unwrap();
            },
            w,
            cx,
        )
        .unwrap();
        assert!(v.history.preview.is_some(), "{}", v.notice);
        assert!(v.editor.is_none());
        assert!(v.history.rows[0].number.is_some());
        cx.notify()
    });
    draw(w, cx);
    view.update(cx, |v, cx| {
        v.navigate(Page::Home, w, cx);
        assert_eq!(v.history.rows[0].gross, Some(2214));
        cx.notify()
    });
    draw(w, cx);
}

use super::*;
use dualzone_garage_lib::services::view::{Column, DirectoryView};
use gpui_kit::component::Sizable;
struct Details {
    id: i64,
    page: usize,
    documents: register::Results,
}
use dualzone_garage_lib::services::directories::{self, Directory, Entry};
use gpui_kit::component::input::InputState;

pub(super) struct DirectoryList {
    pub(super) query: Entity<InputState>,
    page: usize,
    kind: &'static str,
    sort: Column,
    ascending: bool,
    details: Option<Details>,
    rows: Vec<(i64, Entry)>,
}

impl DirectoryList {
    #[cfg(test)]
    pub(super) fn exercise_search(&self, w: &mut Window, cx: &mut App) {
        exercise_input!(self.query, w, cx);
    }
    pub fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        Self::with_view(&DirectoryView::default(), w, cx)
    }
    fn with_view(prefs: &DirectoryView, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        use gpui_kit::component::input::InputEvent;
        let query = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(prefs.query.clone())
                .placeholder("Wyszukaj w kartotece")
        });
        cx.subscribe(&query, |v, _, ev, cx| {
            if !v.dialog_open
                && let Some(dir) = v.form.page.directory()
                && matches!(ev, InputEvent::PressEnter { .. })
            {
                v.changed(cx);
                v.search(dir, cx);
            }
        })
        .detach();
        Self {
            query,
            kind: match prefs.kind.as_str() {
                "service" => "service",
                "product" => "product",
                _ => "",
            },
            sort: prefs.sort,
            ascending: prefs.ascending,
            details: None,
            rows: vec![],
            page: 0,
        }
    }
}
impl Workspace {
    pub(super) fn navigate(&mut self, page: Page, w: &mut Window, cx: &mut Context<Self>) {
        if self.dialog_open {
            return;
        }
        let current = self.form.page;
        if current.directory().is_some() && self.list.details.is_none() {
            self.positions
                .insert(current, (self.list.page, self.page_scroll.offset()));
        } else if matches!(current, Page::History | Page::Drafts) {
            self.positions
                .insert(current, (self.history.page, self.page_scroll.offset()));
        } else if current.parent() == current
            && current != Page::Invoice
            && current.directory().is_none()
        {
            self.positions
                .insert(current, (0, self.page_scroll.offset()));
        }
        w.blur(cx);
        self.page_scroll = ScrollHandle::new();
        self.invalidate_query();
        self.notice.clear();
        self.error = false;
        if page.directory().is_none() {
            if let Some((_, offset)) = self.positions.get(&page) {
                self.page_scroll.set_offset(*offset);
            }
        } else {
            let prefs = if page == Page::Customers {
                &self.preferences.customers
            } else {
                &self.preferences.catalog
            };
            self.list = DirectoryList::with_view(prefs, w, cx);
        }
        self.form = Form::new(page, &self.saved, w, cx);
        self.change_document_page(page, w, cx);
        if matches!(page, Page::Invoice | Page::CustomerEditor) {
            self.buyers.clear();
            self.query(
                cx,
                |db| directories::list(db, Directory::Customers, ""),
                |v, data| v.buyers = data,
            );
        }
        if page == Page::Series {
            self.refresh_series(cx);
        }
        if page == Page::Backup {
            self.load_backups(cx);
        }
        if let Some(dir) = page.directory() {
            let position = self.positions.get(&page).copied().unwrap_or_default();
            self.load_directory(dir, position, cx)
        }
    }
    fn search(&mut self, dir: Directory, cx: &mut Context<Self>) {
        self.load_directory(dir, Default::default(), cx)
    }
    fn load_directory(
        &mut self,
        dir: Directory,
        position: (usize, Point<Pixels>),
        cx: &mut Context<Self>,
    ) {
        self.list.rows.clear();
        self.list.details = None;
        self.list.page = 0;
        self.page_scroll.set_offset(Point::default());
        let query = self.list.query.read(cx).value().to_string();
        let (kind, sort, ascending) = (self.list.kind, self.list.sort, self.list.ascending);
        let prefs = DirectoryView {
            query: query.clone(),
            kind: kind.into(),
            sort,
            ascending,
        };
        self.query(
            cx,
            {
                move |db| {
                    let mut rows = directories::list(db, dir, &query)?;
                    if !kind.is_empty() {
                        rows.retain(|(_, entry)| matches!(entry,Entry::Item(i) if i.kind==kind));
                    }
                    rows.sort_by(|(_, a), (_, b)| {
                        let order = match (sort, a, b) {
                            (Column::Price, Entry::Item(x), Entry::Item(y)) => {
                                x.price_grosz.cmp(&y.price_grosz)
                            }
                            (Column::Tax, Entry::Item(x), Entry::Item(y)) => {
                                x.tax_label.cmp(&y.tax_label)
                            }
                            (Column::Unit, Entry::Item(x), Entry::Item(y)) => x.unit.cmp(&y.unit),
                            _ => a.name().to_lowercase().cmp(&b.name().to_lowercase()),
                        };
                        if ascending { order } else { order.reverse() }
                    });
                    Ok(rows)
                }
            },
            move |v, rows| {
                if dir == Directory::Customers {
                    v.preferences.customers = prefs;
                } else {
                    v.preferences.catalog = prefs;
                }
                v.list.page = position.0.min(rows.len().saturating_sub(1) / PAGE_SIZE);
                v.list.rows = rows;
                v.page_scroll.set_offset(position.1);
            },
        );
    }
    pub(super) fn similar_customer(&self, cx: &App) -> Option<&str> {
        if self.form.page != Page::CustomerEditor {
            return None;
        }
        let data = serde_json::from_value(self.form.draft(cx).ok()?).ok()?;
        self.buyers.iter().find_map(|(id, e)| match e {
            Entry::Customer(c) if Some(*id) != self.form.id() && directories::similar(&data, c) => {
                Some(c.name.as_str())
            }
            _ => None,
        })
    }
    fn customer_details(&mut self, id: i64, page: usize, cx: &mut Context<Self>) {
        if self.list.details.is_none() {
            self.positions
                .insert(self.form.page, (self.list.page, self.page_scroll.offset()));
        }
        self.page_scroll.set_offset(Point::default());
        self.query(
            cx,
            move |db| {
                register::search(
                    db,
                    &register::Filter {
                        customer_id: Some(id),
                        ..Default::default()
                    },
                    page,
                    PAGE_SIZE,
                )
            },
            move |v, documents| {
                v.list.details = Some(Details {
                    id,
                    page,
                    documents,
                })
            },
        );
    }
    pub(super) fn close_details(&mut self) -> bool {
        if self.list.details.take().is_none() {
            return false;
        }
        self.invalidate_query();
        if let Some((_, offset)) = self.positions.get(&self.form.page) {
            self.page_scroll.set_offset(*offset);
        }
        true
    }
    fn details_panel(
        &self,
        panel: Stateful<Div>,
        d: &Details,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let id = d.id;
        let t = Theme::global(cx);
        let Some((_, Entry::Customer(c))) = self.list.rows.iter().find(|row| row.0 == id) else {
            return panel;
        };
        let mut info = card(t).p_4().gap_2().child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(heading().child(c.name.clone()))
                .child(
                    button("all-customers", "Wróć do listy", false).on_click(cx.listener(
                        |v, _, _, cx| {
                            v.close_details();
                            cx.notify();
                        },
                    )),
                ),
        );
        for (label, value) in [
            ("NIP", &c.tax_id),
            ("Adres", &c.address),
            ("E-mail", &c.email),
            ("Telefon", &c.phone),
        ] {
            info = info.child(
                div()
                    .flex()
                    .gap_3()
                    .child(caption(t).w_20().child(label))
                    .child(if value.is_empty() {
                        "—".to_owned()
                    } else {
                        value.clone()
                    }),
            );
        }
        let count = d.documents.count;
        info=info.child(heading().child(format!("Powiązane dokumenty ({count})"))).child(caption(t).child(if count>0{"Powiązanego kontrahenta nie można usunąć. Edycja danych nie zmieni wystawionych faktur."}else{"Nie ma faktur ani szkiców przypisanych do tego wpisu."}));
        for doc in &d.documents.rows {
            let key = doc.id;
            let issued = doc.number.is_some();
            info = info.child(
                table_row(t)
                    .child(
                        div().flex_1().child(
                            doc.number
                                .clone()
                                .unwrap_or_else(|| format!("Szkic #{key}")),
                        ),
                    )
                    .child(doc.date.clone())
                    .child(
                        doc.gross
                            .map(|n| format!("{} {}", directories::display_price(n), doc.currency))
                            .unwrap_or_default(),
                    )
                    .child(
                        button(
                            ("view-document", key as usize),
                            if issued { "Podgląd" } else { "Edytuj" },
                            false,
                        )
                        .small()
                        .on_click(
                            cx.listener(move |v, _, w, cx| v.open_document(key, issued, w, cx)),
                        ),
                    ),
            );
        }
        panel.child(info).child(pagination(
            count,
            d.page,
            move |v, page, cx| v.customer_details(id, page, cx),
            cx,
        ))
    }
    fn edit_entry(&mut self, id: i64, duplicate: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some((_, entry)) = self.list.rows.iter().find(|row| row.0 == id).cloned() else {
            return;
        };
        let form = if duplicate {
            Form::duplicate(id, &entry, w, cx)
        } else {
            Form::edit(id, &entry, w, cx)
        };
        self.navigate(form.page, w, cx);
        self.form = form;
        cx.notify();
    }
    pub(super) fn directory_panel(
        &self,
        dir: Directory,
        panel: Stateful<Div>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let t = Theme::global(cx);
        let (editor, label) = match dir {
            Directory::Customers => (Page::CustomerEditor, "Dodaj kontrahenta"),
            Directory::Catalog => (Page::ItemEditor, "Dodaj pozycję"),
        };
        if let Some(details) = &self.list.details {
            return self.details_panel(panel, details, cx);
        }
        let mut panel = panel.child(
            div()
                .flex()
                .gap_2()
                .items_center()
                .flex_none()
                .child(div().flex_1().min_w_0().child(search_input(
                    &self.list.query,
                    "Wyszukaj w kartotece",
                    t,
                )))
                .child(button("search", "Szukaj", false).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.notice.clear();
                        this.search(dir, cx);
                        cx.notify();
                    },
                )))
                .child(
                    button("add", label, true)
                        .icon(Glyph::Plus)
                        .on_click(cx.listener(move |this, _, w, cx| {
                            this.navigate(editor, w, cx);
                            cx.notify();
                        })),
                ),
        );
        if dir == Directory::Catalog {
            let mut kinds = tabs(t);
            for (i, (kind, label)) in [
                ("", "Wszystkie"),
                ("service", "Usługi"),
                ("product", "Produkty"),
            ]
            .into_iter()
            .enumerate()
            {
                kinds = kinds.child(
                    tab(("kind-filter", i), label, self.list.kind == kind, t).on_click(
                        cx.listener(move |v, _, _, cx| {
                            v.list.kind = kind;
                            v.search(dir, cx);
                        }),
                    ),
                );
            }
            panel = panel.child(kinds);
        }
        if self.loading {
            return panel.child(loading(t, "Wczytywanie kartoteki…"));
        }
        if self.list.rows.is_empty() {
            return panel.child(empty(
                t,
                if editor == Page::CustomerEditor {
                    Glyph::Users
                } else {
                    Glyph::Package
                },
                "Brak wpisów",
                "Dodaj wpis lub zmień wyszukiwaną frazę.",
            ));
        }
        let mut head = table_header(t);
        let mut columns = vec![(Column::Name, "Nazwa", 0.)];
        if dir == Directory::Catalog {
            columns.extend([
                (Column::Unit, "J.m.", 62.),
                (Column::Tax, "VAT", 67.),
                (Column::Price, "Netto", 88.),
            ]);
        }
        for (i, (col, label, width)) in columns.into_iter().enumerate() {
            let mark = if self.list.sort != col {
                ""
            } else if self.list.ascending {
                " ↑"
            } else {
                " ↓"
            };
            let cell = if i == 0 {
                div().flex().flex_1().min_w_0()
            } else {
                div().flex().w(px(width)).flex_none()
            };
            head = head.child(
                cell.child(
                    Button::new(("col", i))
                        .label(format!("{label}{mark}"))
                        .ghost()
                        .px_1()
                        .when(self.list.sort == col, |b| b.text_color(t.ring))
                        .tab_stop(true)
                        .small()
                        .on_click(cx.listener(move |v, _, _, cx| {
                            v.list.ascending = v.list.sort != col || !v.list.ascending;
                            v.list.sort = col;
                            v.search(dir, cx);
                        })),
                ),
            );
        }
        if dir == Directory::Customers {
            head = head.child(div().flex_1().child("Kontakt"));
        }
        head = head.child(div().w(px(171.)).text_right().child("Działania"));
        let mut table = card(t).child(head);
        for (index, (id, entry)) in page_rows(self.list.rows.iter(), self.list.page) {
            let id = *id;
            let name = div().flex_1().min_w_0().child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(entry.name().to_owned()),
            );
            let row = match entry {
                Entry::Customer(c) => table_row(t)
                    .child(name.child(caption(t).child(if c.tax_id.is_empty() {
                        "Brak NIP".into()
                    } else {
                        format!("NIP {}", c.tax_id)
                    })))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(c.email.clone())
                            .child(caption(t).child(c.phone.clone())),
                    )
                    .child(
                        tool(("details", index), Glyph::ArrowUpRight, "Dane i dokumenty").on_click(
                            cx.listener(move |v, _, _, cx| v.customer_details(id, 0, cx)),
                        ),
                    ),
                Entry::Item(i) => table_row(t)
                    .child(name.child(caption(t).child(if i.kind == "service" {
                        "Usługa"
                    } else {
                        "Produkt"
                    })))
                    .child(div().w(px(62.)).child(i.unit.clone()))
                    .child(div().w(px(67.)).child(i.tax_label.clone()))
                    .child(
                        div()
                            .w(px(88.))
                            .child(directories::display_price(i.price_grosz)),
                    )
                    .child(
                        tool(("copy-item", index), Glyph::Copy, "Duplikuj pozycję").on_click(
                            cx.listener(move |v, _, w, cx| v.edit_entry(id, true, w, cx)),
                        ),
                    ),
            };
            table = table.child(
                row.child(
                    button(("edit", index), "Edytuj", false)
                        .small()
                        .on_click(cx.listener(move |v, _, w, cx| v.edit_entry(id, false, w, cx))),
                )
                .child(
                    destructive(("delete", index), "Usuń")
                        .small()
                        .on_click(cx.listener(move |this, _, w, cx| {
                            let Some((_, entry)) = this.list.rows.iter().find(|r| r.0 == id) else {
                                return;
                            };
                            this.ask(
                                format!("Usunąć wpis „{}” z kartoteki?", entry.name()),
                                w,
                                cx,
                                move |this, w, cx| {
                                    this.operation(
                                        w,
                                        cx,
                                        move |db| directories::remove(db, dir, id),
                                        move |v, (), _, cx| {
                                            v.error = false;
                                            v.notice = "Usunięto wpis.".into();
                                            v.search(dir, cx);
                                        },
                                    )
                                },
                            );
                        })),
                ),
            );
        }
        panel = panel.child(table);
        if self.list.rows.len() > PAGE_SIZE {
            panel = panel.child(pagination(
                self.list.rows.len(),
                self.list.page,
                |v, page, _| {
                    v.list.page = page;
                    v.page_scroll.set_offset(Point::default());
                },
                cx,
            ));
        }
        panel
    }
}

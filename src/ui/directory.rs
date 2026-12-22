use super::*;
use dualzone_garage_lib::services::directories::{self, Directory, Entry};
use gpui_kit::component::input::InputState;

pub(super) struct DirectoryList {
    query: Entity<InputState>,
    page: usize,
    rows: Vec<(i64, Entry)>,
}

impl DirectoryList {
    #[cfg(test)]
    pub(super) fn exercise_search(&self, w: &mut Window, cx: &mut App) {
        exercise_input!(self.query, w, cx);
    }
    pub fn new(w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        use gpui_kit::component::input::InputEvent;
        let query = cx.new(|cx| InputState::new(w, cx).placeholder("Wyszukaj w kartotece"));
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
        w.blur(cx);
        self.page_scroll = ScrollHandle::new();
        self.invalidate_query();
        self.notice.clear();
        self.error = false;
        if self.form.page.parent() != page.parent() {
            self.list = DirectoryList::new(w, cx);
        }
        self.form = Form::new(page, &self.saved, w, cx);
        self.change_document_page(page, w, cx);
        if let Some(dir) = page.directory() {
            self.search(dir, cx)
        }
    }
    fn search(&mut self, dir: Directory, cx: &mut Context<Self>) {
        self.list.rows.clear();
        self.list.page = 0;
        self.page_scroll.set_offset(Point::default());
        let query = self.list.query.read(cx).value().to_string();
        self.query(
            cx,
            move |db| directories::list(db, dir, &query),
            |v, rows| v.list.rows = rows,
        );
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
        let mut table = card(t).child(
            table_header(t)
                .justify_between()
                .child(if editor == Page::CustomerEditor {
                    "Kontrahent"
                } else {
                    "Usługa lub produkt"
                })
                .child("Działania"),
        );
        for (index, (id, entry)) in page_rows(self.list.rows.iter(), self.list.page) {
            let id = *id;
            let detail = match entry {
                Entry::Customer(v) => [v.tax_id.as_str(), &v.address, &v.email, &v.phone]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join("   •   "),
                Entry::Item(v) => format!(
                    "{}   •   {} / {}   •   {}",
                    if v.kind == "service" {
                        "Usługa"
                    } else {
                        "Produkt"
                    },
                    directories::display_price(v.price_grosz),
                    v.unit,
                    v.tax_label
                ),
            };
            table = table.child(
                table_row(t)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(entry.name().to_owned()),
                            )
                            .child(caption(t).child(detail)),
                    )
                    .child(
                        button(("edit", index), "Edytuj", false).on_click(cx.listener(
                            move |this, _, w, cx| {
                                if let Some((_, entry)) = this.list.rows.iter().find(|r| r.0 == id)
                                {
                                    this.page_scroll = ScrollHandle::new();
                                    this.form = Form::edit(id, entry, w, cx);
                                    this.invalidate_query();
                                    this.notice.clear();
                                    cx.notify();
                                }
                            },
                        )),
                    )
                    .child(destructive(("delete", index), "Usuń").on_click(cx.listener(
                        move |this, _, w, cx| {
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
                        },
                    ))),
            );
        }
        panel = panel.child(table);
        if self.list.rows.len() > PAGE_SIZE {
            panel = panel.child(pagination(
                self.list.rows.len(),
                self.list.page,
                |v, page| {
                    v.list.page = page;
                    v.page_scroll.set_offset(Point::default());
                },
                cx,
            ));
        }
        panel
    }
}

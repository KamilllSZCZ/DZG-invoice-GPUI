use super::*;
use dualzone_garage_lib::services::directories::{self, Directory, Entry};
use gpui_kit::component::input::{Input, InputState};

pub(super) struct DirectoryList {
    query: Entity<InputState>,
    rows: Vec<(i64, Entry)>,
}

impl DirectoryList {
    #[cfg(test)]
    pub(super) fn exercise_search(&self, w: &mut Window, cx: &mut App) {
        exercise_input!(self.query, w, cx);
    }
    pub fn new(w: &mut Window, cx: &mut App) -> Self {
        Self {
            query: cx.new(|cx| InputState::new(w, cx).placeholder("Wyszukaj w kartotece")),
            rows: vec![],
        }
    }
}
impl Workspace {
    pub(super) fn navigate(&mut self, page: Page, w: &mut Window, cx: &mut Context<Self>) {
        if self.dialog_open {
            return;
        }
        w.blur(cx);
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
                .child(div().flex_1().min_w_0().child(Input::new(&self.list.query)))
                .child(button("search", "Szukaj", false).on_click(cx.listener(
                    move |this, _, _, cx| {
                        this.notice.clear();
                        this.search(dir, cx);
                        cx.notify();
                    },
                )))
                .child(
                    button("add", label, true).on_click(cx.listener(move |this, _, w, cx| {
                        this.navigate(editor, w, cx);
                        cx.notify();
                    })),
                ),
        );
        if self.loading {
            return panel.child("Wczytywanie kartoteki…");
        }
        if self.list.rows.is_empty() {
            panel = panel.child("Brak wpisów do wyświetlenia.");
        }
        for (index, (id, entry)) in self.list.rows.iter().enumerate() {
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
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .flex_none()
                    .gap_2()
                    .py_3()
                    .border_t_1()
                    .border_color(rgb(0x656571))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(entry.name().to_owned()),
                            )
                            .child(div().text_xs().child(detail)),
                    )
                    .child(
                        button(("edit", index), "Edytuj", false).on_click(cx.listener(
                            move |this, _, w, cx| {
                                if let Some((_, entry)) = this.list.rows.iter().find(|r| r.0 == id)
                                {
                                    this.form = Form::edit(id, entry, w, cx);
                                    this.invalidate_query();
                                    this.notice.clear();
                                    cx.notify();
                                }
                            },
                        )),
                    )
                    .child(
                        button(("delete", index), "Usuń", false).on_click(cx.listener(
                            move |this, _, w, cx| {
                                let Some((_, entry)) = this.list.rows.iter().find(|r| r.0 == id)
                                else {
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
                        )),
                    ),
            );
        }
        panel
    }
}

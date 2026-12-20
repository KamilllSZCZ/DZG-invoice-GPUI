mod dashboard;
mod directory;
mod editor;
mod history;
use crate::{
    files::{self, FileAction},
    form::{Form, MENU, Page, choices},
};
use dualzone_garage_lib::{
    db::DatabaseState,
    errors::AppError,
    models::settings::*,
    services::{backup, numbering, settings},
};
use gpui_kit::{
    component::{Theme, ThemeMode},
    prelude::*,
    *,
};
use std::sync::Arc;

pub fn apply_theme(p: &AppPreferences, cx: &mut App) {
    match p.theme.as_deref() {
        Some("system") => Theme::sync_system_appearance(None, cx),
        Some("light") => Theme::change(ThemeMode::Light, None, cx),
        _ => Theme::change(ThemeMode::Dark, None, cx),
    }
    // A native Windows message loop can re-enter GPUI during an input dispatch.
    Theme::update(cx, |theme| {
        theme.cursor_blink = gpui_kit::base::input::CursorBlink::steady()
    });
}

pub struct Workspace {
    editor: Option<editor::Editor>,
    history: history::History,
    list: directory::DirectoryList,
    db: Arc<DatabaseState>,
    dialog_open: bool,
    saved: AppSettings,
    form: Form,
    logo: Option<Arc<Image>>,
    notice: String,
    error: bool,
    preview: String,
}

fn button(id: impl Into<ElementId>, label: &'static str, active: bool) -> Stateful<Div> {
    div()
        .id(id)
        .flex_none()
        .px_3()
        .py_2()
        .rounded_md()
        .cursor_pointer()
        .bg(rgb(if active { 0xff6f00 } else { 0x30313a }))
        .text_color(rgb(if active { 0x171719 } else { 0xf6f6f7 }))
        .hover(move |d| d.bg(rgb(if active { 0xff8a30 } else { 0x53415b })))
        .child(label)
}
fn error_text(e: AppError) -> String {
    e.field_errors
        .as_ref()
        .and_then(|v| v.as_object())
        .and_then(|m| m.values().find_map(|s| s.as_str()))
        .map(str::to_owned)
        .unwrap_or(e.message)
}

impl Workspace {
    pub fn new(
        db: DatabaseState,
        saved: AppSettings,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = cx.weak_entity();
        w.on_window_should_close(cx, move |w, cx| {
            let Some(view) = view.upgrade() else {
                return true;
            };
            view.update(cx, |v, cx| {
                if v.dialog_open {
                    return false;
                }
                if v.can_leave(cx) {
                    return true;
                }
                v.confirm_discard(w, cx, |_, w, _| w.remove_window());
                false
            })
        });
        let form = Form::new(Page::Home, &saved, w, cx);
        let mut result = Self {
            editor: None,
            history: history::History::new(w, cx),
            list: directory::DirectoryList::new(w, cx),
            db: Arc::new(db),
            dialog_open: false,
            saved,
            form,
            logo: None,
            notice: String::new(),
            error: false,
            preview: String::new(),
        };
        result.refresh_assets();
        result.load_documents(cx);
        result
    }
    fn can_leave(&self, cx: &App) -> bool {
        !self.form.dirty(cx) && !self.editor.as_ref().is_some_and(|e| e.dirty(cx))
    }

    // Never pump a Win32 modal loop inside a GPUI event callback.
    fn dialog<T: Send + 'static>(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce() -> T + Send + 'static,
        finish: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.dialog_open {
            return;
        }
        self.dialog_open = true;
        w.blur(cx);
        cx.notify();
        let task = cx.background_spawn(async move { work() });
        cx.spawn_in(w, async move |view, cx| {
            let result = task.await;
            let _ = cx.update(|w, cx| {
                if let Some(view) = view.upgrade() {
                    view.update(cx, |v, cx| {
                        v.dialog_open = false;
                        finish(v, result, w, cx);
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    fn ask(
        &mut self,
        question: String,
        w: &mut Window,
        cx: &mut Context<Self>,
        yes: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.dialog(
            w,
            cx,
            move || files::confirm(&question),
            move |v, confirmed, w, cx| {
                if confirmed {
                    yes(v, w, cx)
                }
            },
        );
    }

    fn confirm_discard(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
        yes: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        if self.dialog_open {
            return;
        }
        if self.can_leave(cx) {
            yes(self, w, cx);
            cx.notify();
        } else {
            self.ask("Odrzucić niezapisane zmiany formularza?".into(), w, cx, yes);
        }
    }
    fn fail(&mut self, e: AppError) {
        self.notice = error_text(e);
        self.error = true;
    }
    fn refresh_assets(&mut self) {
        self.logo = None;
        match files::logo(&self.db) {
            Ok(logo) => self.logo = logo,
            Err(e) => self.fail(e),
        }
        self.preview = match numbering::preview_next_number(&self.db, DocumentTypeKey::invoice()) {
            Ok(n) => format!(
                "Następny numer według zapisanych ustawień     {}",
                n.formatted_number
            ),
            Err(e) => error_text(e),
        };
    }
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        self.notice.clear();
        self.error = false;
        cx.notify();
    }
    fn reload(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Result<(), AppError> {
        self.saved = settings::get_settings(&self.db)?;
        self.form = Form::new(self.form.page, &self.saved, w, cx);
        apply_theme(&self.saved.preferences, cx);
        self.refresh_assets();
        Ok(())
    }
    fn file_button(
        &self,
        id: &'static str,
        label: &'static str,
        action: FileAction,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        button(id, label, false).on_click(cx.listener(move |this, _, w, cx| {
            let db = this.db.clone();
            this.dialog(
                w,
                cx,
                move || action.run(&db),
                move |this, result, w, cx| match result {
                    Ok(Some(message)) => {
                        this.notice = message;
                        this.error = false;
                        if matches!(action, FileAction::Restore) {
                            if let Err(e) = this.reload(w, cx) {
                                this.fail(e)
                            }
                        } else if matches!(action, FileAction::AddLogo | FileAction::RemoveLogo) {
                            this.refresh_assets()
                        }
                    }
                    Ok(None) => (),
                    Err(e) => this.fail(e),
                },
            );
        }))
    }
    fn sample(&self, cx: &App) -> Div {
        let values = self.form.draft(cx).unwrap_or_default();
        let visible = |key: &str| values[key].as_bool().unwrap_or(true);
        let modern = values["template"] == "modern";
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_5()
            .rounded_lg()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x252631))
            .border_t_4()
            .border_color(rgb(if modern { 0xff6f00 } else { 0x353544 }))
            .child(div().text_xs().child("WZÓR   /   DANE PRZYKŁADOWE"))
            .child(div().text_xl().child("Faktura   WZÓR/1"));
        if visible("show_logo") {
            if let Some(logo) = &self.logo {
                panel = panel.child(
                    img(logo.clone())
                        .w_24()
                        .h_12()
                        .object_fit(ObjectFit::Contain),
                );
            }
        }
        panel = panel.child("Przykładowy sprzedawca");
        for (key, label) in [
            ("show_address", "ul. Przykładowa 1"),
            ("show_email", "biuro@example.test"),
            ("show_phone", "Telefon przykładowy"),
            ("show_website", "www.example.test"),
            ("show_bank_account", "Rachunek przykładowy"),
        ] {
            if visible(key) {
                panel = panel.child(label);
            }
        }
        panel.child(values["footer"].as_str().unwrap_or_default().to_owned())
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = Theme::global(cx).is_dark();
        if self.dialog_open {
            return div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgb(if dark { 0x191a20 } else { 0xeff0f4 }))
                .text_color(rgb(if dark { 0xffffff } else { 0x202027 }))
                .child("Oczekiwanie na zakończenie operacji…");
        }
        let compact = self.saved.preferences.density.as_deref() == Some("compact");
        let page = self.form.page;
        let mut nav = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(235.))
            .id("nav-scroll")
            .overflow_y_scroll()
            .bg(rgb(0x191a20))
            .text_color(rgb(0xffffff))
            .p_5()
            .gap_2()
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .child("Dual Zone ")
                    .child(div().text_color(rgb(0xff6f00)).child("Garage")),
            )
            .child(
                div()
                    .mt_8()
                    .mb_2()
                    .text_xs()
                    .text_color(rgb(0xb9b8c5))
                    .child("OBSZAR ROBOCZY"),
            );
        let mut title = "";
        for (i, (dest, label)) in MENU.into_iter().enumerate() {
            if dest == Page::Company {
                nav = nav.child(
                    div()
                        .mt_3()
                        .text_xs()
                        .text_color(rgb(0xb9b8c5))
                        .child("USTAWIENIA"),
                );
            }
            if dest == page.parent() {
                title = label;
            }
            nav = nav.child(button(("nav", i), label, dest == page.parent()).on_click(
                cx.listener(move |this, _, w, cx| {
                    if dest != this.form.page || matches!(dest, Page::Invoice | Page::History) {
                        this.confirm_discard(w, cx, move |v, w, cx| v.navigate(dest, w, cx));
                    }
                }),
            ));
        }
        nav = nav
            .child(div().flex_1())
            .child(div().text_xs().text_color(rgb(0xb9b8c5)).child(format!(
                "Wersja {}    •    Lokalnie",
                env!("CARGO_PKG_VERSION")
            )));
        let mut panel = div()
            .id(("section", page as usize))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .gap(px(if compact { 8. } else { 16. }))
            .p_5()
            .rounded_lg()
            .bg(rgb(if dark { 0x202127 } else { 0xffffff }));
        if page == Page::Home {
            panel = self.dashboard(panel, cx);
        }
        if matches!(page, Page::Home | Page::History) {
            panel = self.records(panel, cx);
        }
        if page == Page::Invoice {
            panel = self.invoice_panel(panel, cx);
        }
        if let Some(dir) = page.directory() {
            panel = self.directory_panel(dir, panel, cx);
        }
        if page == Page::Company {
            let mut row = div().flex().gap_3().items_center();
            if let Some(logo) = &self.logo {
                row = row
                    .child(
                        img(logo.clone())
                            .w_24()
                            .h_12()
                            .object_fit(ObjectFit::Contain),
                    )
                    .child(self.file_button("remove", "Usuń logo", FileAction::RemoveLogo, cx));
            }
            panel = panel.child(row.child(self.file_button(
                "logo",
                "Wybierz logo",
                FileAction::AddLogo,
                cx,
            )));
        }
        if page == Page::Series {
            panel = panel
                .child("Dostępne pola wzoru    {prefix}    {counter}    {month}    {year}")
                .child(self.preview.clone());
        }
        for (i, &(key, label)) in page.fields().iter().enumerate() {
            let mut row = div()
                .flex()
                .flex_none()
                .items_center()
                .gap_2()
                .child(div().w(px(175.)).flex_none().child(label));
            if let Some(input) = self.form.input(i) {
                row = row.child(div().flex_1().min_w_0().child(input));
            } else {
                let current = self.form.raw(i, cx);
                for (j, &(value, caption)) in choices(key).iter().enumerate() {
                    row = row.child(
                        button(
                            ("choice", 10 * i + j),
                            caption,
                            current == value || (current.is_empty() && j == 0 && key != "kind"),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.form.choose(i, value);
                            this.notice.clear();
                            cx.notify();
                        })),
                    );
                }
            }
            panel = panel.child(row);
        }
        if page == Page::Appearance {
            panel = panel.child(self.sample(cx));
        }
        if page == Page::Backup {
            let loc = backup::get_data_location(&self.db);
            panel = panel
                .child("Lokalna baza SQLite")
                .child(loc.database_path.display().to_string())
                .child(div().flex().gap_2().child(self.file_button(
                    "folder",
                    "Otwórz folder",
                    FileAction::OpenFolder,
                    cx,
                )))
                .child(div().mt_5().child(
                    "Kopia ZIP obejmuje bazę i pliki firmy. Przechowuj ją w bezpiecznym miejscu.",
                ))
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(self.file_button("export", "Utwórz kopię", FileAction::Export, cx))
                        .child(self.file_button(
                            "restore",
                            "Przywróć z kopii",
                            FileAction::Restore,
                            cx,
                        )),
                );
        }
        let active_editor = self.editor.as_ref().filter(|ed| !ed.picking());
        let mut feedback = div().flex().flex_col().flex_1().min_w_0().gap_1();
        if let Some(editor) = active_editor {
            feedback = feedback.child(editor.summary(cx));
        }
        if !self.notice.is_empty() {
            feedback = feedback.child(
                div()
                    .text_color(rgb(match (self.error, dark) {
                        (true, true) => 0xff9088,
                        (true, false) => 0xa61717,
                        (false, true) => 0x9fe5ba,
                        _ => 0x126334,
                    }))
                    .child(self.notice.clone()),
            );
        }
        let mut bottom = div()
            .flex()
            .flex_none()
            .gap_3()
            .items_center()
            .child(feedback);
        if active_editor.is_some() {
            bottom = self.invoice_actions(bottom, cx);
        }
        if !matches!(
            page,
            Page::Backup | Page::Home | Page::Invoice | Page::History
        ) && page.directory().is_none()
        {
            bottom = bottom
                .child(
                    button(
                        "cancel",
                        if page != page.parent() {
                            "Wróć do listy"
                        } else {
                            "Cofnij zmiany"
                        },
                        false,
                    )
                    .on_click(cx.listener(|this, _, w, cx| {
                        this.confirm_discard(w, cx, |v, w, cx| {
                            v.navigate(v.form.page.parent(), w, cx)
                        });
                    })),
                )
                .child(button("save", "Zapisz zmiany", true).on_click(cx.listener(
                    |this, _, w, cx| {
                        this.error = false;
                        this.notice = "Zapisano zmiany.".into();
                        if let Err(e) = this.form.save(&this.db, cx).and_then(|_| {
                            let parent = this.form.page.parent();
                            if parent.directory().is_some() {
                                this.navigate(parent, w, cx);
                                if !this.error {
                                    this.notice = "Zapisano wpis.".into();
                                }
                                Ok(())
                            } else {
                                this.reload(w, cx)
                            }
                        }) {
                            this.fail(e)
                        }
                        cx.notify();
                    },
                )));
        }
        div()
            .size_full()
            .flex()
            .text_sm()
            .bg(rgb(if dark { 0x131419 } else { 0xeff0f4 }))
            .text_color(rgb(if dark { 0xf3f3f5 } else { 0x202027 }))
            .child(nav)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .p_6()
                    .gap_4()
                    .child(
                        div()
                            .text_2xl()
                            .font_weight(FontWeight::SEMIBOLD)
                            .border_l_4()
                            .border_color(rgb(0x9c27b0))
                            .pl_3()
                            .child(if self.editor.as_ref().is_some_and(|v| v.id.is_some()) {
                                "Edycja szkicu"
                            } else {
                                title
                            }),
                    )
                    .child(panel)
                    .child(bottom),
            )
    }
}
#[cfg(test)]
pub static RENDERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
#[cfg(test)]
pub fn smoke_test(view: Entity<Workspace>, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |w, cx| {
        for page in MENU
            .iter()
            .map(|(p, _)| *p)
            .chain([Page::CustomerEditor, Page::ItemEditor])
        {
            view.update(cx, |v, cx| {
                v.navigate(page, w, cx);
                assert!(!v.error, "{}", v.notice);
                assert!(!v.form.dirty(cx));
                cx.notify();
            });
            w.refresh();
            w.draw(cx).clear(cx);
            eprintln!("Rendered page {}", page as usize);
        }
        history::exercise_documents(&view, w, cx);
        editor::exercise_focused_dialog(&view, w, cx);
    });
}

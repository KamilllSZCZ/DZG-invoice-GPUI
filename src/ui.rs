mod dashboard;
mod directory;
mod editor;
mod history;
use crate::{
    diagnostics,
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

pub struct Assets {
    logo: Result<Option<Arc<Image>>, AppError>,
    preview: Result<String, AppError>,
}

impl Assets {
    pub fn load(db: &DatabaseState) -> Self {
        Self {
            logo: files::logo(db),
            preview: Self::number(db),
        }
    }
    fn number(db: &DatabaseState) -> Result<String, AppError> {
        numbering::preview_next_number(db, DocumentTypeKey::invoice()).map(|n| {
            format!(
                "Następny numer według zapisanych ustawień     {}",
                n.formatted_number
            )
        })
    }
}

pub struct Workspace {
    editor: Option<editor::Editor>,
    history: history::History,
    list: directory::DirectoryList,
    db: Arc<DatabaseState>,
    dialog_open: bool,
    query_id: u64,
    loading: bool,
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

impl Workspace {
    pub fn new(
        db: DatabaseState,
        saved: AppSettings,
        assets: Assets,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let view = cx.weak_entity();
        w.on_window_should_close(cx, move |w, cx| {
            let Some(view) = view.upgrade() else {
                return true;
            };
            view.update(cx, |v, cx| v.request_close(w, cx))
        });
        let form = Form::new(Page::Home, &saved, w, cx);
        let mut result = Self {
            editor: None,
            history: history::History::new(w, cx),
            list: directory::DirectoryList::new(w, cx),
            db: Arc::new(db),
            dialog_open: false,
            query_id: 0,
            loading: false,
            saved,
            form,
            logo: None,
            notice: String::new(),
            error: false,
            preview: String::new(),
        };
        result.apply_assets(assets, cx);
        result.load_documents(cx);
        result
    }
    fn request_close(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.dialog_open {
            return false;
        }
        if self.can_leave(cx) {
            return true;
        }
        self.confirm_discard(w, cx, |_, w, _| w.remove_window());
        false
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
        let focus = w.focused(cx);
        w.blur(cx);
        cx.notify();
        let task = cx.background_spawn(async move { work() });
        cx.spawn_in(w, async move |view, cx| {
            let result = task.await;
            let _ = cx.update(|w, cx| {
                if let Some(view) = view.upgrade() {
                    view.update(cx, |v, cx| {
                        v.dialog_open = false;
                        if let Some(handle) = focus {
                            w.focus(&handle, cx);
                        }
                        finish(v, result, w, cx);
                        cx.notify();
                    });
                }
            });
        })
        .detach();
    }

    // Writes and expensive previews are exclusive. Capture form data before dispatch.
    fn operation<T: Send + 'static>(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&DatabaseState) -> Result<T, AppError> + Send + 'static,
        finish: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let db = self.db.clone();
        self.dialog(
            w,
            cx,
            move || work(&db),
            move |v, result, w, cx| match result {
                Ok(value) => finish(v, value, w, cx),
                Err(error) => v.fail(error, cx),
            },
        );
    }

    fn invalidate_query(&mut self) {
        self.query_id = self.query_id.wrapping_add(1);
        self.loading = false;
    }

    // Only the most recent read for the current page can update its list.
    fn query<T: Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        work: impl FnOnce(&DatabaseState) -> Result<T, AppError> + Send + 'static,
        finish: impl FnOnce(&mut Self, T) + 'static,
    ) {
        self.invalidate_query();
        self.loading = true;
        let id = self.query_id;
        let db = self.db.clone();
        let task = cx.background_spawn(async move { work(&db) });
        cx.spawn(async move |view, cx| {
            let result = task.await;
            let _ = view.update(cx, |v, cx| {
                if id != v.query_id {
                    return;
                }
                v.loading = false;
                match result {
                    Ok(value) => finish(v, value),
                    Err(error) => v.fail(error, cx),
                }
                cx.notify();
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
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        self.notice.clear();
        self.error = false;
        cx.notify();
    }

    fn fail(&mut self, e: AppError, cx: &mut Context<Self>) {
        let profile = self.db.profile_dir().to_owned();
        let event = diagnostics::category(&e);
        cx.background_spawn(async move { diagnostics::record(&profile, event) })
            .detach();
        self.notice = e.user_message().to_owned();
        self.error = true;
        cx.notify();
    }

    fn apply_assets(&mut self, assets: Assets, cx: &mut Context<Self>) {
        self.logo = match assets.logo {
            Ok(logo) => logo,
            Err(e) => {
                self.fail(e, cx);
                None
            }
        };
        self.apply_number(assets.preview, cx);
    }

    fn apply_number(&mut self, preview: Result<String, AppError>, cx: &mut Context<Self>) {
        self.preview = match preview {
            Ok(value) => value,
            Err(e) => {
                let message = e.user_message().to_owned();
                self.fail(e, cx);
                message
            }
        };
    }

    fn reload(
        &mut self,
        saved: AppSettings,
        assets: Assets,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.saved = saved;
        self.form = Form::new(self.form.page, &self.saved, w, cx);
        apply_theme(&self.saved.preferences, cx);
        self.apply_assets(assets, cx);
    }

    fn save_form(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let save = match self.form.prepare_save(cx) {
            Ok(save) => save,
            Err(e) => return self.fail(e, cx),
        };
        let parent = self.form.page.parent();
        self.operation(
            w,
            cx,
            move |db| {
                save(db)?;
                if parent.directory().is_some() {
                    return Ok(None);
                }
                Ok(Some((settings::get_settings(db)?, Assets::load(db))))
            },
            move |v, result, w, cx| {
                v.error = false;
                if let Some((saved, assets)) = result {
                    v.notice = "Zapisano zmiany.".into();
                    v.reload(saved, assets, w, cx);
                } else {
                    v.navigate(parent, w, cx);
                    v.notice = "Zapisano wpis.".into();
                }
            },
        );
    }
    fn file_button(
        &self,
        id: &'static str,
        label: &'static str,
        action: FileAction,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        button(id, label, false).on_click(cx.listener(move |this, _, w, cx| {
            this.operation(
                w,
                cx,
                move |db| {
                    let message = action.run(db)?;
                    let saved = if message.is_some() && matches!(action, FileAction::Restore) {
                        Some(settings::get_settings(db)?)
                    } else {
                        None
                    };
                    let assets = (message.is_some()
                        && matches!(
                            action,
                            FileAction::Restore | FileAction::AddLogo | FileAction::RemoveLogo
                        ))
                    .then(|| Assets::load(db));
                    Ok((message, saved, assets))
                },
                |v, (message, saved, assets), w, cx| {
                    if let Some(message) = message {
                        v.notice = message;
                        v.error = false;
                        if let Some(assets) = assets {
                            if let Some(saved) = saved {
                                v.history = history::History::new(w, cx);
                                v.reload(saved, assets, w, cx);
                            } else {
                                v.apply_assets(assets, cx);
                            }
                        }
                    }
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
        if visible("show_logo")
            && let Some(logo) = &self.logo
        {
            panel = panel.child(
                img(logo.clone())
                    .w_24()
                    .h_12()
                    .object_fit(ObjectFit::Contain),
            );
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
                            if this.form.page != page || this.dialog_open {
                                return;
                            }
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
                        this.save_form(w, cx);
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
fn step_when_ready(
    view: Entity<Workspace>,
    window: &Window,
    step: usize,
    start: std::time::Instant,
) {
    window.on_next_frame(move |w, cx| {
        assert!(start.elapsed().as_secs() < 30, "Timeout at step {step}");
        let v = view.read(cx);
        if v.loading || v.dialog_open {
            step_when_ready(view, w, step, start);
            return;
        }
        assert!(!v.error, "Step {step}: {}", v.notice);
        w.refresh();
        w.draw(cx).clear(cx);
        if step == 7 {
            editor::exercise_focused_dialog(&view, w, cx);
        } else {
            history::exercise_documents(&view, w, cx, step);
            step_when_ready(view, w, step + 1, start);
        }
    });
}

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
                v.form.exercise_fields(w, cx);
                if page.directory().is_some() {
                    v.list.exercise_search(w, cx);
                }
                cx.notify();
            });
            w.refresh();
            w.draw(cx).clear(cx);
            eprintln!("Rendered page {}", page as usize);
        }
        view.update(cx, |v, cx| {
            v.query(
                cx,
                |_| Ok(()),
                |_, ()| panic!("stale query updated a later page"),
            );
            for _ in 0..10 {
                for page in [Page::History, Page::Customers, Page::Catalog, Page::Home] {
                    v.navigate(page, w, cx);
                }
            }
        });
        step_when_ready(view, w, 0, std::time::Instant::now());
    });
}

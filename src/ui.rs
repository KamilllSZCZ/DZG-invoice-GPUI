pub(crate) mod controls;
mod dashboard;
mod design;
mod setup;
mod shell;
mod shortcuts;
mod view;
use controls::*;
pub use design::apply_theme;
use design::*;
use dualzone_garage_lib::services::view::{Preferences as ViewPreferences, SetupStep};
use gpui_kit::{
    assets::IconName as Glyph,
    component::{
        TitleBar, WindowExt,
        button::{Button, ButtonVariants},
    },
};
pub(crate) use view::window_bounds;
mod autosave;
mod backups;
mod directory;
mod editor;
mod history;
#[cfg(test)]
mod performance;
mod preferences;
use crate::{
    diagnostics,
    files::{self, FileAction},
    form::{Form, MENU, Page, choices},
};
use dualzone_garage_lib::{
    db::DatabaseState,
    errors::AppError,
    models::settings::*,
    services::{backup, directories::Entry, numbering, register, settings},
};
use gpui_kit::{
    component::{Theme, ThemeMode},
    prelude::*,
    *,
};
use std::sync::Arc;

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
        numbering::preview_next_number(db, DocumentTypeKey::invoice()).map(|n| n.formatted_number)
    }
}

pub struct Workspace {
    editor: Option<editor::Editor>,
    history: history::History,
    period: register::Period,
    overview: register::Overview,
    buyers: Vec<(i64, Entry)>,
    series_preview: String,
    last_export: Option<String>,
    backups: backups::BackupView,
    list: directory::DirectoryList,
    db: Arc<DatabaseState>,
    dialog_open: bool,
    progress: &'static str,
    query_id: u64,
    loading: bool,
    saved: AppSettings,
    form: Form,
    logo: Option<Arc<Image>>,
    notice: String,
    toast_timer: Option<Task<()>>,
    error: bool,
    preview: String,
    mark: Arc<Image>,
    collapsed: bool,
    preferences: ViewPreferences,
    positions: std::collections::HashMap<Page, (usize, Point<Pixels>)>,
    show_font_license: bool,
    page_scroll: ScrollHandle,
}

impl Workspace {
    pub fn new(
        db: DatabaseState,
        saved: AppSettings,
        assets: Assets,
        recovered: Option<i64>,
        preferences: ViewPreferences,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        cx.observe_window_appearance(w, |v, _, cx| {
            if v.saved.preferences.theme.as_deref() == Some("system") {
                apply_theme(&v.saved.preferences, cx);
                cx.notify()
            }
        })
        .detach();
        Self::install_shortcuts(w, cx);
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
            period: register::Period::default(),
            overview: register::Overview::default(),
            buyers: Vec::new(),
            series_preview: String::new(),
            last_export: None,
            backups: Default::default(),
            list: directory::DirectoryList::new(w, cx),
            db: Arc::new(db),
            dialog_open: false,
            progress: "Trwa operacja…",
            query_id: 0,
            loading: false,
            saved,
            form,
            logo: None,
            notice: String::new(),
            toast_timer: None,
            error: false,
            preview: String::new(),
            mark: Arc::new(Image::from_bytes(
                ImageFormat::Svg,
                include_bytes!("../installer/garage.svg").to_vec(),
            )),
            collapsed: preferences.collapsed,
            preferences,
            positions: Default::default(),
            show_font_license: false,
            page_scroll: ScrollHandle::new(),
        };
        result.apply_assets(assets, cx);
        if let Some(id) = recovered {
            result.notice =
                format!("Odzyskano niezapisane zmiany jako szkic #{id}. Otwórz Wersje robocze.");
        }
        if let Some(step) = result.preferences.setup {
            result.show_setup(step, w, cx);
        } else {
            result.load_dashboard(cx);
        }
        result.start_backup_timer(cx);
        result
    }
    fn request_close(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.dialog_open {
            return false;
        }
        if w.has_active_dialog(cx) {
            w.close_dialog(cx);
            return false;
        }
        self.confirm_discard(w, cx, Self::save_and_close);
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
                        v.progress = "Trwa operacja…";
                        if let Some(handle) = focus {
                            w.focus(&handle, cx);
                        }
                        finish(v, result, w, cx);
                        if !v.error && !v.notice.is_empty() {
                            let message = v.notice.clone();
                            v.toast_timer = Some(cx.spawn(async move |view, cx| {
                                cx.background_executor()
                                    .timer(std::time::Duration::from_secs(6))
                                    .await;
                                let _ = view.update(cx, |v, cx| {
                                    if !v.error && v.notice == message {
                                        v.changed(cx)
                                    }
                                });
                            }));
                        }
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
                Err(error) => {
                    if v.editor.is_some() {
                        v.schedule_autosave(cx);
                    }
                    v.fail(error, cx)
                }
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
            self.leave_editor(w, cx, yes);
        } else {
            let msg = if self.editor.is_some() {
                "Odrzucić zmiany od ostatniego ręcznego zapisu i usunąć kopię awaryjną?"
            } else {
                "Odrzucić niezapisane zmiany formularza?"
            };
            self.ask(msg.into(), w, cx, move |v, w, cx| {
                v.leave_editor(w, cx, yes)
            });
        }
    }
    pub fn changed(&mut self, cx: &mut Context<Self>) {
        self.notice.clear();
        self.error = false;
        if self.editor.is_some() && !self.dialog_open {
            self.schedule_autosave(cx);
        }
        if self.form.page == Page::Series {
            self.refresh_series(cx);
        }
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
        if self.form.page == Page::Series {
            self.refresh_series(cx);
        }
    }

    fn save_form(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.form.page == Page::Series {
            return self.confirm_series(w, cx);
        }
        if self.similar_customer(cx).is_some() {
            return self.ask("W kartotece jest już kontrahent o podobnej nazwie lub tym samym NIP. Zapisać mimo to?".into(),w,cx,Self::persist_form);
        }
        self.persist_form(w, cx);
    }
    fn persist_form(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let save = match self.form.prepare_save(cx) {
            Ok(save) => save,
            Err(e) => return self.fail(e, cx),
        };
        let parent = self.form.page.parent();
        self.progress = "Zapisywanie zmian…";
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
                    if let Some(step) = v.preferences.setup {
                        v.advance_setup(step, w, cx);
                    }
                } else {
                    v.navigate(parent, w, cx);
                    v.notice = "Zapisano wpis.".into();
                }
            },
        );
    }
    fn apply_restored_profile(
        &mut self,
        saved: AppSettings,
        assets: Assets,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.history = history::History::new(w, cx);
        self.list = directory::DirectoryList::new(w, cx);
        self.positions.clear();
        let during_setup = self.preferences.setup.is_some();
        self.preferences = ViewPreferences::default();
        if during_setup {
            self.show_setup(SetupStep::Backups, w, cx);
        }
        self.reload(saved, assets, w, cx);
    }

    fn file_button(
        &self,
        id: &'static str,
        label: &'static str,
        action: FileAction,
        cx: &Context<Self>,
    ) -> Button {
        let control = match action {
            FileAction::RemoveLogo => destructive(id, label),
            FileAction::Export => button(id, label, true),
            _ => button(id, label, false),
        };
        control.on_click(cx.listener(move |this, _, w, cx| {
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
                    Ok((message, saved, assets, backup::last_export(db)))
                },
                |v, (message, saved, assets, stamp), w, cx| {
                    v.last_export = stamp;
                    if v.form.page == Page::Backup {
                        v.load_backups(cx);
                    }
                    if let Some(message) = message {
                        v.error = false;
                        if let Some(assets) = assets {
                            if let Some(saved) = saved {
                                v.apply_restored_profile(saved, assets, w, cx);
                            } else {
                                v.apply_assets(assets, cx);
                            }
                        }
                        if !v.error {
                            v.notice = message;
                        }
                    }
                },
            );
        }))
    }
    fn sample(&self, cx: &App) -> Div {
        let values = self.form.draft(cx).unwrap_or_default();
        let visible = |key: &str| values[key].as_bool().unwrap_or(true);
        let (name, color) = match values["template"].as_str() {
            Some("modern") => ("Modern", 0x006e67),
            Some("dzg") => ("Dual Zone Garage", 0xff6f00),
            _ => ("Classic", 0x203552),
        };
        let mut panel = div()
            .flex()
            .flex_col()
            .gap_2()
            .p_5()
            .rounded_lg()
            .bg(rgb(0xffffff))
            .text_color(rgb(0x252631))
            .border_t_4()
            .border_color(rgb(color))
            .child(div().text_xs().child(format!("WZÓR   /   {name}   ·   A4")))
            .child(div().text_xl().child(format!("Faktura   {}", self.preview)));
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
        let seller = &self.saved.company;
        panel = panel.child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(seller.name.clone().unwrap_or_else(|| "Nazwa firmy".into())),
        );
        if visible("show_address") {
            panel = panel.child(
                seller
                    .address
                    .clone()
                    .unwrap_or_else(|| "Adres firmy".into()),
            );
            let place = [&seller.postal_code, &seller.city, &seller.country]
                .into_iter()
                .filter_map(|s| s.as_deref())
                .collect::<Vec<_>>()
                .join(" ");
            if !place.is_empty() {
                panel = panel.child(place);
            }
        }
        for (prefix, field) in [
            ("NIP", &seller.tax_id),
            ("Nr rej.", &seller.registration_id),
        ] {
            if let Some(value) = field {
                panel = panel.child(format!("{prefix} {value}"));
            }
        }
        for (key, field, label) in [
            ("show_email", &seller.email, "E-mail firmy"),
            ("show_phone", &seller.phone, "Telefon firmy"),
            ("show_website", &seller.website, "Strona internetowa"),
            (
                "show_bank_account",
                &seller.bank_account,
                "Rachunek bankowy",
            ),
        ] {
            if visible(key) {
                panel = panel.child(field.as_deref().unwrap_or(label).to_owned());
            }
        }
        panel.child(values["footer"].as_str().unwrap_or_default().to_owned())
    }
}

impl Render for Workspace {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = Theme::global(cx);
        let narrow = w.viewport_size().width < px(965.);
        let spacing = Spacing::new(self.saved.preferences.density.as_deref() == Some("compact"));
        let root = div()
            .flex()
            .flex_col()
            .size_full()
            .bg(t.background)
            .text_color(t.foreground)
            .font_family(t.font_family.clone())
            .text_size(px(BODY))
            .child(self.title_bar(t));
        if self.dialog_open {
            return root.child(
                div()
                    .flex()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .child(card(t).p_2().child(loading(t, self.progress))),
            );
        }
        let page = self.form.page;
        let mut panel = div()
            .id(("section", page as usize))
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .when(!self.history.previewing(), |p| p.overflow_y_scroll())
            .gap(spacing.gap)
            .p(spacing.inset);
        if page != Page::Invoice && !self.history.previewing() {
            panel = panel.track_scroll(&self.page_scroll);
        }
        let setup = self.preferences.setup;
        if let Some(step) = setup {
            panel = self.setup_panel(step, panel, cx);
        } else if page == Page::Home {
            panel = self.dashboard(panel, cx);
        }
        if matches!(page, Page::History | Page::Drafts)
            || (page == Page::Invoice && self.history.previewing())
        {
            panel = self.records(panel, cx);
        }
        if page == Page::Invoice && !self.history.previewing() {
            panel = self.invoice_panel(panel, narrow, cx);
        }
        if let Some(dir) = page.directory() {
            panel = self.directory_panel(dir, panel, cx);
        }
        panel = self.page_intro(panel, cx);
        if (page == Page::Company && setup.is_none()) || setup == Some(SetupStep::Identity) {
            let mut row = card(t)
                .p_3()
                .flex_row()
                .gap_3()
                .items_center()
                .child(heading().child("Logo firmy"));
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
        let mut form = card(t).p(spacing.inset).gap(spacing.gap);
        for (i, &(key, label)) in page.fields().iter().enumerate() {
            let group = match (page, key) {
                (Page::Company, "name") => Some("Firma i adres"),
                (Page::Company, "tax_id") => Some("Rejestracja i kontakt"),
                (Page::Defaults, "currency") => Some("Rozliczenie"),
                (Page::Defaults, "issue_place") => Some("Treść dokumentu"),
                (Page::Series, "prefix") => Some("Format"),
                (Page::Series, "next_counter") => Some("Licznik"),
                (Page::Appearance, "show_logo") => Some("Widoczne pola"),
                (Page::Appearance, "footer") => Some("Treść stopki"),
                _ => None,
            };
            if let Some(title) = group {
                if i > 0 {
                    panel = panel.child(form);
                    form = card(t).p(spacing.inset).gap(spacing.gap);
                }
                form = form.child(heading().child(title));
            }
            let mut row = div().flex().flex_none().items_center().gap_2().child(
                div()
                    .w(px(if narrow { 142. } else { 183. }))
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            );
            if let Some(input) = self.form.input(i, cx) {
                row = row.child(div().flex_1().min_w_0().child(input));
                if matches!(key, "payment_method" | "payment_term_days")
                    && let Some(field) = self.form.payment_field(i)
                {
                    row = row.child(payment_menu(field, key == "payment_term_days", None, cx));
                }
            } else {
                let current = self.form.raw(i, cx);
                if matches!(key, "kind" | "reset_policy" | "template") {
                    row = row.child(select(page, i, key, current, cx));
                } else {
                    let mut group = tabs(t);
                    for (j, &(value, caption)) in choices(key).iter().enumerate() {
                        let active = current == value || (current.is_empty() && j == 0);
                        group =
                            group.child(tab(("choice", 10 * i + j), caption, active, t).on_click(
                                cx.listener(move |v, _, _, cx| {
                                    if v.form.page == page && !v.dialog_open {
                                        v.form.choose(i, value);
                                        v.changed(cx);
                                    }
                                }),
                            ));
                    }
                    row = row.child(group);
                }
            }
            form = form.child(row);
        }
        if !page.fields().is_empty() {
            panel = panel.child(form);
        }
        if page == Page::Appearance {
            panel = panel.child(self.sample(cx));
        }
        if page == Page::Backup {
            panel = self.backup_panel(panel, cx);
        }
        if let Some(step) = setup {
            return root.child(self.setup_layout(step, panel, narrow, cx));
        }
        let active_editor = self.editor.as_ref().filter(|_| !self.history.previewing());
        let mut feedback = div().flex().flex_col().flex_1().min_w_0().gap_1();
        if let Some(editor) = active_editor {
            feedback = feedback
                .when(narrow, |d| d.flex_none())
                .child(editor.summary(cx));
            if let Some(label) = editor.autosave.label() {
                feedback = feedback.child(caption(t).child(label));
            }
        }
        let mut bottom = div()
            .px(spacing.inset)
            .py_3()
            .bg(t.sidebar)
            .border_t_1()
            .border_color(t.border)
            .flex()
            .flex_none()
            .gap_3()
            .items_center()
            .child(feedback);
        if active_editor.is_some() {
            bottom = self.invoice_actions(bottom.when(narrow, |b| b.flex_col().gap_1()), cx);
        }
        if !page.fields().is_empty() {
            if self.form.dirty(cx) {
                bottom = bottom.child(
                    caption(t)
                        .text_color(t.warning_foreground)
                        .child("Niezapisane zmiany"),
                );
            }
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
        let mut content = div()
            .flex()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex_col()
            .child(self.topbar(narrow, &spacing, cx))
            .child(panel);
        if !self.notice.is_empty() {
            content = content.child(self.toast(cx));
        }
        if active_editor.is_some() || !page.fields().is_empty() {
            content = content.child(bottom);
        }
        root.child(
            div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(self.sidebar(narrow, &spacing, cx))
                .child(content),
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
        match step {
            0..=11 => history::exercise_documents(&view, w, cx, step),
            12..=14 => backups::exercise(&view, w, cx, step),
            15..=31 => shortcuts::exercise(&view, w, cx, step),
            32 => return editor::exercise_focused_dialog(&view, w, cx),
            _ => unreachable!(),
        }
        step_when_ready(view, w, step + 1, start);
    });
}

#[cfg(test)]
pub fn smoke_test(view: Entity<Workspace>, window: &mut Window, cx: &mut App) {
    if let Some(rounds) = std::env::var("DZ_PERF_ROUNDS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|n| (1..=10000).contains(n))
    {
        view.update(cx, |v, _| v.preferences.setup = None);
        performance::measure(view, window, rounds);
    } else {
        setup::exercise(view, window, 0, std::time::Instant::now());
    }
}

#[cfg(test)]
fn scenarios(view: Entity<Workspace>, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |w, cx| {
        let original = view.read(cx).saved.preferences.clone();
        for theme in ["dark", "light", "system"] {
            for density in ["comfortable", "compact"] {
                let p = AppPreferences {
                    theme: Some(theme.into()),
                    density: Some(density.into()),
                    ..original.clone()
                };
                apply_theme(&p, cx);
                assert!(gpui_kit::base::Theme::global(cx).cursor_blink.is_steady());
                if theme != "system" {
                    assert_eq!(Theme::global(cx).is_dark(), theme == "dark");
                }
                view.update(cx, |v, _| v.saved.preferences = p);
                for page in MENU
                    .iter()
                    .chain(crate::form::SETTINGS.iter().skip(1))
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
                }

                eprintln!(
                    "Rendered 16 pages: {theme}, {density}, {:?}",
                    w.viewport_size()
                );
            }
        }
        apply_theme(&original, cx);
        view.update(cx, |v, _| v.saved.preferences = original);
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

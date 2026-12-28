//! First run reuses the normal settings forms, their validators and the ZIP restore path.
use super::*;
use SetupStep::*;

const STEPS: [(SetupStep, Page, &str); 7] = [
    (Welcome, Page::Home, "Powitanie"),
    (Company, Page::Company, "Dane firmy"),
    (Identity, Page::Appearance, "Logo i wygląd"),
    (Documents, Page::Defaults, "Ustawienia dokumentów"),
    (Numbering, Page::Series, "Numeracja"),
    (Backups, Page::Backup, "Kopie zapasowe"),
    (Summary, Page::Home, "Podsumowanie"),
];

fn index(step: SetupStep) -> usize {
    STEPS
        .iter()
        .position(|(s, _, _)| *s == step)
        .unwrap_or_default()
}

impl Workspace {
    pub(super) fn show_setup(&mut self, step: SetupStep, w: &mut Window, cx: &mut Context<Self>) {
        self.preferences.setup = Some(step);
        self.navigate(STEPS[index(step)].1, w, cx);
        self.page_scroll.set_offset(Point::default());
        if step == Summary {
            self.load_backups(cx);
        }
        cx.notify();
    }

    pub(super) fn setup_back(&mut self, step: SetupStep, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(i) = index(step).checked_sub(1) {
            self.confirm_discard(w, cx, move |v, w, cx| v.show_setup(STEPS[i].0, w, cx));
        }
    }

    pub(super) fn setup_next(&mut self, step: SetupStep, w: &mut Window, cx: &mut Context<Self>) {
        if step == Company
            && self.form.draft(cx).is_ok_and(|data| {
                ["name", "address"]
                    .iter()
                    .any(|key| data[key].as_str().is_none_or(|s| s.trim().is_empty()))
            })
        {
            self.fail(
                AppError::new(
                    "validation_error",
                    "Wpisz nazwę i adres firmy, aby przejść dalej.",
                ),
                cx,
            );
            return;
        }
        if self.form.page.fields().is_empty() {
            self.advance_setup(step, w, cx);
        } else {
            // persist_form advances only after the save and any numbering confirmation succeed.
            self.save_form(w, cx);
        }
    }

    pub(super) fn advance_setup(
        &mut self,
        step: SetupStep,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(&(next, _, _)) = STEPS.get(index(step) + 1) {
            self.show_setup(next, w, cx);
        } else {
            self.finish_setup(w, cx);
        }
    }

    fn finish_setup(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let mut view = self.preferences.clone();
        view.setup = None;
        self.operation(
            w,
            cx,
            move |db| dualzone_garage_lib::services::view::save(db, &view),
            |v, (), w, cx| {
                v.preferences.setup = None;
                v.positions.clear();
                v.navigate(Page::Home, w, cx);
                v.positions.remove(&Page::Home);
                v.page_scroll.set_offset(Point::default());
            },
        );
    }

    pub(super) fn setup_panel(
        &self,
        step: SetupStep,
        panel: Stateful<Div>,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let t = Theme::global(cx);
        if step == Welcome {
            return panel.child(
                card(t).p_6().gap_4()
                    .child(img(self.mark.clone()).size(px(56.)))
                    .child(div().text_size(px(28.)).font_weight(FontWeight::SEMIBOLD).child("Witaj w Dual Zone Garage"))
                    .child(div().max_w(px(580.)).child("Przygotuj program do wystawienia pierwszej faktury. Zacznij od danych sprzedawcy, wybierz wygląd dokumentów i sprawdź numerację."))
                    .child(caption(t).child("Dane są przechowywane lokalnie na tym koncie Windows. Zapisane ustawienia możesz później zmienić w menu programu."))
            ).child(
                card(t).p_5().gap_3()
                    .child(heading().child("Masz już kopię danych?"))
                    .child(caption(t).child("Wybierz archiwum ZIP z Dual Zone Garage. Przed przywróceniem zobaczysz zawartość kopii i prośbę o potwierdzenie."))
                    .child(div().flex().child(self.file_button("setup-restore", "Przywróć z kopii ZIP", FileAction::Restore, cx)))
            );
        }
        if step != Summary {
            return panel;
        }
        let settings = &self.saved;
        let template = choices("template")
            .iter()
            .find(|(key, _)| Some(*key) == settings.appearance.template.as_deref())
            .map_or("Classic", |(_, label)| *label);
        let mut summary = card(t)
            .p_5()
            .gap_3()
            .child(heading().child("Sprawdź swoje ustawienia"));
        for (label, value) in [
            ("Firma", settings.company.name.clone().unwrap_or_default()),
            (
                "Adres",
                settings.company.address.clone().unwrap_or_default(),
            ),
            ("Szablon", template.to_owned()),
            (
                "Logo firmy",
                if self.logo.is_some() {
                    "Dodano"
                } else {
                    "Brak"
                }
                .into(),
            ),
            (
                "Waluta domyślna",
                settings
                    .document_defaults
                    .currency
                    .clone()
                    .unwrap_or_default(),
            ),
            ("Następny numer na dziś", self.preview.clone()),
            ("Kopie automatyczne", self.schedule_summary()),
        ] {
            summary = summary.child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .pt_2()
                    .border_t_1()
                    .border_color(t.border)
                    .child(caption(t).w(px(180.)).flex_none().child(label))
                    .child(div().flex_1().min_w_0().child(if value.is_empty() {
                        "Nie ustawiono".into()
                    } else {
                        value
                    })),
            );
        }
        panel.child(summary).child(
            caption(t)
                .child("Numer zostanie przydzielony dopiero po potwierdzeniu wystawienia faktury."),
        )
    }

    pub(super) fn setup_layout(
        &self,
        step: SetupStep,
        panel: Stateful<Div>,
        narrow: bool,
        cx: &Context<Self>,
    ) -> Div {
        let i = index(step);
        let t = Theme::global(cx);
        let mut rail = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(252.))
            .bg(t.sidebar)
            .border_r_1()
            .border_color(t.border)
            .p_5()
            .gap_2()
            .child(caption(t).mb_2().child("PIERWSZE URUCHOMIENIE"));
        let mut progress = div().flex().gap_1().flex_none();
        for (k, (_, _, name)) in STEPS.iter().enumerate() {
            progress = progress.child(div().flex_1().h(px(3.)).rounded_full().bg(if k <= i {
                t.primary
            } else {
                t.border
            }));
            rail = rail.child(
                div()
                    .flex()
                    .gap_2()
                    .items_center()
                    .p_2()
                    .rounded_md()
                    .when(i == k, |d| {
                        d.bg(t.primary.opacity(0.12))
                            .font_weight(FontWeight::SEMIBOLD)
                    })
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .size(px(24.))
                            .justify_center()
                            .items_center()
                            .rounded_full()
                            .bg(if k == i { t.primary } else { t.table })
                            .when(k == i, |d| d.text_color(t.primary_foreground))
                            .when_else(
                                k < i,
                                |d| d.child(icon(Glyph::Check, 15., t.success_foreground)),
                                |d| d.child((k + 1).to_string()),
                            ),
                    )
                    .child(*name),
            );
        }
        let mut footer = div()
            .flex()
            .flex_none()
            .items_center()
            .px_5()
            .py_3()
            .gap_3()
            .bg(t.sidebar)
            .border_t_1()
            .border_color(t.border);
        footer = if step == Welcome {
            footer.child(
                button("setup-later", "Skonfiguruj później", false)
                    .on_click(cx.listener(|v, _, w, cx| v.finish_setup(w, cx))),
            )
        } else {
            footer.child(
                button("setup-back", "Wstecz", false)
                    .on_click(cx.listener(move |v, _, w, cx| v.setup_back(step, w, cx))),
            )
        };
        let next = match step {
            Welcome => "Rozpocznij konfigurację",
            Summary => "Przejdź do pulpitu",
            Backups => "Dalej",
            _ => "Zapisz i dalej",
        };
        footer = footer
            .child(div().flex_1())
            .when(self.form.dirty(cx), |d| {
                d.child(
                    caption(t)
                        .text_color(t.warning_foreground)
                        .child("Niezapisane zmiany"),
                )
            })
            .child(
                button("setup-next", next, true)
                    .on_click(cx.listener(move |v, _, w, cx| v.setup_next(step, w, cx))),
            );
        let mut content = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap_3()
                    .px_5()
                    .pt_4()
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .child(heading().child(STEPS[i].2))
                            .child(caption(t).child(format!("Krok {} z {}", i + 1, STEPS.len()))),
                    )
                    .child(progress),
            )
            .child(panel);
        if !self.notice.is_empty() {
            content = content.child(self.toast(cx));
        }
        div()
            .flex()
            .flex_1()
            .min_h_0()
            .when(!narrow, |d| d.child(rail))
            .child(content.child(footer))
    }
}

#[cfg(test)]
fn restore_fixture(db: &DatabaseState) -> Result<(AppSettings, Assets), AppError> {
    let dir = tempfile::tempdir()?;
    let source = DatabaseState::open(dir.path().join("source"))?;
    settings::save_company_settings(
        &source,
        SellerProfile {
            name: Some("Firma z kopii".into()),
            address: Some("Adres testowy".into()),
            ..Default::default()
        },
    )?;
    let path = dir.path().join("restore.zip");
    backup::create_backup(&source, path.clone())?;
    let checked = backup::inspect_local(db, &path)?;
    let result = backup::restore_backup(db, path, true, &checked.fingerprint)?;
    assert!(result.recovery_backup_path.is_file());
    Ok((settings::get_settings(db)?, Assets::load(db)))
}

#[cfg(test)]
pub(super) fn exercise(
    view: Entity<Workspace>,
    window: &Window,
    frame: usize,
    start: std::time::Instant,
) {
    window.on_next_frame(move |w, cx| {
        assert!(
            start.elapsed().as_secs() < 30,
            "Timeout at setup frame {frame}"
        );
        let v = view.read(cx);
        if v.loading || v.dialog_open {
            exercise(view, w, frame, start);
            return;
        }
        assert!(!v.error, "Setup frame {frame}: {}", v.notice);
        w.refresh();
        w.draw(cx).clear(cx);
        let steps = [
            Welcome, Company, Welcome, Company, Identity, Documents, Numbering, Backups, Summary,
        ];
        let Some(&step) = steps.get(frame) else {
            if frame == steps.len() {
                view.update(cx, |v, cx| {
                    assert!(v.preferences.setup.is_none());
                    assert_eq!(v.form.page, Page::Home);
                    assert_eq!(v.saved.company.name.as_deref(), Some("Próba kreatora"));
                    assert_eq!(v.saved.document_defaults.currency.as_deref(), Some("PLN"));
                    v.show_setup(Welcome, w, cx);
                    v.operation(w, cx, restore_fixture, |v, (saved, assets), w, cx| {
                        v.apply_restored_profile(saved, assets, w, cx);
                    });
                });
            } else if frame == steps.len() + 1 {
                view.update(cx, |v, cx| {
                    assert_eq!(v.preferences.setup, Some(Backups));
                    assert_eq!(v.saved.company.name.as_deref(), Some("Firma z kopii"));
                    v.setup_next(Backups, w, cx);
                });
            } else if frame == steps.len() + 2 {
                view.update(cx, |v, cx| {
                    assert_eq!(v.preferences.setup, Some(Summary));
                    v.setup_next(Summary, w, cx);
                });
            } else {
                assert!(view.read(cx).preferences.setup.is_none());
                eprintln!(
                    "First run: 7 steps, back navigation, validation, ZIP restore and dashboard"
                );
                return super::scenarios(view, w, cx);
            }
            return exercise(view, w, frame + 1, start);
        };
        view.update(cx, |v, cx| {
            assert_eq!(v.preferences.setup, Some(step));
            assert_eq!(v.form.page, STEPS[index(step)].1);
            if frame == 1 {
                return v.setup_back(step, w, cx);
            }
            if step == Company {
                v.setup_next(step, w, cx);
                assert!(v.error && !v.dialog_open);
                v.changed(cx);
                v.form.set_test_field("name", "Próba kreatora", w, cx);
                v.form.set_test_field("address", "Adres testowy", w, cx);
                assert!(!v.can_leave(cx));
            }
            if step == Documents {
                v.form.set_test_field("currency", "pln", w, cx);
            }
            if step == Summary {
                assert!(!v.preview.is_empty());
                assert!(!v.schedule_summary().contains("Nie udało"));
            }
            v.setup_next(step, w, cx);
        });
        exercise(view, w, frame + 1, start);
    });
}

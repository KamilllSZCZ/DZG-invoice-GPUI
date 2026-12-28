use super::*;
use dualzone_garage_lib::{
    models::backup::{Frequency, Kind, Policy, Status},
    services::backup::schedule,
};
use gpui_kit::component::Sizable;
use std::time::Duration;

#[derive(Default)]
pub(super) struct BackupView {
    status: Option<Status>,
    page: usize,
    problem: Option<String>,
}

const PAGE_SIZE: usize = 6;

impl Workspace {
    pub(super) fn start_backup_timer(&mut self, cx: &mut Context<Self>) {
        // This work is independent of page queries. A navigation cannot cancel a ZIP write.
        cx.spawn(async move |view, cx| {
            loop {
                let Ok(db) = view.update(cx, |v, _| v.db.clone()) else {
                    break;
                };
                let result = cx
                    .background_executor()
                    .spawn(async move { schedule::run_due(&db) })
                    .await;
                if view
                    .update(cx, |v, cx| {
                        let created = matches!(result, Ok(true));
                        let problem = result.err().map(|e| e.user_message().to_owned());
                        if v.backups.problem != problem {
                            if let Some(message) = &problem {
                                v.fail(
                                    AppError::new(
                                        "invalid_backup",
                                        format!("Kopia automatyczna • {message}"),
                                    ),
                                    cx,
                                );
                            }
                            v.backups.problem = problem;
                            cx.notify();
                        }
                        if created && !v.dialog_open {
                            match v.form.page {
                                Page::Backup => v.load_backups(cx),
                                Page::Home => v.load_dashboard(cx),
                                _ => (),
                            }
                        }
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_secs(60))
                    .await;
            }
        })
        .detach();
    }

    pub(super) fn load_backups(&mut self, cx: &mut Context<Self>) {
        self.query(
            cx,
            |db| Ok((schedule::status(db)?, backup::last_export(db))),
            |v, (status, stamp)| {
                v.backups.status = Some(status);
                v.backups.page = 0;
                v.last_export = stamp;
            },
        );
    }

    fn set_policy(
        &mut self,
        mut policy: Policy,
        choose_directory: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.invalidate_query();
        self.operation(
            w,
            cx,
            move |db| {
                if choose_directory {
                    let Some(path) = rfd::FileDialog::new()
                        .set_title("Katalog kopii automatycznych")
                        .pick_folder()
                    else {
                        return Ok(None);
                    };
                    policy.directory = Some(path);
                }
                schedule::configure(db, policy)?;
                Ok(Some(schedule::status(db)?))
            },
            |v, result, _, cx| {
                if let Some(status) = result {
                    v.backups.status = Some(status);
                    v.backups.problem = None;
                    v.error = false;
                    v.notice = "Zapisano ustawienia kopii automatycznych.".into();
                    cx.notify();
                }
            },
        );
    }

    fn policy_card(&self, status: &Status, cx: &Context<Self>) -> Div {
        let t = Theme::global(cx);
        let policy = &status.journal.policy;
        let mut frequency = div().flex().flex_wrap().gap_1();
        for (i, (value, label)) in [
            (Frequency::Off, "Wyłączone"),
            (Frequency::Hourly, "Co godzinę"),
            (Frequency::Daily, "Codziennie"),
            (Frequency::Weekly, "Co tydzień"),
        ]
        .into_iter()
        .enumerate()
        {
            let next = Policy {
                frequency: value,
                ..policy.clone()
            };
            frequency = frequency.child(
                tab(("backup-frequency", i), label, policy.frequency == value, t).on_click(
                    cx.listener(move |v, _, w, cx| v.set_policy(next.clone(), false, w, cx)),
                ),
            );
        }
        let mut limit = div()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_1()
            .child(caption(t).child("Zachowaj ostatnie kopie"));
        for (i, (keep, label)) in [(3, "3"), (7, "7"), (14, "14"), (30, "30")]
            .into_iter()
            .enumerate()
        {
            let next = Policy {
                keep,
                ..policy.clone()
            };
            limit = limit.child(
                tab(("keep-backup", i), label, policy.keep == keep, t).on_click(
                    cx.listener(move |v, _, w, cx| v.set_policy(next.clone(), false, w, cx)),
                ),
            );
        }
        let selected = policy.clone();
        let reset = Policy {
            directory: None,
            ..policy.clone()
        };
        card(t).p_4().gap_2()
            .child(heading().child("Kopie automatyczne"))
            .child(caption(t).child("Harmonogram działa podczas pracy programu. Zmiany zapisują się od razu."))
            .child(div().flex().items_center().flex_wrap().gap_3().child(frequency).child(limit))
            .child(caption(t).child("Limit dotyczy tylko automatycznych ZIP w tym katalogu. Starsze kopie są usuwane po udanym zapisie kolejnej."))
            .child(status.directory.display().to_string())
            .child(div().flex().gap_2().flex_wrap()
                .child(button("choose-backup-directory","Wybierz katalog",false).small()
                    .on_click(cx.listener(move|v,_,w,cx|v.set_policy(selected.clone(),true,w,cx))))
                .when(policy.directory.is_some(),|row|row.child(button("reset-backup-directory","Katalog domyślny",false).small()
                    .on_click(cx.listener(move|v,_,w,cx|v.set_policy(reset.clone(),false,w,cx))))))
    }

    pub(super) fn schedule_summary(&self) -> String {
        let Some(status) = &self.backups.status else {
            return "Nie udało się odczytać harmonogramu".into();
        };
        let policy = &status.journal.policy;
        let interval = match policy.frequency {
            Frequency::Off => return "Wyłączone".into(),
            Frequency::Hourly => "Co godzinę",
            Frequency::Daily => "Codziennie",
            Frequency::Weekly => "Co tydzień",
        };
        format!("{interval}  ·  limit kopii: {}", policy.keep)
    }

    fn backup_history(&self, status: &Status, cx: &Context<Self>) -> Div {
        let t = Theme::global(cx);
        let history = &status.journal.history;
        let page = self.backups.page;
        let mut panel = card(t).p_4().gap_3().child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .child(heading().child("Historia kopii"))
                .child(
                    button("refresh-backups", "Odśwież", false)
                        .small()
                        .on_click(cx.listener(|v, _, _, cx| v.load_backups(cx))),
                ),
        );
        if history.is_empty() {
            return panel.child(
                caption(t)
                    .child("Brak zarejestrowanych kopii. Historię zapisujemy od wersji 0.8.0."),
            );
        }
        for (i, entry) in history
            .iter()
            .enumerate()
            .skip(page * PAGE_SIZE)
            .take(PAGE_SIZE)
        {
            let kind = match entry.kind {
                Kind::Automatic => "Automatyczna",
                Kind::Manual => "Ręczna",
                Kind::BeforeMigration => "Przed migracją",
                Kind::BeforeRestore => "Przed przywróceniem",
            };
            let item = &entry.summary;
            let info = format!(
                "{}  •  {kind}  •  {} KiB",
                backup::local_time(&item.created_at_utc),
                item.size_bytes.div_ceil(1024)
            );
            let original = item.clone();
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .border_t_1()
                    .border_color(t.border)
                    .pt_2()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .flex_1()
                            .min_w_0()
                            .child(info)
                            .child(caption(t).child(item.path.display().to_string())),
                    )
                    .child(
                        button(("inspect-backup", i), "Sprawdź", false)
                            .small()
                            .on_click(cx.listener(move |v, _, w, cx| {
                                let file = original.clone();
                                v.operation(
                                    w,
                                    cx,
                                    move |db| {
                                        let checked = backup::inspect_local(db, &file.path)?;
                                        if checked.fingerprint != file.fingerprint {
                                            return Err(AppError::new(
                                                "backup_changed",
                                                "Plik różni się od kopii zapisanej w historii.",
                                            ));
                                        }
                                        rfd::MessageDialog::new()
                                            .set_title("Kopia jest poprawna")
                                            .set_description(files::describe(&checked))
                                            .show();
                                        Ok(())
                                    },
                                    |v, (), _, cx| v.load_backups(cx),
                                );
                            })),
                    ),
            );
        }
        if history.len() > PAGE_SIZE {
            panel = panel.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .when(page > 0, |row| {
                        row.child(button("older-prev", "Nowsze", false).small().on_click(
                            cx.listener(|v, _, _, cx| {
                                v.backups.page = v.backups.page.saturating_sub(1);
                                cx.notify()
                            }),
                        ))
                    })
                    .child(caption(t).child(format!(
                        "{} / {}",
                        page + 1,
                        history.len().div_ceil(PAGE_SIZE)
                    )))
                    .when((page + 1) * PAGE_SIZE < history.len(), |row| {
                        row.child(button("older-next", "Starsze", false).small().on_click(
                            cx.listener(move |v, _, _, cx| {
                                v.backups.page = page + 1;
                                cx.notify()
                            }),
                        ))
                    }),
            );
        }
        panel
    }

    pub(super) fn backup_panel(&self, panel: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let t = Theme::global(cx);
        let status = self.backups.status.as_ref();
        if self.preferences.setup.is_some() {
            return match status {
                Some(status) => panel.child(self.policy_card(status, cx)),
                None if self.loading => panel.child(loading(t, "Wczytywanie ustawień kopii…")),
                None => panel.child(
                    button("retry-policy", "Wczytaj ponownie", false)
                        .on_click(cx.listener(|v, _, _, cx| v.load_backups(cx))),
                ),
            };
        }
        let mut main =
            card(t)
                .p_4()
                .gap_2()
                .child(heading().child("Kopia zapasowa ZIP"))
                .child(caption(t).child(
                    "Archiwum zawiera bazę i pliki firmy. Przechowuj je w chronionym miejscu.",
                ))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(self.file_button("export", "Utwórz kopię", FileAction::Export, cx))
                        .child(self.file_button(
                            "restore",
                            "Przywróć z kopii",
                            FileAction::Restore,
                            cx,
                        )),
                );
        if let Some(state) = status {
            main = main.child(format!(
                "Ostatnia poprawna kopia   {}",
                state
                    .last_verified
                    .as_deref()
                    .unwrap_or("brak potwierdzonej kopii")
            ));
            if state.unavailable > 0 {
                main = main.child(format!(
                    "Najnowsze kopie niedostępne lub zmienione • {}",
                    state.unavailable
                ));
            }
        }
        if let Some(problem) = &self.backups.problem {
            main = main.child(format!("Problem z harmonogramem • {problem}"));
        }
        let mut panel = panel.child(main);
        if let Some(state) = status {
            panel = panel
                .child(self.policy_card(state, cx))
                .child(self.backup_history(state, cx));
        }
        panel.child(
            card(t)
                .p_4()
                .gap_2()
                .child(heading().child("Lokalna baza SQLite"))
                .child(
                    backup::get_data_location(&self.db)
                        .database_path
                        .display()
                        .to_string(),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(self.file_button(
                            "integrity",
                            "Sprawdź integralność",
                            FileAction::Integrity,
                            cx,
                        ))
                        .child(self.file_button(
                            "folder",
                            "Otwórz folder",
                            FileAction::OpenFolder,
                            cx,
                        )),
                ),
        )
    }
}

#[cfg(test)]
pub(super) fn exercise(view: &Entity<Workspace>, w: &mut Window, cx: &mut App, step: usize) {
    view.update(cx, |v, cx| match step {
        12 => v.navigate(Page::Backup, w, cx),
        13 => {
            let info = v.backups.status.as_ref().unwrap();
            assert!(info.last_verified.is_some());
            assert!(
                info.journal
                    .history
                    .iter()
                    .any(|e| e.kind == Kind::Automatic)
            );
            let policy = Policy {
                frequency: Frequency::Weekly,
                keep: 14,
                directory: None,
            };
            v.set_policy(policy, false, w, cx);
            assert!(v.dialog_open);
        }
        14 => {
            let info = v.backups.status.as_ref().unwrap();
            assert_eq!(info.journal.policy.frequency, Frequency::Weekly);
            assert_eq!(info.journal.policy.keep, 14);
            v.operation(w, cx, backup::check_integrity, |_, contents, _, _| {
                assert_eq!(contents.invoices, 1);
            });
        }
        _ => unreachable!(),
    });
}

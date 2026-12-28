use super::*;
use crate::form::SETTINGS;
use gpui_kit::component::Sizable;
impl Workspace {
    fn edited_series(&self, cx: &App) -> Result<NumberingSeriesSettings, AppError> {
        serde_json::from_value(self.form.draft(cx)?)
            .map_err(|_| AppError::new("validation_error", "Sprawdź dane numeracji."))
    }
    pub(super) fn refresh_series(&mut self, cx: &mut Context<Self>) {
        let input = self.edited_series(cx);
        self.series_preview = "Obliczanie…".into();
        self.query(
            cx,
            move |db| {
                let date = jiff::Zoned::now().date();
                let result = input.and_then(|s| numbering::preview_three(db, &s, date));
                Ok(match result {
                    Ok(sequence) => {
                        let mut text = sequence
                            .numbers
                            .into_iter()
                            .map(|n| n.formatted_number)
                            .collect::<Vec<_>>()
                            .join("   •   ");
                        if sequence.skipped > 0 {
                            text.push_str(&format!(
                                "\nPominięte zajęte numery: {}",
                                sequence.skipped
                            ));
                        }
                        text
                    }
                    Err(e) => e.user_message().to_owned(),
                })
            },
            |v, value| v.series_preview = value,
        );
    }
    pub(super) fn confirm_series(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let settings = match self.edited_series(cx) {
            Ok(settings) => settings,
            Err(error) => return self.fail(error, cx),
        };
        let old = self
            .saved
            .numbering
            .iter()
            .find(|s| s.document_type == settings.document_type)
            .cloned()
            .unwrap_or_else(numbering::default_series);
        if settings == old {
            return self.persist_form(w, cx);
        }
        self.operation(
            w, cx,
            move |db| {
                let next=numbering::preview_series(db,&settings)?;
                let previous=numbering::get_numbering_settings(db)?;
                if previous.first()!=Some(&old) {
                    return Err(AppError::new(
                        "validation_error",
                        "Licznik zmienił się. Wczytaj ponownie ustawienia numeracji.",
                    ));
                }
                Ok(format!(
                    "Zapisać zmianę numeracji?\n\nLicznik    {} → {}\nWzór    {}\n\
                     Następny numer dla dzisiejszej daty    {}\n\n\
                     Zajęte numery będą pomijane. Zmiana licznika lub resetu wpływa na kolejny dokument.",
                    old.next_counter, settings.next_counter, settings.format, next.formatted_number
                ))
            },
            |v,message,w,cx|v.ask(message,w,cx,Self::persist_form),
        );
    }
    pub(super) fn page_intro(&self, mut p: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let page = self.form.page;
        let t = Theme::global(cx);
        if page.settings() && self.preferences.setup.is_none() {
            let mut tabs = div().flex().flex_none().gap_1().flex_wrap();
            for (dest, label) in SETTINGS {
                tabs = tabs.child(
                    tab(("settings", dest as usize), label, page == dest, t)
                        .on_click(cx.listener(move |v, _, w, cx| v.jump(dest, w, cx))),
                );
            }
            p = p.child(tabs);
        }
        let (title, description) = match page {
            Page::Company if self.preferences.setup.is_some() => (
                "Dane firmy", "Wpisz nazwę i adres sprzedawcy. Pozostałe dane uzupełnij zgodnie z potrzebami firmy.",
            ),
            Page::Backup if self.preferences.setup.is_some() => (
                "Kopie zapasowe", "Wybierz częstotliwość, limit kopii i bezpieczne miejsce na archiwa. Możesz też wyłączyć harmonogram.",
            ),
            Page::Company => (
                "Dane firmy",
                "Nazwa i adres sprzedawcy są potrzebne do wystawienia faktury. Logo zapisuje się niezależnie od formularza.",
            ),
            Page::Defaults => (
                "Domyślne wartości",
                "Te dane uzupełniają nowe formularze. Wpisz własną metodę lub wybierz ją z listy. Termin płatności jest liczony w dniach od daty wystawienia.",
            ),
            Page::Series => (
                "Numeracja faktur",
                "Wzór musi zawierać {counter}. Możesz też użyć {prefix}, {month} i {year}. Podgląd uwzględnia bieżącą datę oraz zajęte numery.",
            ),
            Page::Appearance => (
                "Wygląd dokumentów",
                "Zmiany dotyczą przyszłych faktur. Classic ma tabelę z siatką, Modern ma prosty układ z zielonym akcentem, a Dual Zone Garage używa kolorów firmy. Wzór pokazuje wybrane pola sprzedawcy.",
            ),
            Page::Preferences => (
                "Personalizacja",
                "Motyw systemowy reaguje na ustawienia Windows. Mniejsze odstępy pozwalają wyświetlić więcej danych.",
            ),
            Page::Backup => (
                "Kopie lokalne",
                "Twórz kopie przed aktualizacjami. Przed przywróceniem aplikacja sprawdzi plik i utworzy kopię bezpieczeństwa.",
            ),
            Page::CustomerEditor => (
                "Dane i kontakt",
                "Podaj nazwę kontrahenta. Adres jest potrzebny przy wystawieniu faktury.",
            ),
            Page::ItemEditor => (
                "Pozycja katalogowa",
                "Podaj cenę netto bez VAT. Kod waluty określasz na fakturze. Dopuszczalne oznaczenia to stawka procentowa, zw lub np.",
            ),
            Page::Help=>return self.help(p,cx),
            Page::About=>return p.child(card(t).p_5().gap_3()
                .child(img(self.mark.clone()).size(px(52.))).child(heading().child("Dual Zone Garage"))
                .child(concat!("Wersja testowa ",env!("CARGO_PKG_VERSION"),"  ·  Windows x64"))
                .child(caption(t).child("Lokalny generator faktur  ·  Rust, GPUI Kit, SQLite"))
                .child("Dane są przechowywane na tym komputerze. Użytkownik odpowiada za kopie i weryfikację danych przed wystawieniem.")
                .child(button("font-license", if self.show_font_license {"Ukryj licencję"} else {"Lato   ·   Licencja czcionki"},false)
                    .on_click(cx.listener(|v, _, _, cx| {
                        v.show_font_license = !v.show_font_license;
                        cx.notify();
                    })))
                .when(self.show_font_license, |panel| panel.child(caption(t).child(dualzone_garage_lib::services::document::LATO_LICENSE)))),
            _=>return p,
        };
        let mut intro = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap_1()
            .when(self.preferences.setup.is_none(), |d| {
                d.child(heading().child(title))
            })
            .child(caption(t).child(description));
        if let Some(name) = self.similar_customer(cx) {
            intro = intro.child(
                div()
                    .text_color(t.ring)
                    .child(format!("Możliwy duplikat • {name}. Sprawdź nazwę i NIP.")),
            );
        }
        if page == Page::CustomerEditor
            && self.form.dirty(cx)
            && let Ok(data) = self.form.draft(cx)
            && let Ok(c) = serde_json::from_value(data)
            && let Err(error) = Entry::Customer(c).validate()
        {
            intro = intro.child(
                div()
                    .text_color(t.danger_foreground)
                    .child(error.user_message().to_owned()),
            );
        }
        if page == Page::Series {
            intro = intro.child(
                div()
                    .text_color(t.ring)
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(format!("Kolejne numery   {}", self.series_preview)),
            );
        }
        if page == Page::Backup && self.preferences.setup.is_none() {
            intro = intro.child(format!(
                "Ostatni eksport ręczny   {}",
                self.last_export.as_deref().unwrap_or("brak informacji")
            ));
        }
        let mut row = div().flex().flex_none().items_center().gap_4().child(intro);
        if matches!(
            page,
            Page::Defaults | Page::Appearance | Page::Preferences | Page::Series
        ) {
            row = row.child(button("reset-section","Przywróć domyślne",false).small().on_click(cx.listener(move |v, _, w, cx| {
                v.ask("Przywrócić domyślne wartości tej sekcji w formularzu? Zmiany wejdą w życie po zapisaniu.".into(),w,cx,|v,w,cx|{
                    v.form.reset(w,cx);v.changed(cx);
                })
            })));
        }
        p.child(row)
    }
    fn help(&self, mut p: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let t = Theme::global(cx);
        for (page, title, hint) in [
            (
                Page::Company,
                "Przygotuj firmę",
                "Wpisz dane sprzedawcy i sprawdź ustawienia numeracji. Dane nabywcy możesz zapisać podczas tworzenia faktury.",
            ),
            (
                Page::Invoice,
                "Utwórz fakturę",
                "Wpisz daty lub wybierz je z kalendarza. Dodaj pozycje i sprawdź kwoty oraz podgląd przed potwierdzeniem.",
            ),
            (
                Page::Drafts,
                "Dokończ szkic",
                "Szkic można edytować i usunąć. Numer zostanie nadany dopiero po wystawieniu.",
            ),
            (
                Page::History,
                "Znajdź dokument",
                "Użyj filtrów i naciśnij Enter. W menu wiersza możesz wydrukować fakturę, zapisać PDF lub utworzyć podobny szkic.",
            ),
            (
                Page::Backup,
                "Zabezpiecz dane",
                "Utwórz kopię ZIP i przechowuj ją w bezpiecznym miejscu poza dyskiem komputera.",
            ),
        ] {
            p = p.child(
                card(t)
                    .p_4()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(heading().child(title))
                            .child(
                                tool(("help", page as usize), Glyph::ArrowUpRight, "Otwórz")
                                    .on_click(cx.listener(move |v, _, w, cx| v.jump(page, w, cx))),
                            ),
                    )
                    .child(caption(t).child(hint)),
            );
        }
        let mut shortcuts = card(t)
            .p_4()
            .gap_2()
            .child(heading().child("Skróty klawiaturowe"));
        for (keys, description) in [
            ("Ctrl + N", "Nowa faktura"),
            ("Ctrl + S", "Zapisz szkic lub zmiany w formularzu"),
            ("Ctrl + P", "Drukuj z podglądu wystawionej faktury"),
            ("Ctrl + F", "Szukaj na liście lub przejdź do faktur"),
            ("Ctrl + K", "Szukaj funkcji"),
            ("Ctrl + ,", "Otwórz ustawienia"),
            ("Esc", "Zamknij okno, wróć lub anuluj edycję"),
            ("Tab / Shift + Tab", "Następne lub poprzednie pole"),
            ("Ctrl + C / X / V", "Kopiuj, wytnij lub wklej"),
            ("Ctrl + Z / Y", "Cofnij lub ponów edycję tekstu"),
        ] {
            shortcuts = shortcuts.child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .w(px(144.))
                            .flex_none()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(keys),
                    )
                    .child(div().flex_1().child(description)),
            );
        }
        p.child(shortcuts)
    }
}

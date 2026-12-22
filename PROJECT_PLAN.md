# Dual Zone Garage — plan projektu

**Wydanie testowe 0.4.0** · Windows x64 · Rust 2024 · GPUI Kit 1.0.0 · GPUI 0.3.0 · SQLite, schemat 4

[Instrukcja użytkownika i kompilacji](README.md) · [Zasady pracy nad kodem](AGENTS.md) · [Testy i wyniki](#testy-i-wyniki) · [Dalsze prace](#dalsze-prace)

## Cel i zakres

Dual Zone Garage to lokalna aplikacja do przygotowywania, wystawiania i wyszukiwania faktur. Działa offline w natywnym oknie Windows. Priorytetem są przewidywalne obliczenia, trwałość danych i prosty przebieg pracy od szkicu do wydruku.

Podstawowy zakres MVP jest zaimplementowany. Wydanie pozostaje testowe. Przed użyciem produkcyjnym trzeba zweryfikować szablon, zakres danych i obliczenia z księgowym. Program nie gwarantuje zgodności podatkowej.

## Funkcje i nawigacja

[Menu i definicje formularzy](src/form.rs) obejmują 11 pozycji. Dwa dodatkowe widoki służą do edycji kontrahenta oraz pozycji katalogowej. Razem daje to 13 widoków objętych testem renderowania.

| Pozycja menu | Zakres w wersji 0.4.0 |
| --- | --- |
| **Pulpit** | Karty sprzedawcy i kolejnego numeru, skróty i do pięciu ostatnich dokumentów ze statusem. |
| **Nowa faktura** | Dane nabywcy, daty, płatność, waluta, status VAT sprzedawcy, uwagi i pozycje ręczne lub z katalogu. Podsumowanie kwot, zapis szkicu i wystawienie po potwierdzeniu. |
| **Historia i szkice** | Zakładki statusu, wyszukiwanie po numerze lub nazwie nabywcy, zakres dat wystawienia z obiema granicami włącznie, edycja i usuwanie szkiców, podgląd faktur, eksport PDF i druk. |
| **Kontrahenci** | Wyszukiwanie, dodawanie, edycja i usuwanie. Powiązanie z dokumentem chroni kontrahenta przed usunięciem. |
| **Usługi i produkty** | Wyszukiwanie i edycja katalogu. Wpis zawiera rodzaj, nazwę, jednostkę, cenę i oznaczenie podatku. W formularzu faktury cena jest traktowana jako netto. |
| **Dane firmy** | Dane sprzedawcy, adres, identyfikatory, dane kontaktowe, rachunek bankowy i logo. |
| **Domyślne wartości** | Waluta, termin i metoda płatności, miejsce wystawienia oraz uwagi dla nowych formularzy. |
| **Numeracja** | Prefiks, wzór numeru, następny licznik i reset miesięczny, roczny lub brak resetu. |
| **Wygląd dokumentu** | Szablony Klasyczny i DZG, widoczność logo i pól sprzedawcy oraz stopka. |
| **Preferencje** | Motyw ciemny, jasny lub systemowy oraz odstępy komfortowe lub kompaktowe. |
| **Kopie zapasowe** | Eksport ZIP, sprawdzenie i odtworzenie kopii po potwierdzeniu oraz otwieranie katalogu danych. |

## Architektura aplikacji

Aplikacja składa się z programu `dualzone-garage` oraz biblioteki `dualzone_garage_lib` w jednym pakiecie Cargo. Interfejs GPUI wywołuje bezpośrednio typowane usługi Rust. [Cargo.toml](Cargo.toml) określa wersję programu i zależności, a [Cargo.lock](Cargo.lock) zawiera dokładne wersje używane do kompilacji.

| Obszar | Pliki i odpowiedzialność |
| --- | --- |
| Uruchomienie | [src/main.rs](src/main.rs) otwiera profil, wczytuje ustawienia, inicjalizuje GPUI Kit i tworzy okno z widokiem `Workspace`. |
| Interfejs | [src/ui.rs](src/ui.rs) zarządza stanem okna, motywem, nawigacją i dialogami. [src/form.rs](src/form.rs) definiuje menu i wspólne formularze. |
| Widoki | [Pulpit](src/ui/dashboard.rs), [kartoteki](src/ui/directory.rs), [edytor faktury](src/ui/editor.rs) oraz [historia, wystawianie i podgląd](src/ui/history.rs). |
| Biblioteka | [src/lib.rs](src/lib.rs) udostępnia [modele](src/models/), [usługi](src/services/), [bazę danych](src/db/) oraz [typ błędu AppError](src/errors.rs). |
| Ustawienia i kartoteki | [settings.rs](src/services/settings.rs) obsługuje konfigurację i logo, a [directories.rs](src/services/directories.rs) kontrahentów i katalog. |
| Faktury | [calculation.rs](src/services/calculation.rs) liczy kwoty, [numbering.rs](src/services/numbering.rs) zarządza serią i licznikiem, a [invoices.rs](src/services/invoices.rs) odpowiada za szkice, walidację, wystawianie i historię. Daty i terminy obsługuje `jiff`. |
| Dokumenty i system Windows | [document.rs](src/services/document.rs) przygotowuje strony A4. [files.rs](src/files.rs) obsługuje operacje na plikach i uruchamia [print.ps1](src/print.ps1). Biblioteka `rfd` udostępnia dialogi systemowe. |
| Dane i kopie | [DatabaseState](src/db/mod.rs) zarządza połączeniem SQLite przez `rusqlite`, blokadą profilu i odzyskiwaniem danych. [backup.rs](src/services/backup.rs) tworzy, sprawdza i odtwarza kopie. |

### System interfejsu od 0.4.0

| Warstwa | Zastosowanie |
| --- | --- |
| [Wygląd](src/ui/design.rs) | Palety ciemna i jasna, motyw systemowy, typografia Segoe UI, odstępy, zaokrąglenia, karty, tabele, statusy, puste listy i ładowanie. |
| [Kontrolki](src/ui/controls.rs) | Przyciski, pola tekstowe i liczbowe, podpowiedzi, wyszukiwanie, listy wyboru, polski kalendarz, zakładki i stronicowanie po 10 wyników. Kwoty i ilości zachowują oryginalny zapis do walidacji przez usługi. |
| [Okno aplikacji](src/ui/shell.rs) | Pasek tytułowy GPUI Kit z obsługą Windows, nawigacja, pasek strony, menu skrótów i powiadomienia. Poniżej 965 pikseli logicznych menu automatycznie przechodzi w tryb ikon. |
| [Edytor](src/ui/editor.rs) | Okno modalne GPUI Kit służy do wyboru kontrahenta lub pozycji. Zamknięcie okna wyboru zachowuje formularz. |
| [Ikona](installer/garage.svg) | Pasek tytułu używa SVG. [Skrypt kompilacji](build.rs) osadza [ICO](installer/garage.ico) z dziesięcioma rozmiarami w EXE przez `embed-resource` i [zasób Windows](installer/garage.rc). Instalator korzysta z tego samego ICO. Ikony kontrolek pochodzą z zestawu Lucide w GPUI Kit. |

### Obsługa okna GPUI

`Workspace` chroni niezapisane formularze przy zmianie widoku i zamykaniu okna. Przed otwarciem dialogu systemowego usuwa fokus z pola, blokuje drugi dialog i uruchamia zadanie w tle. Wynik wraca do widoku w kontekście okna. Stały kursor w `apply_theme` i obsługa dialogów poza wątkiem interfejsu zabezpieczają przed ponownym wejściem w obsługę zdarzeń GPUI na Windows.

Odczyt list odbywa się w tle przez `Workspace::query`. Po zmianie ekranu lub filtrów starszy wynik jest pomijany. `Workspace::operation` korzysta z mechanizmu dialogów, aby w trakcie zapisu, wystawiania lub generowania podglądu zablokować ponowne wywołanie i zamknięcie okna. Po anulowaniu dialogu aplikacja przywraca fokus. Przed zapisem potwierdzonej faktury porównuje zawartość edytora z danymi użytymi do potwierdzenia.

[Diagnostyka](src/diagnostics.rs) zapisuje w profilu wyłącznie czas, wersję i kategorię błędu. Surowe komunikaty i wartości pól pozostają poza dziennikiem.

## Cykl życia faktury

1. **Nowy formularz.** Aplikacja wczytuje domyślne ustawienia. Użytkownik podaje dane nabywcy, status VAT sprzedawcy oraz oznaczenia podatku. Dane rejestrowe i podatkowe wymagają weryfikacji przez użytkownika.
2. **Szkic.** Zapisuje bieżącą treść bez numeru. Można go ponownie otworzyć, zmienić lub usunąć. Wczytanie szkicu zachowuje zapisane dane nabywcy i pozycji, nawet gdy kartoteki zostały później zmienione.
3. **Wystawienie.** Po potwierdzeniu i walidacji aplikacja przydziela numer według daty wystawienia i zapisuje fakturę w jednej transakcji SQLite typu `IMMEDIATE`. Błąd zapisu wycofuje także przydział numeru. Ograniczenia bazy chronią przed duplikatami.
4. **Dokument historyczny.** Migawka JSON obejmuje sprzedawcę, nabywcę, pozycje, ceny, oznaczenia podatku, wyliczone kwoty, logo i wygląd dokumentu. Wyzwalacze SQLite blokują zmianę i usunięcie wystawionej faktury.
5. **Podgląd, PDF i druk.** Wszystkie trzy korzystają z migawki i tego samego układu stron SVG. `svg2pdf` i `pdf-writer` tworzą PDF, a `resvg` renderuje strony do podglądu i druku. Potrzebna jest czcionka Consolas. Druk korzysta z Windows PowerShell, .NET i systemowego okna drukarki.

### Reguły obliczeń

- Aplikacja obsługuje waluty z dwoma miejscami dziesiętnymi. Cena jednostkowa netto i kwoty są wyrażone w groszach (`i64`), a ilość w tysięcznych częściach jednostki. Iloczyny są liczone w `i128` z kontrolą zakresu wyniku.
- Stawka VAT może mieć do dwóch miejsc po przecinku. Kalkulator przyjmuje wartości od 0 do 100% oraz oznaczenia `zw` i `np`. Oznaczenia pozostają zapisane w dokumencie.
- Dla każdej pozycji program zaokrągla netto do grosza od połowy w górę. Od zaokrąglonego netto liczy VAT i stosuje tę samą regułę. Brutto to suma netto i VAT. Sumy dokumentu powstają z zaokrąglonych kwot pozycji.

## Profil i migracje

Instalacja MSI i samodzielny EXE używają tego samego profilu. Blokada pozwala jednej instancji aplikacji korzystać z danego profilu. Odinstalowanie MSI pozostawia dane użytkownika na dysku.

```text
%APPDATA%\pl.dualzonegarage.invoices\
├── errors.log          Opcjonalny dziennik lokalny
├── instance.lock       Blokada profilu
├── data\
│   ├── app.sqlite      Baza danych
│   └── assets\         Zasoby firmy
└── recovery\           Kopie bezpieczeństwa przed odtworzeniem
```

[Mechanizm migracji](src/db/migrations.rs) odczytuje `PRAGMA user_version` i wykonuje kolejne skrypty w transakcjach. Program odrzuca schemat nowszy niż obsługiwany.

| Wersja | Migracja | Zakres |
| --- | --- | --- |
| 1 | [0001_settings.sql](migrations/0001_settings.sql) | Ustawienia, serie numeracji i rejestr przydzielonych numerów |
| 2 | [0002_numbering.sql](migrations/0002_numbering.sql) | Zasady resetowania licznika i ustawienie minimalnego następnego numeru na 1 |
| 3 | [0003_directories.sql](migrations/0003_directories.sql) | Kontrahenci i katalog |
| 4 | [0004_invoices.sql](migrations/0004_invoices.sql) | Szkice, wystawione faktury i ochrona dokumentów |

Przed migracją istniejącego profilu należy zamknąć aplikację i skopiować cały katalog profilu. Przed odtworzeniem ZIP program sprawdza zawartość, sumy kontrolne i spójność bazy. Po potwierdzeniu tworzy kopię bezpieczeństwa. Przy ponownym uruchomieniu potrafi odzyskać dane po przerwanym odtwarzaniu.

## Budowanie i dystrybucja

- [README](README.md) zawiera wymagania środowiska, polecenia Cargo i scenariusz testu interaktywnego. Po pobraniu zależności można uruchomić program przez `cargo run --locked --offline`.
- [Skrypt wydania](installer/build.ps1) uruchamiany w PowerShell 7 kompiluje program w trybie `release`, pobiera WiX 3.14.1 i weryfikuje sumę SHA-256. [Definicja MSI](installer/garage.wxs) używa [ikony aplikacji](installer/garage.ico) i instaluje program dla bieżącego użytkownika.
- W lokalnym katalogu `dist/` powstają `dualzone-garage.exe` i `DualZoneGarage-0.4.0-x64.msi`. Pakiet testowy nie jest podpisany cyfrowo. Ostrzeżenie WiX `ICE91` dotyczy instalacji w profilu użytkownika.
- Git pomija `dist/` i `target/`. Katalog `target/` zawiera odtwarzalne pliki robocze. Po `cargo clean` kolejna kompilacja instalatora ponownie pobiera WiX.
- [Przykładowa faktura PDF](docs/example-invoice.pdf) zawiera dane testowe. [Archiwum Tauri 0.1.0](archive/tauri-0.1.0.zip) zachowuje wcześniejszy kod i dokumentację poza aktywnym procesem budowania.

Zasady wersjonowania i opis zmian zawiera [CHANGELOG.md](CHANGELOG.md). [Windows CI](.github/workflows/ci.yml) sprawdza formatowanie, Clippy, domyślne testy, kompilację oraz zależności w Cargo.lock. Testy z oknem Windows uruchamiamy osobno według [README](README.md).

## Testy i wyniki

Wyniki lokalnych kontroli na Windows x64. Testy bazy i interfejsu korzystały z profili tymczasowych.

| Obszar | Dotychczasowa weryfikacja |
| --- | --- |
| Rust i SQLite | W 0.4.0 przeszły 64 testy domyślne, w tym [testy integracyjne](tests/invoice_flow.rs), oraz kontrole formatowania i Clippy. |
| GPUI | Test `renders_all_pages` objął 13 widoków, pola tekstowe, utratę i odzyskanie fokusu, 40 szybkich przejść, powtórzenie akcji, próbę zamknięcia okna podczas operacji i podgląd dokumentu. Sprawdzono ciemny, jasny i systemowy motyw oraz oba warianty odstępów. |
| Rozmiary okna | Test 0.4.0 objął okno 680 × 440 oraz rozmiary odpowiadające skali 100, 125, 150, 175 i 200% przy Full HD. Test zmieniał dostępną przestrzeń w pikselach logicznych. Zmiana rzeczywistego DPI i przenoszenie okna między ekranami pozostają do sprawdzenia. |
| Zużycie zasobów | W 0.3.0 zebrano dwie pięciosekundowe próbki w kompilacji debug na Windows x64. W spoczynku na pulpicie aplikacji zmierzono 0% CPU i 94,6 MiB pamięci roboczej, a w podglądzie około 0,18% CPU i 116,3–116,6 MiB. Pomiar nie obejmował długotrwałej pracy. |
| Obsługa faktury | W `interactive_invoice` na 0.4.0 wpisano Łódź, dodano usługę z katalogu i anulowano pierwsze potwierdzenie. Pole zachowało tekst, fokus i pozycję przewijania. Po wystawieniu i ponownym otwarciu bazy test potwierdził numer 1/2028 i kwotę 131,97 PLN brutto. |
| Zgodność z 0.2.2 | Na danych testowych sprawdzono odczyt istniejącej bazy i odtworzenie ZIP. Zawartość oraz kwoty były zgodne. Po odtworzeniu kolejna faktura otrzymała numer 2/2028. |
| Zależności | Audyt po aktualizacji nie zgłosił znanych podatności. Ostrzeżenia o braku utrzymania obejmowały `paste`, `rustybuzz`, `ttf-parser`, `zbus_names`, `zvariant` i `zvariant_derive`. Trzy ostatnie nie wystąpiły w drzewie zależności Windows x64. |
| Instalator | Dla 0.4.0 potwierdzono osadzenie dziesięciu rozmiarów ikony, wersję MSI i zgodność sum SHA-256 plików EXE z MSI, `dist/` i kompilacji wydania. WiX zgłosił ICE91 dla instalacji na koncie użytkownika. Instalację, aktualizację, skrót w menu Start i odinstalowanie sprawdzono dotąd tylko dla przejścia z 0.2.1 do 0.2.2. |
| Druk | Druk wirtualny sprawdzono w wersji 0.2.0. Wydruk na fizycznej drukarce pozostaje niezweryfikowany. |

## Dalsze prace

- [ ] Sprawdzić na monitorach z różnym DPI przełączanie okna między ekranami oraz ostrość tekstu i ikon.
- [ ] Sprawdzić instalację, aktualizację i odinstalowanie 0.4.0 na osobnym koncie testowym Windows.

- [ ] Sprawdzić wydruk na fizycznej drukarce w aktualnym wydaniu. Porównać polskie znaki, marginesy i podział stron z podglądem oraz PDF.
- [ ] Przed użyciem produkcyjnym zweryfikować z księgowym zakres danych, szablon i obliczenia na przykładowych dokumentach.

Każdy kolejny etap powinien zakończyć się działającym scenariuszem, testami i aktualizacją odpowiedniej dokumentacji. Przed rozpoczęciem następnego etapu usuń błędy blokujące podstawowy scenariusz.

### Poza zakresem MVP

Osobnego zadania wymagają korekty, KSeF, wysyłka dokumentów, chmura, praca wielu użytkowników, logowanie i role, magazyn, rezerwacje, płatności online, integracje bankowe, rozbudowane raporty, pełna księgowość, JPK, deklaracje podatkowe, wersja mobilna i pobieranie danych z zewnętrznych usług. Projekt nie zakłada kopiowania architektury poprzedniego generatora Python ani migracji jego danych.

## Dokumentacja referencyjna

[GPUI](https://gpui.rs/) · [GPUI Kit 1.0.0](https://docs.rs/gpui-kit/1.0.0/gpui_kit/)

# Dual Zone Garage — plan projektu

**Wydanie testowe 0.10.0** · Windows x64 · Rust 2024 · GPUI Kit 1.0.0 · GPUI 0.3.0 · SQLite, schemat 6

[Instrukcja użytkownika i kompilacji](README.md) · [Architektura](architecture.md) · [Zasady pracy nad kodem](AGENTS.md) · [Testy i wyniki](#testy-i-wyniki) · [Dalsze prace](#dalsze-prace)

## Cel i zakres

Dual Zone Garage to lokalna aplikacja do przygotowywania, wystawiania i wyszukiwania faktur. Działa offline w natywnym oknie Windows. Priorytetem są przewidywalne obliczenia, trwałość danych i prosty przebieg pracy od szkicu do wydruku.

Podstawowy zakres MVP jest zaimplementowany. Wydanie pozostaje testowe. Przed użyciem produkcyjnym trzeba zweryfikować szablon, zakres danych i obliczenia z księgowym. Program nie gwarantuje zgodności podatkowej.

## Funkcje i nawigacja

[Menu i definicje formularzy](src/form.rs) obejmują 10 pozycji, w tym ustawienia otwierane na danych firmy. Cztery pozostałe zakładki ustawień i dwa edytory kartotek dają łącznie 16 widoków.

| Pozycja menu | Zakres w wersji 0.10.0 |
| --- | --- |
| **Pulpit** | Firma i data, szybkie tworzenie faktury, miesiąc, rok lub cały okres, liczba faktur, kwoty netto, VAT i brutto według waluty. Liczba szkiców, ostatnie dokumenty i czas eksportu są niezależne od okresu. |
| **Nowa faktura** | Dane stron, podpowiedzi i zapis nabywcy, kalendarz, skróty płatności i katalog. Pozycje można opisać, skopiować, przestawić i objąć rabatem. Formularz pokazuje błędy przy polach, sumy według stawek VAT i stan autozapisu. Uwagi trafiają do podglądu bez numeru oraz na wystawioną fakturę. |
| **Faktury** | Wyszukiwanie i sortowanie, filtry dat, nabywcy i waluty, podgląd A4 z miniaturami, zapis PDF z sugerowaną nazwą, druk w kolorze lub skali szarości oraz utworzenie nowego szkicu z odświeżonymi datami. |
| **Wersje robocze** | Osobna lista szkiców, domyślnie od ostatniego zapisu. Wyszukiwanie, edycja, usuwanie po potwierdzeniu i dostęp do szkiców odzyskanych po awarii. |
| **Kontrahenci** | Wyszukiwanie po nazwie, NIP, adresie i kontakcie, ostrzeżenie o podobnym wpisie, szczegóły i powiązane dokumenty. Powiązanie chroni wpis przed usunięciem. |
| **Usługi i produkty** | Filtry rodzaju, sortowanie, edycja i duplikowanie. Wpis zawiera nazwę, rodzaj, jednostkę, cenę netto i oznaczenie podatku. |
| **Kopie zapasowe** | Ręczne i automatyczne ZIP, wybór katalogu, częstotliwości i limitu, historia, ostatnia poprawna kopia, kontrola bazy i odtworzenie po sprawdzeniu zawartości oraz potwierdzeniu. |
| **Ustawienia** | Dane firmy i logo, domyślne wartości, podgląd trzech dostępnych numerów i potwierdzanie zmian serii, szablony Classic, Modern i Dual Zone Garage oraz personalizacja. W czterech zakładkach poza danymi firmy można przywrócić wartości domyślne i zapisać zmiany. |
| **Pomoc** | Instrukcje ze skrótami do właściwych ekranów. |
| **O aplikacji** | Wersja, platforma i informacje o pracy lokalnej. |

### Pierwsze uruchomienie w 0.10.0

[Kreator](src/ui/setup.rs) obejmuje powitanie, dane firmy, logo i wygląd, domyślne wartości dokumentu, numerację, kopie oraz podsumowanie. Działa poza zwykłym menu i korzysta z istniejących formularzy. Przejście dalej wymaga poprawnego zapisu. Powrót i zamknięcie okna chronią wprowadzone zmiany.

- Nowo utworzona baza uruchamia powitanie. Przy istniejącej bazie bez zapisanego kroku aplikacja otwiera pulpit. Krok zapisuje się przy zwykłym zamknięciu programu. Ukończenie i odłożenie konfiguracji prowadzą do pulpitu.
- Przywrócenie ZIP z pierwszego ekranu przechodzi przez kontrolę archiwum, potwierdzenie, porównanie odcisku i kopię bezpieczeństwa. Po odtworzeniu aplikacja wczytuje firmę i przechodzi do lokalnego harmonogramu. Logo oraz harmonogram zapisują się niezależnie od formularzy.

### Ergonomia w 0.9.0

- [Skróty](src/ui/shortcuts.rs) obsługują nową fakturę, zapis szkicu lub zmian, wydruk wystawionego dokumentu z podglądu, wyszukiwanie i ustawienia. Wyszukiwarka funkcji obejmuje menu, zakładki ustawień i dodawanie wpisów w kartotekach. [Lista skrótów](README.md#skróty-klawiaturowe) jest też dostępna w Pomocy.
- Enter w polu wyszukiwania funkcji lub wyboru z kartoteki otwiera pierwszy wynik. Tab i Shift + Tab zmieniają fokus także w polach wielowierszowych. Esc uwzględnia otwarty dialog, podgląd i ochronę niezapisanych zmian. Edycję tekstu, schowek, cofanie i ponawianie obsługują kontrolki GPUI Kit.
- [Stan widoku](src/ui/view.rs) przechowuje rozmiar i położenie okna, maksymalizację i zwinięcie menu. Jeżeli zabraknie przypisanego monitora, aplikacja korzysta z widocznego obszaru ekranu. Strona listy i przewinięcie są odtwarzane w tej samej sesji.
- [Zapis ustawień](src/services/view.rs) zachowuje ostatnie zastosowane filtry i sortowanie osobno dla faktur, szkiców, kontrahentów i katalogu. Zapis następuje w tle przy zamykaniu okna. Tekst filtrów może zawierać dane klienta. Plik pozostaje poza ZIP, a po odtworzeniu kopii program resetuje filtry.
- Rejestr sprawdza numeryczne fragmenty numeru lub nazwy nabywcy w SQLite. Wyszukiwanie tekstowe zachowuje polskie znaki i rozróżnienie między fakturą a szkicem. Przy zapisie, wystawianiu, eksporcie oraz druku z podglądu widać nazwę wykonywanej operacji.

## Architektura aplikacji

Aplikacja składa się z programu `dualzone-garage` oraz biblioteki `dualzone_garage_lib` w jednym pakiecie Cargo. Interfejs GPUI wywołuje bezpośrednio typowane usługi Rust. [Cargo.toml](Cargo.toml) określa wersję programu i zależności, a [Cargo.lock](Cargo.lock) zawiera dokładne wersje używane do kompilacji.

| Obszar | Pliki i odpowiedzialność |
| --- | --- |
| Uruchomienie | [src/main.rs](src/main.rs) otwiera profil, wczytuje ustawienia, inicjalizuje GPUI Kit i tworzy okno z widokiem `Workspace`. |
| Interfejs | [src/ui.rs](src/ui.rs) zarządza stanem okna, motywem, nawigacją i dialogami. [src/form.rs](src/form.rs) definiuje menu i wspólne formularze. |
| Widoki | [Pulpit](src/ui/dashboard.rs), [kartoteki](src/ui/directory.rs), [edytor faktury](src/ui/editor.rs), [historia i wystawianie](src/ui/history.rs), [podgląd A4](src/ui/history/preview.rs) oraz [ustawienia i pomoc](src/ui/preferences.rs). |
| Biblioteka | [src/lib.rs](src/lib.rs) udostępnia [modele](src/models/), [usługi](src/services/), [bazę danych](src/db/) oraz [typ błędu AppError](src/errors.rs). |
| Ustawienia i kartoteki | [settings.rs](src/services/settings.rs) obsługuje konfigurację i logo, a [directories.rs](src/services/directories.rs) kontrahentów i katalog. |
| Faktury | [calculation.rs](src/services/calculation.rs) liczy kwoty, [numbering.rs](src/services/numbering.rs) zarządza serią i licznikami okresów, a [invoices.rs](src/services/invoices.rs) odpowiada za szkice, walidację, wystawianie i podgląd roboczy. [register.rs](src/services/register.rs) obsługuje podsumowania i listy dokumentów. Gdy pola wyszukiwania tekstowego są puste, SQLite zwraca jedną stronę. Przy wyszukiwaniu usługa porównuje tekst z obsługą polskich liter i gromadzi wyniki tylko dla wybranej strony. Daty i terminy obsługuje `jiff`. |
| Autozapis | [autosave.rs](src/ui/autosave.rs) planuje zapis w tle i wyświetla stan w edytorze. [recovery.rs](src/services/recovery.rs) przechowuje jedną kopię na profil. Po uzyskaniu dostępu do bazy sprawdza aktualność zlecenia, aby spóźniony zapis nie przywrócił odrzuconych zmian. |
| Dokumenty i system Windows | [document.rs](src/services/document.rs) renderuje strony A4 według [nowego układu](src/services/document/layout.rs) lub [układu starszych faktur](src/services/document/legacy.rs). [files.rs](src/files.rs) obsługuje operacje na plikach i uruchamia [print.ps1](src/print.ps1). Biblioteka `rfd` udostępnia dialogi systemowe. |
| Dane i kopie | [DatabaseState](src/db/mod.rs) zarządza połączeniem SQLite przez `rusqlite`, blokadą profilu i odzyskiwaniem danych. [backup.rs](src/services/backup.rs) tworzy, sprawdza i odtwarza kopie. [Harmonogram](src/services/backup/schedule.rs) korzysta z [modeli](src/models/backup.rs) i działa w tle niezależnie od [widoku kopii](src/ui/backups.rs). |

### System interfejsu od 0.4.0

| Warstwa | Zastosowanie |
| --- | --- |
| [Wygląd](src/ui/design.rs) | Palety ciemna i jasna, motyw systemowy, typografia Segoe UI, odstępy, zaokrąglenia, karty, tabele, statusy, puste listy i ładowanie. |
| [Kontrolki](src/ui/controls.rs) | Przyciski, pola tekstowe i liczbowe, podpowiedzi, wyszukiwanie, listy wyboru, polski kalendarz, zakładki i stronicowanie po 10 wyników. Kwoty i ilości zachowują oryginalny zapis do walidacji przez usługi. |
| [Okno aplikacji](src/ui/shell.rs) | Pasek tytułowy GPUI Kit z obsługą Windows, nawigacja, pasek strony, menu skrótów i powiadomienia. Poniżej 965 pikseli logicznych menu automatycznie przechodzi w tryb ikon. |
| [Edytor](src/ui/editor.rs) | Okno modalne GPUI Kit służy do wyboru kontrahenta lub pozycji. Zamknięcie okna wyboru zachowuje formularz. W opisach i uwagach Tab oraz Shift+Tab zmieniają aktywną kontrolkę bez wprowadzania wcięć. |
| [Ikona](installer/garage.svg) | Pasek tytułu używa SVG. [Skrypt kompilacji](build.rs) osadza [ICO](installer/garage.ico) z dziesięcioma rozmiarami w EXE przez `embed-resource` i [zasób Windows](installer/garage.rc). Instalator korzysta z tego samego ICO. Ikony kontrolek pochodzą z zestawu Lucide w GPUI Kit. |

### Obsługa okna GPUI

`Workspace` chroni niezapisane formularze przy zmianie widoku i zamykaniu okna. Przed otwarciem dialogu systemowego usuwa fokus z pola, blokuje drugi dialog i uruchamia zadanie w tle. Wynik wraca do widoku w kontekście okna. Stały kursor w `apply_theme` i obsługa dialogów poza wątkiem interfejsu zabezpieczają przed ponownym wejściem w obsługę zdarzeń GPUI na Windows.

Odczyt list odbywa się w tle przez `Workspace::query`. Po zmianie ekranu lub filtrów starszy wynik jest pomijany. `Workspace::operation` korzysta z mechanizmu dialogów, aby w trakcie zapisu, wystawiania lub generowania podglądu zablokować ponowne wywołanie i zamknięcie okna. Po anulowaniu dialogu aplikacja przywraca fokus. Przed zapisem potwierdzonej faktury porównuje zawartość edytora z danymi użytymi do potwierdzenia.

[Diagnostyka](src/diagnostics.rs) zapisuje w profilu wyłącznie czas, wersję i kategorię błędu. Surowe komunikaty i wartości pól pozostają poza dziennikiem.

## Cykl życia faktury

1. **Nowy formularz.** Aplikacja wczytuje domyślne ustawienia. Użytkownik podaje dane nabywcy, status VAT sprzedawcy oraz oznaczenia podatku. Dane rejestrowe i podatkowe wymagają weryfikacji przez użytkownika.
2. **Szkic.** Zapisuje bieżącą treść bez numeru. Można go ponownie otworzyć, zmienić lub usunąć. Wczytanie szkicu zachowuje zapisane dane nabywcy i pozycji, nawet gdy kartoteki zostały później zmienione.
3. **Kopia awaryjna.** Edytor zleca autozapis po około 0,9 s bez zmian lub po około 4 s ciągłej edycji. Po awarii aplikacja przenosi ostatnią udaną kopię do osobnego szkicu i pokazuje jego identyfikator na pulpicie. Poprzedni ręczny zapis pozostaje dostępny. Potwierdzone odrzucenie zmian usuwa kopię.
4. **Wystawienie.** Po potwierdzeniu i walidacji aplikacja przydziela numer według daty wystawienia i zapisuje fakturę w jednej transakcji SQLite typu `IMMEDIATE`. Ręczny zapis szkicu i wystawienie usuwają powiązaną kopię awaryjną w tej samej transakcji co zapis dokumentu. Przy błędzie kopia zostaje, a przydział numeru jest wycofywany. Ograniczenia bazy chronią przed duplikatami.
5. **Dokument historyczny.** Migawka JSON obejmuje sprzedawcę, nabywcę, pozycje z opisami, ceny, rabaty, dodatkowe uwagi, oznaczenia podatku, wyliczone kwoty, logo i wygląd dokumentu. Wyzwalacze SQLite blokują zmianę i usunięcie wystawionej faktury.
6. **Podgląd, PDF i druk.** Wszystkie trzy korzystają z migawki i tego samego układu stron SVG. `svg2pdf` i `pdf-writer` tworzą PDF z tekstem, a `resvg` renderuje obrazy do podglądu i druku. Zapis PDF oraz druk są dostępne po wystawieniu faktury.

### Dokumenty A4 od 0.7.0

- Migawka zawiera wersję układu `A4V1`, ustawienia wyglądu i logo. Brak wersji oznacza `Legacy` i zachowuje dotychczasowe renderowanie z czcionką Consolas. W ustawieniach sprzed aktualizacji wartość `modern` oznacza dawną opcję DZG. Nowy zapis ustawień rozróżnia Modern oraz Dual Zone Garage. Nie zmieniamy historycznych migawek ani schematu SQLite.
- Classic, Modern i Dual Zone Garage używają dołączonych czcionek Lato Regular i Bold na [licencji SIL OFL](assets/fonts/OFL.txt). Bezpośrednie użycie obecnej już w Cargo.lock biblioteki `ttf-parser` pozwala mierzyć szerokość tekstu przed podziałem wierszy. Układ zachowuje proporcje logo, rozdziela dane stron, wyrównuje kwoty do prawej i powtarza nagłówki nad dalszymi pozycjami. Każda strona ma numer i liczbę stron.
- Podgląd wczytuje bieżącą stronę i grupę do czterech miniatur. Zmiana strony zachowuje tryb dopasowania lub powiększenie. Dostępne są dopasowanie do szerokości, widok całej strony, 100% i regulacja w zakresie 10–200%.
- Nazwa PDF pochodzi z numeru faktury z zastąpieniem niedozwolonych znaków. Druk korzysta z Windows PowerShell, .NET i systemowego okna drukarki. Podgląd pozwala wybrać raster 150 lub 300 dpi w kolorze albo skali szarości. Skrót z listy stosuje kolor i 300 dpi. Skrypt wybiera pionowe A4, jeżeli drukarka obsługuje ten format, i dopasowuje stronę do obszaru wydruku.

### Płatność i numeracja

- Do wyboru są przelew, gotówka, karta i BLIK. Skróty terminów obliczają datę płatności w dniu wystawienia lub po 7, 14 albo 30 dniach. Oba pola można uzupełnić ręcznie. Po zmianie daty wystawienia trzeba sprawdzić termin ponownie.
- Wzór zawiera dokładnie jeden znacznik `{counter}`. Reset roczny wymaga `{year}`, a miesięczny także `{month}`. Prefiks można wstawić przez `{prefix}`. Ustawienia pokazują trzy dostępne numery dla bieżącej daty i liczbę pominiętych kolizji. Zmiana numeracji wymaga potwierdzenia.
- Podgląd nie zajmuje numeru. Przy wystawieniu o okresie decyduje data wystawienia. Powrót do wcześniejszego miesiąca lub roku korzysta z jego licznika. Jeżeli nie ma zapisanego licznika danego okresu, program nadal pomija numery już przydzielone.

### Reguły obliczeń

- Aplikacja obsługuje waluty z dwoma miejscami dziesiętnymi. Cena jednostkowa netto i kwoty są wyrażone w groszach (`i64`), a ilość w tysięcznych częściach jednostki. Iloczyny są liczone w `i128` z kontrolą zakresu wyniku.
- Stawka VAT może mieć do dwóch miejsc po przecinku. Kalkulator przyjmuje wartości od 0 do 100% oraz oznaczenia `zw` i `np`. Zestawienie łączy równoważne zapisy stawki, np. `23` i `23,00%`. Grupy `0%`, `zw` i `np` pozostają osobne.
- Pusty rabat oznacza 0%. Rabat od 0 do 100% z dokładnością do dwóch miejsc dziesiętnych pomniejsza iloczyn ilości i ceny netto przed zaokrągleniem.
- Dla każdej pozycji program zaokrągla netto do grosza od połowy w górę. Od zaokrąglonego netto liczy VAT i stosuje tę samą regułę. Brutto to suma netto i VAT. Sumy dokumentu powstają z zaokrąglonych kwot pozycji.

## Profil i migracje

Instalacja MSI i samodzielny EXE używają tego samego profilu. Blokada pozwala jednej instancji aplikacji korzystać z danego profilu. Odinstalowanie MSI pozostawia dane użytkownika na dysku.

```text
%APPDATA%\pl.dualzonegarage.invoices\
├── errors.log          Opcjonalny dziennik lokalny
├── last-export.utc     Opcjonalny czas eksportu ZIP od 0.5.0
├── instance.lock       Blokada profilu
├── view.json           Krok kreatora, układ okna, stan menu, filtry i sortowanie
├── backups.json        Harmonogram i historia na tym komputerze
├── backups\            Domyślny katalog automatycznych ZIP
├── work\               Katalogi robocze wydruku i kopii
├── data\
│   ├── app.sqlite      Baza danych
│   └── assets\         Zasoby firmy
└── recovery\           Kopie sprzed migracji i odtworzenia
```

[Mechanizm migracji](src/db/migrations.rs) odczytuje `PRAGMA user_version` i wykonuje wszystkie oczekujące skrypty w jednej transakcji. Program odrzuca schemat nowszy niż obsługiwany.

| Wersja | Migracja | Zakres |
| --- | --- | --- |
| 1 | [0001_settings.sql](migrations/0001_settings.sql) | Ustawienia, serie numeracji i rejestr przydzielonych numerów |
| 2 | [0002_numbering.sql](migrations/0002_numbering.sql) | Zasady resetowania licznika i ustawienie minimalnego następnego numeru na 1 |
| 3 | [0003_directories.sql](migrations/0003_directories.sql) | Kontrahenci i katalog |
| 4 | [0004_invoices.sql](migrations/0004_invoices.sql) | Szkice, wystawione faktury i ochrona dokumentów |
| 5 | [0005_document_order.sql](migrations/0005_document_order.sql) | Kolejność zapisów dokumentów i indeksy dla pulpitu oraz historii kontrahenta |
| 6 | [0006_draft_recovery.sql](migrations/0006_draft_recovery.sql) | Kopia edytowanego szkicu w `draft_recovery` i liczniki w `period_counters`. Migracja przenosi licznik ostatniego znanego okresu. |

Nowe zapisy otrzymują rosnącą wartość `revision` w tej samej operacji co zapis dokumentu. Starsze wpisy z wartością 0 są porządkowane według identyfikatora. Znacznik eksportu jest przechowywany poza przywracaną bazą i nie potwierdza dostępności pliku ZIP.

**Wersja 0.5.0 nie otworzy bazy po migracji do schematu 6.** Przed migracją istniejącego profilu należy zamknąć aplikację i skopiować cały katalog profilu. Przed odtworzeniem ZIP program sprawdza zawartość, sumy kontrolne i spójność bazy. Po potwierdzeniu tworzy kopię bezpieczeństwa. Przy ponownym uruchomieniu potrafi odzyskać dane po przerwanym odtwarzaniu.

### Zabezpieczenia od 0.8.0

- Program sprawdza termin kopii po uruchomieniu, a następnie co minutę podczas pracy. Dostępne są odstępy 1, 24 lub 168 godzin i wyłączenie harmonogramu. Domyślnie kopia powstaje co dobę. Brak wybranego dysku powoduje komunikat i ponowienie próby.
- Program przechowuje 3, 7, 14 albo 30 poprawnych automatycznych kopii w aktywnym katalogu. Domyślny limit to 7. Usuwanie starszych plików wymaga opublikowania kolejnego ZIP, wpisu w historii, zgodnej ścieżki oraz odcisku archiwum. Kopie ręczne i bezpieczeństwa pozostają poza limitem.
- Historia zawiera do 200 wpisów. Podczas jej wczytywania program szuka najnowszego dostępnego pliku zgodnego z zapisanym odciskiem. Przycisk **Sprawdź** weryfikuje pełną zawartość ZIP. Podgląd przed odtworzeniem pokazuje rozmiar, wersję, liczbę plików, dokumentów i wpisów kartotek. Sprawdzenie bazy obejmuje SQLite, relacje, schemat, wyzwalacze, indeksy, ustawienia, logo i spójność dokumentów.
- Przed migracją profilu ze schematu 1–5 powstaje ZIP w `recovery\`. Program wykonuje próbę migracji w rozpakowanej kopii. Dopiero po weryfikacji rozpoczyna zmianę aktywnej bazy. Wersje od 0.6.0 do 0.10.0 używają schematu 6.
- ZIP w formacie 1 przenosi bazę i zasoby firmy. Ustawienia harmonogramu i historię program zapisuje poza archiwum. [Instrukcja przenoszenia i odzyskiwania](README.md#przenoszenie-danych-i-odzyskiwanie) obejmuje również przypadek, w którym uszkodzenie uniemożliwia uruchomienie programu.
- Eksport ZIP i PDF nie zastępuje już istniejącego pliku. ZIP otrzymuje wolną nazwę z kolejnym sufiksem, a PDF wymaga wyboru wolnej nazwy. Przy uruchomieniu po awarii program sprząta oznaczone katalogi robocze dopiero po uzyskaniu blokady profilu.

## Budowanie i dystrybucja

[Instrukcja uruchomienia](README.md#kompilacja-i-testy) obejmuje środowisko Rust, kontrole Cargo oraz dodatkowe testy pulpitu. [Architektura wydania](architecture.md#6-wydanie-i-infrastruktura) opisuje granice komponentów.

1. Numer wersji w [Cargo.toml](Cargo.toml) jest źródłem metadanych Windows, wersji MSI i nazwy pakietu. [Skrypt PowerShell 7](installer/build.ps1) kompiluje EXE z `+crt-static`, sprawdza SHA-256 WiX 3.14.1 i buduje [polski interfejs instalatora](installer/interface.wxs).
2. Pakiet [MSI](installer/garage.wxs) instaluje pliki oraz skrót Start na bieżącym koncie. Pole wyboru na ekranie startowym umożliwia dodanie skrótu na pulpicie. Przy instalacji cichej służy do tego `DESKTOPSHORTCUT=1`. Zmiana wydania zachowuje identyfikator aktualizacji. Wykrycie działającego procesu przerywa operację przed usunięciem dotychczasowej instalacji. Odinstalowanie nie obejmuje danych w profilu.
3. Podpisywanie jest opcjonalne. Parametry `-SigningThumbprint` i `-TimestampUrl` wymagają certyfikatu do podpisywania kodu z kluczem prywatnym w magazynie bieżącego użytkownika, narzędzia `signtool.exe` w PATH i usługi znakowania czasem RFC 3161 przez HTTPS. Weryfikacja podpisu następuje osobno dla EXE i MSI. Nie umieszczaj certyfikatów ani kluczy w repozytorium.
4. [Kontrola pakietu](installer/verify.ps1) sprawdza wersje, architekturę, importy środowiska MSVC, kolejność akcji, sumy SHA-256 i zgodność rozpakowanego EXE. W `dist/` pozostają `dualzone-garage.exe`, `DualZoneGarage-0.10.0-x64.msi` oraz `SHA256SUMS.txt`. Lokalne pakiety archiwalne w `archive/windows/` i wyniki kompilacji w `target/` są poza Git. [Archiwum Tauri](archive/tauri-0.1.0.zip) ma znaczenie historyczne.
5. [Test instalatora](installer/test.ps1) uruchamiaj na pustym koncie testowym. Bez argumentów tworzy pakiet kontrolny z niższym numerem MSI. Parametr `-PreviousMsi` przyjmuje ścieżkę zaufanego wcześniejszego pakietu. Parametr `-Launch` dodaje uruchomienie obu wariantów programu, weryfikację stanu kreatora, ochrony działającego procesu i odcisku bazy po usunięciu programu.
6. [Windows CI](.github/workflows/ci.yml) dla gałęzi i zgłoszeń zmian sprawdza Rust, buduje pakiety i testuje instalację. Osobne zadanie audytuje cały `Cargo.lock`. Wypchnięcie tagu w formacie `vX.Y.Z` po udanych kontrolach uruchamia publikację. Numer musi odpowiadać Cargo i jednej sekcji [historii zmian](CHANGELOG.md). Zadanie powtarza budowanie i testy pakietów przed utworzeniem GitHub Release z MSI, EXE i sumami. Wydania `v0.*` otrzymują oznaczenie wstępne.

Przykłady z [testów dokumentów](tests/document_output.rs) uruchamianych z `DZ_TEST_PDF=1` trafiają do `target/document-output/`. W [README](README.md) zamieszczono rzeczywiste widoki aplikacji z profilu demonstracyjnego oraz [przykładową fakturę PDF](docs/example-invoice.pdf).

**Test na czystym pulpicie.** Po zbudowaniu wydania można przygotować [Windows Sandbox](installer/sandbox.ps1) poleceniem `./installer/test.ps1 -PrepareSandbox`. Dla próby z rzeczywistym pakietem archiwalnym podaj również `-PreviousMsi ./archive/windows/DualZoneGarage-0.9.0-x64.msi`. Na tym etapie nie dochodzi do instalacji. Otworzenie wygenerowanego pliku WSB uruchamia próbę w środowisku gościa. Skrypt sprawdza sumy obu plików wydania, identyfikatory produktu i kolejność wersji. Logi pozostają w katalogu tymczasowym testowego konta. Przy błędzie przejrzyj je przed zamknięciem środowiska.

**WiX ICE91.** Katalog docelowy zależy od użytkownika. Instalator jest przeznaczony wyłącznie dla bieżącego konta i nie oferuje instalacji dla wszystkich użytkowników. Ostrzeżenie pozostaje widoczne w logu. Zmiana zakresu instalacji wymaga ponownej oceny komponentów i ścieżek.

## Testy i wyniki

### Weryfikacja 0.10.0 na Windows x64 · 28 grudnia 2026

| Obszar | Wynik |
| --- | --- |
| Rust | `cargo fmt --check`, obie kontrole Clippy oraz `cargo build --locked` przeszły. `cargo test --locked` dało 105 zaliczeń i trzy domyślnie pomijane scenariusze. Wszystkie trzy uruchomiono osobno. Cztery testy dokumentów przeszły także z eksportem 6 plików PDF i 9 obrazów PNG. |
| Profile i kopie | Przeszły testy widoku (2), bazy (7), kopii (20) i `data_safety` (8). Są wliczone w zestaw domyślny. Przetestowano także starszy profil bez kroku konfiguracji. |
| GPUI | Na profilach tymczasowych przy 1200 × 820 i 680 × 440 sprawdzono 7 kroków, cofanie, błędne dane, przywrócenie ZIP z innego profilu, pozostawienie kopii bezpieczeństwa i powrót na pulpit. Dodatkowo 16 widoków w trzech motywach i obu gęstościach. |
| Interakcja i wydajność | `interactive_invoice` przeszedł na profilu tymczasowym. Sprawdzono polskie znaki, katalog, dwie strony podglądu, powrót do pola i przewinięcia po anulowaniu oraz zapis faktury 1/2028 na 131,97 PLN brutto. `large_register_and_pdf` przeszedł do 100 tys. dokumentów. |
| EXE | Trzy uruchomienia bez narzędzi programistycznych w PATH na tym samym profilu tymczasowym. Program wznowił drugi krok i po odłożeniu konfiguracji otworzył pulpit. Importy nie zawierały dynamicznego środowiska Visual C++. |
| MSI | Zweryfikowano wersję 0.10.0, sumy, zgodność EXE, kolejność akcji oraz w podglądzie Windows Installer wygląd powitania, postępu i zakończenia. Naprawiono nieczytelny tekst na jasnej bitmapie w ciemnym motywie. W głównym pakiecie WiX pozostało ICE91. |
| Pakiety pomocnicze | Na odizolowanych ścieżkach i z osobnymi identyfikatorami MSI powtórzono cykl instalacji, aktualizacji i usuwania w Windows PowerShell 5.1 z PATH ograniczonym do katalogów systemowych. Ostrzeżenia ICE48 i ICE57 dotyczyły tylko tych pakietów. Sprawdzono generowanie WSB z pakietem archiwalnym i kontrolnym, pięć plików, ich sumy i ustawienia izolacji. Skrypt odrzucił błędną sumę i identyczną wersję bazową. |
| Windows Sandbox | Czysty Windows x64, kompilacja 26100, lokalne konto gościa, Windows PowerShell 5.1, bez sieci i narzędzi programistycznych. Pierwszą próbę z folderu udostępnionego przerwano w trakcie sprawdzania MSI. W nowej sesji skopiowano zestaw na dysk gościa i potwierdzono sumy SHA-256. Windows Installer poświęcił ok. 120 s na sprawdzenie pierwszego MSI. Instalacja bez skrótu na pulpicie, start aplikacji i zachowanie bazy po usunięciu programu przeszły pomyślnie. |
| Uruchomienie i aktualizacja | Zarówno program z MSI, jak i samodzielny EXE zapisały krok powitalny kreatora. Potwierdzono ikonę na pasku zadań. Instalator zatrzymał aktualizację przy uruchomionym programie. Po zamknięciu okna Windows Installer zastąpił wpis 0.9.0 wpisem 0.10.0. Zainstalowany EXE był zgodny z wydaniem. Skróty w menu Start i na pulpicie prowadziły do tego pliku, a suma SHA-256 obu ikon odpowiadała `installer/garage.ico`. |
| Ochrona danych i odinstalowanie | Wszystkie siedem operacji MSI zakończyło się oczekiwanym wynikiem. Dzienniki potwierdziły przyczynę obu odmów z kodem 1603 (otwarty program oraz próba cofnięcia wersji). Po odinstalowaniu usunięto EXE, skróty i wpisy instalacji. Pozostały profil i zapisany krok kreatora. Suma SHA-256 testowej bazy przed aktualizacją, po niej i po odinstalowaniu była identyczna. Pełny scenariusz w Sandbox trwał około 10 minut. |
| Audyt | Po aktualizacji `zbus` i `zbus_macros` do [5.19.1 z poprawką RUSTSEC-2026-0724](https://github.com/RustSec/advisory-db/commit/9cf119a0fb78a6366f6b65fe71e6a8bdee3d52e8) pełny audyt 844 zależności przeszedł bez zgłoszonych podatności. Pozostało sześć ostrzeżeń o braku utrzymania. Wśród 504 pakietów dla Windows x64 nie ma `zbus`. Trzy ostrzeżenia dotyczą tej platformy (`paste`, `rustybuzz`, `ttf-parser`). Ponowne sprawdzenie kompilacji wydania potwierdziło identyczną sumę SHA-256 EXE w kompilacji Cargo, w MSI i w `dist/`. |
| Dystrybucja | [Wydanie testowe v0.10.0](https://github.com/KamilllSZCZ/DZG-invoice-GPUI/releases/tag/v0.10.0) obejmuje MSI, samodzielny EXE oraz `SHA256SUMS.txt`. Pakiety są niepodpisane z powodu braku certyfikatu do podpisywania kodu. `actionlint` i lokalna próba odczytu notatek wydania przeszły. Niezgodny tag odrzucono. |

### Weryfikacja 0.9.0 na Windows x64 · 27 grudnia 2026

Wszystkie próby z danymi wykonano na odrębnych profilach testowych. [Instrukcje uruchomienia](README.md#weryfikacja) rozdzielają standardowe testy Cargo, testy pulpitu i pomiary wydajności.

| Obszar | Wynik |
| --- | --- |
| Rust i SQLite | Przeszły 104 testy domyślne, w tym 63 testy biblioteki, 10 aplikacji, 8 bezpieczeństwa danych, 4 dokumentów i 19 obiegu faktur. Powiodły się też `cargo fmt --check`, obie kontrole Clippy, `cargo build --locked` i osobne uruchomienie `data_safety`. Trzy domyślnie pomijane testy wykonano osobno. |
| GPUI | Test `renders_all_pages` objął 16 widoków, trzy motywy, dwa warianty odstępów i sześć rozmiarów okna, w tym 680 × 440. Pozostałe odpowiadały skali 100, 125, 150, 175 i 200% przy Full HD. W osobnej próbie anulowanie natywnego dialogu zachowało tekst, fokus i przewinięcie. Po symulacji awarii odczytano ostatnią edycję. |
| Klawiatura i dostępność | Przeszły próby wyszukiwania funkcji, Enter i Esc w oknie wyboru, powrotu do filtrów, zmiany ekranu, zapisu szkicu, Tab i Shift + Tab w opisach, cofania, ponawiania oraz kopiowania, wycinania i wklejania tekstu „ŁÓDŹ”. Sprawdzono kontrast palet, etykiety pól i akcji w Windows UI Automation oraz komunikat Ctrl + P poza podglądem. |
| Wystawienie | W `interactive_invoice` sprawdzono szkic z pięcioma stronami, ostatnią stronę, oba tryby dopasowania, powrót przez Esc i zachowanie formularza po odmowie. Po wystawieniu odczytano z bazy fakturę 1/2028 z dwiema pozycjami na 131,97 PLN brutto. |
| Zamykanie | Pierwsza próba ujawniła panikę AccessKit przy zamykaniu z aktywnym polem mimo kodu wyjścia 0. Przy zamykaniu aplikacja nie przywraca już fokusu do tego pola. Gdy działa technologia asystująca, okno pozostaje dostępne przez 650 ms na obsługę zdarzeń Windows. Po poprawce test przeszedł, w tym kontrola strumienia błędów i zapisu ustawień okna. |
| Ponowne uruchomienie | EXE odtworzył okno 1050 × 768 w punkcie (95, 58), zwinięte menu i filtr „Łódź 2028”. Po wybraniu „Wyczyść” zapisano pusty filtr i domyślne sortowanie faktur według daty. Test jednostkowy sprawdził również brak monitora i ujemne współrzędne. |
| Pakiet Windows | Zweryfikowano wersję 0.9.0 w MSI i zgodność SHA-256 trzech kopii EXE z kompilacji, `dist/` i MSI. WiX zgłosił ICE91 dla instalacji na koncie użytkownika. Ponowna kompilacja po aktualizacji `Cargo.lock` dała identyczny EXE. |
| Audyt RustSec | Weryfikacja 0.9.0 wykazała [RUSTSEC-2026-0724](https://github.com/RustSec/advisory-db/blob/main/crates/zbus/RUSTSEC-2026-0724.md) w dwóch wersjach `zbus`. Zaktualizowano gałąź 6.3.0 do 6.9.0. Audyt nadal zgłaszał `zbus 5.19.0`, którego wymagały zależności GPUI dla Linuksa i FreeBSD. Próba z GPUI Kit 1.1.0 także pozostawiła tę zależność. Poprawkę dla gałęzi 5.x uwzględniono w 0.10.0. |
| Zakres ostrzeżeń | `cargo metadata --locked --all-features --filter-platform x86_64-pc-windows-msvc --format-version 1` i `cargo tree` potwierdziły brak obu wersji `zbus` w kompilacji Windows. Z sześciu ostrzeżeń o braku utrzymania trzy dotyczą zależności Windows (`paste`, `rustybuzz`, `ttf-parser`). Pozostałe dotyczą `zbus_names`, `zvariant` i `zvariant_derive` poza tym celem. |

### Pomiary 0.9.0

Komputer referencyjny pracował pod kontrolą Windows 11 Pro x64, kompilacja 26300. Procesor AMD Ryzen 5 9600X ma 12 wątków logicznych. System udostępniał ok. 31 GiB RAM. Próby GPUI i rejestru wykonano w profilu testowym Cargo bez optymalizacji, a start i bezczynność zmierzono na pliku EXE z `dist/`.

| Parametr | Cel | Obserwacja |
| --- | ---: | --- |
| Start | < 2 s | Od uruchomienia procesu do wykrycia okna głównego upłynęło 1,83 s na nowym profilu. Dwa kolejne starty zajęły 549 i 214 ms. |
| Zmiana podstawowego widoku | < 100 ms | 7200 zmian między sześcioma ekranami z oczekiwaniem na dane i układ. Mediana 8,71 ms, 95. percentyl 12,07 ms, maksimum 21,72 ms. |
| Wyszukiwanie w 10 tys. dokumentów | < 200 ms | Najwolniejsza z 15 prób wyszukiwania zajęła 23,88 ms. |
| Jednostronicowy PDF | < 1 s | Utworzenie układu i bufora PDF zajęło maksymalnie 65,77 ms w pięciu próbach. |
| Bezczynność | < 1% CPU | Po trzech sekundach od startu zmierzono 15 s bezczynności na pulpicie. Średnia wyniosła 0,104% całego CPU, czyli 1,245% jednego wątku logicznego. |
| Przewijanie | 60 kl./s | 144 kl./s dla 300 kolejnych wywołań GPUI przy przewijaniu Pomocy w oknie 1200 × 820. Jest to tempo klatek aplikacji, bez zewnętrznego pomiaru obrazu monitora. |
| Pamięć | Stabilna praca | W trakcie nawigacji pamięć prywatna procesu wyniosła 82,7 MiB po 10 s i 82,8 MiB po 66 s. Kolejna próba z podglądem A4 zwiększyła zajętość do ok. 167 MiB. Pomiar nie rozstrzyga zachowania po wielu godzinach. |

[Pomiar rejestru](tests/invoice_flow/performance.rs) wykorzystuje wystawiony dokument testowy i jego syntetyczne kopie z unikalnymi numerami oraz nazwami nabywców. W tabeli podano mediany z pięciu odczytów w milisekundach, bez przygotowania bazy i renderowania okna. Każde wyszukiwanie weryfikuje liczbę trafień i rozmiar pierwszej strony.

| Liczba dokumentów | Lista | Fragment numeru | Nabywca | Brak trafień | Pulpit, cały okres |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 10 000 | 0,59 | 9,24 | 15,36 | 23,31 | 18,50 |
| 50 000 | 1,81 | 46,73 | 73,56 | 85,05 | 76,05 |
| 100 000 | 5,37 | 97,59 | 137,23 | 171,27 | 150,83 |

Przy 100 tys. rekordów pojedyncze wyszukiwanie bez trafień trwało do 176,05 ms w próbie bez równoległej kompilacji. Przy równoczesnej budowie wydania i weryfikacji pulpitu odnotowano także 277,24 ms. Odczyty działają w tle. Zmiana ekranu odrzuca spóźniony wynik.

<details>
<summary><strong>Poprzednie kontrole do wydania 0.8.0 włącznie</strong></summary>

Wyniki kontroli wydania 0.8.0 na Windows x64 z 27 grudnia 2026 r. Testy bazy i interfejsu korzystały z profili tymczasowych. Wcześniejsze pomiary i próby instalacji mają osobne oznaczenia wersji.

| Obszar | Dotychczasowa weryfikacja |
| --- | --- |
| Rust i SQLite | Przeszło 100 testów domyślnych, w tym 8 [prób awarii i odzyskiwania](tests/data_safety.rs), 19 [testów przebiegu fakturowania](tests/invoice_flow.rs) i 4 [testy dokumentów](tests/document_output.rs). Formatowanie, Clippy i kompilacja zakończyły się powodzeniem. Dwa testy wymagające pulpitu uruchomiono osobno. |
| GPUI | Test `renders_all_pages` objął 16 widoków, pola tekstowe, utratę i odzyskanie fokusu, 40 szybkich przejść, powtórzenie akcji, próbę zamknięcia okna podczas operacji i podgląd dokumentu. Sprawdzono ciemny, jasny i systemowy motyw oraz oba warianty odstępów. Tab i Shift+Tab w opisach oraz uwagach zmieniają fokus i zachowują treść. Po anulowaniu natywnego dialogu test sprawdza tekst, fokus i przewinięcie, a po zamknięciu okna odczytuje odzyskany szkic. |
| Rozmiary okna | Test 0.8.0 objął okno 680 × 440 oraz rozmiary odpowiadające skali 100, 125, 150, 175 i 200% przy Full HD. Test zmieniał dostępną przestrzeń w pikselach logicznych. Zmiana rzeczywistego DPI i przenoszenie okna między ekranami pozostają do sprawdzenia. |
| Zużycie zasobów | W 0.3.0 zebrano dwie pięciosekundowe próbki w kompilacji debug na Windows x64. W spoczynku na pulpicie aplikacji zmierzono 0% CPU i 94,6 MiB pamięci roboczej, a w podglądzie około 0,18% CPU i 116,3–116,6 MiB. Pomiar nie obejmował długotrwałej pracy. |
| Obsługa faktury | W `interactive_invoice` sprawdzono automatyczny ZIP z jednym szkicem, jednym kontrahentem i jedną usługą. Anulowano wybór folderu i przywracanie danych. Następnie otwarto ten sam szkic, wpisano Łódź, dodano usługę i sprawdzono podgląd bez numeru. Po anulowaniu pierwszej próby wystawienia i zatwierdzeniu drugiej ponowny odczyt bazy potwierdził numer 1/2028 i kwotę 131,97 PLN. |
| Harmonogram i historia | Przeszły testy wszystkich częstotliwości, wyłączenia, restartu, cofnięcia zegara, równoczesnych prób, odłączenia folderu oraz ochrony ręcznych, zmienionych i obcych ZIP. Test GPUI zmienił okres i limit, a następnie wywołał kontrolę bazy. |
| Odporność na awarie | Wymuszono zakończenie pomocniczego procesu podczas otwartej transakcji SQLite. Ręczny szkic przetrwał, a zapis awaryjny odzyskano raz. Sprawdzono rzeczywistą odmowę zapisu w tymczasowym katalogu Windows, tryb tylko do odczytu i błąd pełnej bazy przez limit `max_page_count`. Nie zapełniano fizycznego dysku. |
| Integralność i migracje | Przetestowano uszkodzony nagłówek, pusty i brakujący plik bazy, niespójny dokument, nieprawidłowy zapis awaryjny, brak indeksu, awarię przed migracją, wycofanie migracji wieloetapowej oraz zachowanie poprzednich danych po uszkodzeniu nowego zestawu. Zweryfikowano ZIP sprzed migracji oraz transfer do drugiego profilu z zachowaniem jego ustawień. |
| Rejestr | `EXPLAIN QUERY PLAN` potwierdził wykorzystanie indeksów daty, kontrahenta i ostatniej zmiany. Przykładowy lokalny odczyt 20 stron po 20 wyników z 20 tys. rekordów z filtrem daty zajął około 10 ms w kompilacji testowej. |
| Prywatność | Test dziennika potwierdził brak treści błędów i danych pól. Po anulowaniu wydruku w Windows katalog roboczy był pusty. Po zabiciu procesu testowego pozostałości usunięto przy ponownym otwarciu, a obcy katalog zachowano. |
| Autozapis i awarie | Sprawdzono osobny szkic po odzyskaniu, zachowanie ręcznego zapisu, ponowne otwarcie bez duplikatu, odrzucenie zmian, spóźnione zapisy oraz wycofanie transakcji po błędzie zapisu lub wystawienia. |
| Numeracja | Testy obejmują zmianę roku i miesiąca, daty poza kolejnością, kolizje wzorów, podgląd bez rezerwacji i współbieżne próby przydziału. |
| Migracje do schematu 6 | Sprawdzono inicjalizację nowej bazy, migracje profili i odtworzenie ZIP ze schematów 4 i 5. Testy obejmują zachowanie szkicu i odczyt wcześniej wystawionej faktury. |
| Zgodność z 0.2.2 | W ramach wcześniejszych prac na danych testowych sprawdzono odczyt istniejącej bazy i odtworzenie ZIP. Zawartość oraz kwoty były zgodne. Po odtworzeniu kolejna faktura otrzymała numer 2/2028. |
| Zależności | Audyt Cargo.lock nie zgłosił znanych podatności. Ostrzeżenia o braku utrzymania obejmowały `paste`, `rustybuzz`, `ttf-parser`, `zbus_names`, `zvariant` i `zvariant_derive`. Trzy ostatnie nie wystąpiły w drzewie zależności Windows x64. |
| Instalator | Dla 0.8.0 potwierdzono wersję MSI i zgodność sum SHA-256 plików EXE z MSI, `dist/` i kompilacji wydania. WiX zgłosił ICE91 dla instalacji na koncie użytkownika. Do końca etapu 0.9.0 test instalacji, aktualizacji, skrótu w menu Start i odinstalowania obejmował tylko przejście z 0.2.1 do 0.2.2. |
| Zgodność faktur | Testy obejmują starszą migawkę bez pola `layout`, zachowanie wyboru DZG po aktualizacji oraz przełączenie na Modern. Po usunięciu logo, zmianie szablonu i odtworzeniu ZIP obraz wystawionej faktury pozostał identyczny. |
| PDF | W 0.7.0 sprawdzono trzy szablony, osadzenie obu odmian Lato, format A4, polskie znaki, marginesy, nagłówki i numerację. Sprawdzono graniczną kwotę i fakturę z 1000 pozycji. Po eksporcie 67 stron odczytano pozycje 1–1000 bez luk i powtórzeń, 120 wierszy opisu oraz 148327,47 PLN brutto. |
| Druk | W 0.7.0 porównano podgląd, PDF i wydruki Microsoft Print to PDF dla [jednej strony](docs/example-invoice.pdf) (444,63 PLN) i trzech stron (5156,61 PLN). Użyto rastra 150 dpi w skali szarości i 300 dpi w kolorze. Sprawdzono obszar treści i zgodność obrazów. Osobno sprawdzono anulowanie okna drukowania. Druk na papierze pozostaje do sprawdzenia. |

W wersji 0.6.0 podczas automatycznej próby z natywnym dialogiem Windows biblioteka `accesskit_windows` próbowała odczytać położenie pola po zamknięciu okna. Test czeka teraz 650 ms po przywróceniu fokusu przed symulacją zamknięcia. Dwie kolejne próby z natywnym dialogiem przeszły. Zmiana dotyczy wyłącznie testu. W widocznym potwierdzeniu Windows zachowuje znak `&` w nazwie, choć odczyt przez UI Automation może ten znak pominąć.

</details>

## Dalsze prace

### Dystrybucja przed testami beta 0.11.0

- [x] Sprawdzono niezmienione MSI i EXE na czystym Windows w Sandbox. Potwierdzono instalację, oba warianty skrótów, ikonę na pasku zadań, aktualizację i zachowanie danych po odinstalowaniu.
- [x] Sprawdzono ścieżki zależności `zbus` przez `cargo tree --locked --target all -i zbus@5.19.1` i ponowiono pełny audyt `Cargo.lock`.
- [ ] Po uzyskaniu odpowiedniego certyfikatu sprawdzić podpisy i znacznik czasu obu plików.

Po każdej publikacji sprawdź w GitHub Releases tag, oznaczenie wydania oraz zgodność pobranych plików z sumami SHA-256 z tego samego wydania. Pakiety z GitHub Actions powstają w osobnej kompilacji.

### Pozostałe kontrole przed wydaniem

- [ ] Sprawdzić na monitorach z różnym DPI przełączanie okna między ekranami oraz ostrość tekstu i ikon.
- [ ] Sprawdzić nawigację z czytnikiem ekranu, Ctrl + P z otwartego podglądu oraz zużycie pamięci przy wielogodzinnej pracy z dokumentami.
- [ ] Sprawdzić wydruk na fizycznej drukarce w aktualnym wydaniu. Porównać polskie znaki, marginesy i podział stron z podglądem oraz PDF.
- [ ] Przed użyciem produkcyjnym zweryfikować z księgowym zakres danych, szablon, numerację oraz [obliczenia i zaokrąglenia](docs/verification-0.6.0.md).

Każdy kolejny etap powinien zakończyć się działającym scenariuszem, testami i aktualizacją odpowiedniej dokumentacji. Przed rozpoczęciem następnego etapu usuń błędy blokujące podstawowy scenariusz.

### Poza zakresem MVP

Osobnego zadania wymagają korekty, KSeF, wysyłka dokumentów, chmura, praca wielu użytkowników, logowanie i role, magazyn, rezerwacje, płatności online, integracje bankowe, rozbudowane raporty, pełna księgowość, JPK, deklaracje podatkowe, wersja mobilna i pobieranie danych z zewnętrznych usług. Projekt nie zakłada kopiowania architektury poprzedniego generatora Python ani migracji jego danych.

## Dokumentacja referencyjna

[GPUI](https://gpui.rs/) · [GPUI Kit 1.0.0](https://docs.rs/gpui-kit/1.0.0/gpui_kit/)

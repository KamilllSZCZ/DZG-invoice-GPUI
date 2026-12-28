# Dual Zone Garage — architektura aplikacji

**Windows x64 · Rust 2024 · GPUI · SQLite**

[Zasady pracy](AGENTS.md) · [Plan projektu](PROJECT_PLAN.md) · [Uruchomienie i testy](README.md#kompilacja-i-testy)

To mapa projektu dla osób rozwijających aplikację. Przed każdym etapem sprawdź, które warstwy obejmie zmiana. Uaktualnij odpowiednie sekcje razem z kodem, gdy zmienia się podział odpowiedzialności lub sposób przechowywania danych.

## 1. Struktura projektu

| Ścieżka | Odpowiedzialność |
| --- | --- |
| [src/main.rs](src/main.rs) | Uruchomienie profilu, inicjalizacja GPUI Kit, cykl życia okna |
| [src/ui.rs](src/ui.rs), [src/ui/](src/ui/), [src/form.rs](src/form.rs) | Stan okna, widoki, nawigacja, pola i obsługa zdarzeń |
| [src/lib.rs](src/lib.rs), [src/models/](src/models/), [src/errors.rs](src/errors.rs) | Biblioteka aplikacji, typy danych oraz błędy przekazywane między warstwami |
| [src/services/](src/services/) | Reguły biznesowe, operacje na dokumentach i kopiach, zapytania do rejestru |
| [src/db/](src/db/), [migrations/](migrations/) | Profil, połączenie z SQLite, migracje i odzyskiwanie po przerwanym przywracaniu |
| [src/files.rs](src/files.rs), [src/print.ps1](src/print.ps1), [src/diagnostics.rs](src/diagnostics.rs) | Pliki, okna Windows, drukowanie i lokalny dziennik |
| [assets/fonts/](assets/fonts/), [installer/](installer/) | Czcionki z licencją, zasoby programu i pakiet MSI |
| [tests/](tests/), [docs/](docs/), [.github/workflows/](.github/workflows/) | Testy integracyjne, przykłady, dokumentacja i automatyczna weryfikacja |

## 2. Przepływ danych

```mermaid
flowchart TD
    U[Użytkownik] <--> W[Workspace i widoki GPUI]
    W <--> S[Usługi Rust i modele]
    S <--> D[DatabaseState]
    D <--> B[(SQLite i zasoby firmy)]
    S --> A[Układ A4]
    A --> W
    A --> F[PDF i druk Windows]
    S <--> Z[Lokalne kopie ZIP]
    W --> L[Dziennik kategorii błędów]
```

Warstwy działają w jednym procesie aplikacji. Do wydruku program uruchamia pomocniczy proces Windows PowerShell. Widoki przekazują typowane dane do usług i otrzymują wynik lub `AppError`. SQL pozostaje w usługach i w warstwie bazy.

## 3. Główne komponenty

### Interfejs

`Workspace` utrzymuje stan pól i pilnuje niezapisanych zmian. [Kontrolki](src/ui/controls.rs) i [motywy](src/ui/design.rs) są wspólne dla wszystkich stron. Odczyty wykonuj przez `query`, zapisy i długie operacje przez `operation`, a okna systemowe przez `dialog` lub `ask`. Wyniki wracają do kontekstu widoku. Zachowaj blokadę równoczesnych dialogów, przywracanie fokusu i stały kursor.

### Pierwsze uruchomienie

[DatabaseState](src/db/mod.rs) rozpoznaje utworzenie bazy po obsłużeniu przerwanych operacji odtwarzania i przed otwarciem SQLite. [Ustawienia widoku](src/services/view.rs) rozpoczynają konfigurację na nowym profilu. Brak pliku widoku przy istniejącej bazie nie uruchamia kreatora.

[Kreator](src/ui/setup.rs) jest trybem `Workspace`. Używa tych samych pól, walidacji, ochrony edycji i potwierdzania numeracji co ustawienia. Przejście do następnego formularza następuje po udanym zapisie. Wybór logo i zmiana harmonogramu mają osobne operacje. Przywracanie z powitania korzysta z `FileAction::Restore`, po czym wczytuje nowe dane i pokazuje lokalne ustawienia kopii. Przy zwykłym zamknięciu zapisuje się krok konfiguracji. Ukończenie lub odłożenie kreatora usuwa go z preferencji przed przejściem na pulpit.

### Usługi

- [Faktury](src/services/invoices.rs) łączą [obliczenia](src/services/calculation.rs) z [numeracją](src/services/numbering.rs). Kwoty są w groszach, ilości w tysięcznych. Przydział numeru i zapis migawki mają wspólną transakcję.
- [Rejestr](src/services/register.rs) zwraca podsumowania i strony wyników. [Kartoteki](src/services/directories.rs) oraz [ustawienia](src/services/settings.rs) dostarczają dane do nowych dokumentów.
- [Dokument](src/services/document.rs) korzysta z zapisanego układu i migawki przy podglądzie, eksporcie oraz druku. Zachowaj obsługę starszych dokumentów.
- [Odzyskiwanie](src/services/recovery.rs) przechowuje niezapisane zmiany niezależnie od szkicu. [Kopie](src/services/backup.rs) tworzą i kontrolują ZIP, a [harmonogram](src/services/backup/schedule.rs) zarządza terminami, historią i retencją. [Widok kopii](src/ui/backups.rs) uruchamia kontrolę terminu w tle.

- [Obsługa klawiatury](src/ui/shortcuts.rs) kieruje polecenia do tych samych metod `Workspace` co przyciski. Respektuje aktywny dialog, klawisze edycji i AltGr. Wybór funkcji używa definicji menu z [form.rs](src/form.rs).
- [Ustawienia widoku](src/services/view.rs) są wczytywane przed otwarciem okna. [Warstwa GPUI](src/ui/view.rs) dopasowuje zapisane współrzędne do dostępnych monitorów. Po sprawdzeniu niezapisanych zmian zleca atomowy zapis w tle. Dla każdej listy zapamiętuje się filtry po udanym odczycie. Numer strony i przewinięcie należą tylko do bieżącej sesji.

## 4. Magazyny danych

Profil znajduje się w `%APPDATA%\pl.dualzonegarage.invoices`. Pełną listę plików i migracji zawiera [plan projektu](PROJECT_PLAN.md#profil-i-migracje).

| Dane | Miejsce i reguła zapisu |
| --- | --- |
| `settings`, `customers`, `catalog_items` | Bieżące ustawienia i kartoteki w SQLite |
| `invoices`, `draft_recovery` | Szkice, niezmienne migawki faktur i ostatni zapis awaryjny |
| `numbering_series`, `issued_numbers`, `period_counters` | Serie, zajęte numery i liczniki okresów |
| `data/assets/` | Zarządzane pliki firmy powiązane z bazą |
| `view.json` | Krok kreatora, położenie i rozmiar okna, stan menu, sortowanie i tekst filtrów. Poza ZIP. Brak lub błąd odczytu przywraca ustawienia domyślne. |
| `backups.json`, `backups/`, `recovery/` | Lokalny harmonogram i historia, domyślny katalog automatycznych ZIP oraz osobne kopie bezpieczeństwa |
| `work/` | Prywatne katalogi robocze operacji na archiwach i stronach wydruku |

Operacje łączące pliki z bazą pobierają najpierw blokadę zasobów, następnie połączenie. Nie pobieraj ponownie zajętej blokady wewnątrz operacji. Migracje dodawaj kolejno w SQL i rejestruj w [migrations.rs](src/db/migrations.rs).

## 5. Integracje

Aplikacja działa offline. `rfd` obsługuje systemowe dialogi. `resvg`, `svg2pdf`, `pdf-writer` i lokalne czcionki tworzą dokumenty. Druk korzysta z .NET oraz sterownika wybranej drukarki. Dane faktur pozostają na komputerze. Użytkownik sam wskazuje miejsce eksportu.

## 6. Wydanie i infrastruktura

Źródłem wersji jest [Cargo.toml](Cargo.toml). [Cargo.lock](Cargo.lock) przypina zależności. [build.rs](build.rs) przekazuje wersję do [zasobu Windows](installer/garage.rc). Ikona o identyfikatorze 1 trafia do EXE i klasy okna GPUI.

- [Skrypt wydania](installer/build.ps1) kompiluje program dla `x86_64-pc-windows-msvc` z `+crt-static`. Weryfikuje archiwum WiX i przygotowuje zasoby w `target/installer/`. Jeśli podano certyfikat z magazynu użytkownika, podpisuje kopię EXE przed umieszczeniem w MSI, a następnie gotowy MSI. Materiały uwierzytelniające nie należą do projektu.
- [Pakiet MSI](installer/garage.wxs) zachowuje stały `UpgradeCode`, sprawdza proces przed wymianą plików i instaluje aplikację dla bieżącego konta w `%LOCALAPPDATA%\Dual Zone Garage`. Skróty i wpisy instalacji należą do MSI. Profil w `%APPDATA%` pozostaje poza jego komponentami. [Okna](installer/interface.wxs) korzystają z [logo](installer/branding.ps1) i [lokalizacji](installer/pl-pl.wxl).
- [Weryfikacja pakietu](installer/verify.ps1) sprawdza sumy, importy EXE, metadane MSI i EXE, kolejność akcji oraz identyczność EXE po rozpakowaniu. Do `dist/` trafiają dwa pakiety i `SHA256SUMS.txt`.
- [Próby instalacji](installer/test.ps1) wymagają osobnego pustego konta. Tryb `-PrepareSandbox` zleca [przygotowanie zestawu](installer/sandbox.ps1) na komputerze programisty. [Konfiguracja Windows Sandbox](https://learn.microsoft.com/en-us/windows/security/application-security/application-isolation/windows-sandbox/windows-sandbox-configure-using-wsb-file) montuje do odczytu tylko folder zawierający dwa MSI, samodzielny EXE, sumy oraz skrypt testu. Sieć, mikrofon i przekierowanie schowka są wyłączone. W środowisku testowym wystarczą Windows Installer i Windows PowerShell 5.1. Skrypt odczytuje wersję z EXE, sprawdza ją z metadanymi MSI i zapisuje logi w katalogu tymczasowym gościa.
- [Windows CI](.github/workflows/ci.yml) uruchamia kontrole Rust, testy pakietów i audyt. Zadanie publikacji potrzebuje tagu zgodnego z wersją, wpisu w historii zmian i udanych kontroli. Tylko to zadanie otrzymuje prawo zapisu do GitHub Releases. Nie ma połączenia z aplikacją ani danymi użytkownika.

## 7. Bezpieczeństwo i prywatność

- Jedna instancja posiada blokadę profilu. Dostęp do plików zależy od konta Windows. Baza i ZIP nie mają dodatkowego szyfrowania aplikacji. Ogranicz dostęp do katalogu i nośników.
- Przed migracją istniejącej bazy utwórz sprawdzoną kopię. Przed zastąpieniem danych sprawdź ZIP, pokaż jego zawartość, uzyskaj potwierdzenie, porównaj odcisk pliku i zachowaj poprzedni stan.
- Retencja dotyczy tylko rozpoznanych kopii automatycznych z bieżącego katalogu. Kopie ręczne i bezpieczeństwa zachowuj oddzielnie. Przywracanie przenosi bazę i zasoby firmy. Ścieżki harmonogramu pozostają lokalne.
- Do dziennika trafiają wyłącznie czas, wersja i kategoria zdarzenia. W testach używaj profili tymczasowych. Wyklucz dane użytkowników, hasła i materiały uwierzytelniające z repozytorium.

## 8. Środowisko programistyczne i testy

Wymagane są Rust stable MSVC, Windows SDK, narzędzia C++ oraz CMake. Użyj [instrukcji kompilacji](README.md#kompilacja-i-testy) i [macierzy kontroli](AGENTS.md#weryfikacja-po-zmianach). Regresje obejmują [wystawianie](tests/invoice_flow.rs), [dokumenty A4](tests/document_output.rs), [awarie i odzyskiwanie](tests/data_safety.rs) oraz testy modułów. Próby GPUI wymagają pulpitu Windows. [Test dużego rejestru](tests/invoice_flow/performance.rs) i [pomiar nawigacji](src/ui/performance.rs) działają na profilach tymczasowych.

## 9. Dalsze etapy

Przy pracach nad ergonomią i wydajnością zachowaj obsługę klawiatury, ochronę edycji oraz stronicowanie. Przed wydaniem sprawdzaj aktualizację starszego profilu, przeniesienie ZIP, wydruk i zachowanie danych po odinstalowaniu. Nowe integracje i zmiany architektury wymagają osobnego zakresu zadania.

## 10. Identyfikacja

| Pole | Wartość |
| --- | --- |
| Projekt | Dual Zone Garage |
| Repozytorium | [KamilllSZCZ/DZG-invoice-GPUI](https://github.com/KamilllSZCZ/DZG-invoice-GPUI) |
| Właściciel repozytorium | [KamilllSZCZ](https://github.com/KamilllSZCZ) |
| Aktualizacja | 2026-12-28 · v0.10.0 |

## 11. Słownik

| Termin | Znaczenie |
| --- | --- |
| GPUI | Biblioteka natywnego interfejsu aplikacji |
| Migawka | Dane, kwoty i wygląd utrwalone w momencie wystawienia faktury |
| Zapis awaryjny | Ostatni zapis edytowanego formularza odtwarzany jako osobny szkic |
| Retencja | Liczba poprawnych automatycznych kopii przechowywanych w wybranym katalogu |
| Odcisk ZIP | Suma SHA-256 archiwum porównywana ponownie przed przywróceniem |

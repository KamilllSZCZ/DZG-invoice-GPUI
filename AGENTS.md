# Dual Zone Garage — zasady pracy nad aplikacją

## Zakres zadania

1. Przed każdym etapem przeczytaj ten plik, [opis architektury](architecture.md) i odpowiedni fragment [planu projektu](PROJECT_PLAN.md). Stosuj opisane granice warstw, przepływy danych i reguły bezpieczeństwa także w kolejnych etapach. Nie analizuj ponownie całego repozytorium bez konkretnej potrzeby.
2. Realizuj wyłącznie zakres bieżącego zadania. Nie dodawaj „przy okazji” funkcji ani refaktoryzacji.
3. Najpierw wskaż krótko pliki, które zamierzasz zmienić. Następnie wykonaj zadanie.
4. Nie przepisuj działających modułów bez wyraźnej potrzeby. Nie zmieniaj architektury samodzielnie.
5. Utrzymuj podział na funkcje i warstwy. Nie twórz jednego dużego pliku. Nie rozbijaj też kodu na dziesiątki drobnych plików bez uzasadnienia.
6. Nie dodawaj biblioteki, jeżeli zadanie można rozsądnie wykonać bez niej. Każdą nową zależność uzasadnij.
7. Nie twórz fikcyjnych funkcji, przycisków ani danych produkcyjnych. Element, który jeszcze nie działa, oznacz jako niezaimplementowany lub pozostaw poza interfejsem.
8. Nie wysyłaj danych firmy, klientów ani faktur do usług zewnętrznych. Aplikacja ma działać lokalnie i offline, dopóki osobne zadanie nie określi inaczej.
9. Nie zapisuj sekretów, haseł, kluczy ani certyfikatów w repozytorium.

## Architektura Rust i GPUI

- Aplikacja działa natywnie na Windows x64. Używaj języka Rust (edycja 2024), Cargo i GPUI Kit z GPUI. Wersję aplikacji sprawdzaj w [Cargo.toml](Cargo.toml), a dokładne wersje zależności w [Cargo.lock](Cargo.lock). Nie aktualizuj zależności bez potrzeby. Poprzedni projekt Tauri w `archive/` ma wyłącznie znaczenie historyczne.
- W [src/main.rs](src/main.rs) pozostaw uruchamianie profilu, inicjalizację GPUI Kit i otwieranie okna. Stan okna oraz nawigację prowadź przez `Workspace` w [src/ui.rs](src/ui.rs). Widoki rozwijaj w `src/ui/`, a wspólne formularze i definicje menu w [src/form.rs](src/form.rs).
- Korzystaj z kontrolek GPUI Kit i utrzymuj stan pól między renderowaniami. Zachowaj ochronę niezapisanych zmian przy nawigacji i zamykaniu okna.
- W czasie obsługi zdarzeń GPUI uruchamiaj systemowe okna dialogowe przez `Workspace::dialog` lub `Workspace::ask`. Wykonuj blokujące operacje poza wątkiem interfejsu i aktualizuj widok w kontekście okna po zakończeniu zadania. Zachowaj blokadę równoczesnych dialogów i stały kursor w `apply_theme`. Ponowne wejście w pętlę zdarzeń Win32 podczas obsługi pola powodowało próbę podwójnego mutowalnego dostępu do `App` i awarię aplikacji.
- Widoki wywołują typowane usługi Rust z `src/services/`. Modele przechowuj w `src/models/`. Operacje SQL wykonuj w warstwie bazy i usług przez `DatabaseState` oraz `rusqlite`. Obsługuj błędy usług przez `AppError`.
- Zachowaj wspólny układ stron A4 dla PDF, podglądu i druku w [src/services/document.rs](src/services/document.rs). Integrację z systemem plików i drukarką znajdziesz w [src/files.rs](src/files.rs) i [src/print.ps1](src/print.ps1).

## Faktury i trwałość danych

- Obliczenia i ich testy jednostkowe utrzymuj w [src/services/calculation.rs](src/services/calculation.rs). Kwoty zapisuj w całkowitych groszach (`i64`), ilości w tysięcznych częściach jednostki. Używaj `i128` dla iloczynów i sprawdzaj przepełnienia. Nie stosuj `f32` ani `f64` do obliczeń pieniężnych.
- Dla każdej pozycji zaokrąglij netto do grosza od połowy w górę. Od tego netto oblicz i tak samo zaokrąglij VAT. Sumuj zaokrąglone wartości pozycji.
- Szkic pozostaje edytowalny i nie zajmuje numeru. Po potwierdzeniu wystawienia przydziel numer według daty wystawienia i zapisz fakturę w jednej transakcji SQLite. Zachowaj ochronę przed duplikatami i wycofanie przydziału przy błędzie.
- Wystawiona faktura przechowuje migawkę sprzedawcy, nabywcy, pozycji, cen, stawek, kwot, logo i wyglądu dokumentu. Odczyt i wydruk muszą korzystać z tej migawki. Nie zezwalaj na edycję, nadpisanie ani usunięcie wystawionej faktury. Ewentualne korekty wymagają osobnego procesu i zadania.
- Zmiany schematu wprowadzaj kolejną migracją SQL w `migrations/`. Zarejestruj ją w `MIGRATIONS` i zaktualizuj `LATEST_VERSION` w [src/db/migrations.rs](src/db/migrations.rs). Sprawdź migrację istniejącej bazy, inicjalizację nowej i zgodność kopii zapasowych.
- Zachowaj profil w `%APPDATA%\pl.dualzonegarage.invoices`, blokadę pojedynczej instancji i trwałość danych po aktualizacji lub odinstalowaniu. Przed odtworzeniem ZIP zachowaj walidację, potwierdzenie użytkownika i kopię bezpieczeństwa. Testy wykonuj na profilach tymczasowych.

## Wygląd

- Zachowaj grafitowe powierzchnie w ciemnym motywie oraz akcenty Dual Zone Garage w kolorach pomarańczowym `#FF6F00` i fioletowym `#9C27B0`. Uwzględnij motyw jasny i systemowy oraz oba ustawienia odstępów.
- Interfejs ma być czytelny i użytkowy. Bez nadmiaru gradientów, animacji i ozdobników.
- Zachowaj spójne odstępy, typografię, stany formularzy, komunikaty błędów i potwierdzenia działań.
- Interfejs po polsku. Kod, nazwy zmiennych i komentarze techniczne po angielsku.

## Weryfikacja po zmianach

Dobierz kontrole do zakresu zadania. Polecenia uruchamiaj z katalogu projektu.

| Zmiana | Weryfikacja |
| --- | --- |
| Tylko dokumentacja | Sprawdź renderowanie Markdown, odnośniki, ścieżki, wersje i zgodność opisu z kodem. |
| Kod Rust | Uruchom testy zmienionego modułu, `cargo fmt --check`, `cargo test --locked` i `cargo build --locked`. |
| Widoki, pola i dialogi GPUI | Dodatkowo na pulpicie Windows uruchom `cargo test --locked --bin dualzone-garage renders_all_pages -- --ignored --nocapture`. Sprawdź zachowanie aktywnego pola, przewijania i niezapisanych danych po anulowaniu dialogu. |
| Przebieg wystawiania faktury | Sprawdź [testy integracyjne](tests/invoice_flow.rs) i przeprowadź test `interactive_invoice` według [README](README.md). Oba testy wymagające pulpitu są domyślnie pomijane przez Cargo. |
| Kopie, SQLite i odzyskiwanie | Uruchom `cargo test --locked --test data_safety` oraz testy modułów bazy i kopii. Sprawdź zachowanie oryginału przy błędzie i odczyt na nowym profilu. Zachowaj kopię przed migracją, lokalne ustawienia harmonogramu oraz ochronę ręcznych ZIP przed retencją. |
| Instalator | Uruchom `./installer/build.ps1` w PowerShell 7. Sprawdź EXE i MSI w `dist/`, instalację, aktualizację i odinstalowanie na testowym koncie Windows. |

Po zmianie odpowiedzialności modułów, integracji, przechowywania danych lub procesu budowania uaktualnij [architecture.md](architecture.md) w tym samym etapie. Przy zmianach funkcji, wersji lub procedur zaktualizuj odpowiednie fragmenty [README](README.md) i [planu projektu](PROJECT_PLAN.md). Na końcu podaj wykonane prace, zmienione pliki, faktycznie uruchomione kontrole, ich wyniki oraz pozostałe zadania. Wymień błędy, ostrzeżenia i pominięte istotne testy. Nie przedstawiaj wcześniejszych wyników jako bieżących.

## Ograniczenie zakresu

Nie implementuj KSeF, synchronizacji chmurowej, logowania użytkowników, magazynu, płatności online ani rozbudowanej księgowości bez osobnego zadania. Nie zakładaj statusu VAT firmy, stawek podatku ani danych rejestrowych. Te wartości muszą być konfigurowalne i potwierdzone przez użytkownika.

# Dual Zone Garage — historia zmian

## 0.4.0 — wspólne komponenty GPUI — 22 grudnia 2026

Wydanie testowe dla Windows x64. Schemat SQLite pozostaje w wersji 4.

### Wygląd i nawigacja

- Wspólne kolory, typografia, odstępy i stany kontrolek w motywie ciemnym, jasnym i systemowym. Zmiana wyglądu Windows odświeża motyw systemowy.
- Zwijane menu z ikonami SVG, górny pasek ze skrótami, karty pulpitu i nowy pasek tytułu z przyciskami Windows.
- Wspólna ikona aplikacji w oknie, pliku EXE i instalatorze MSI.

### Formularze i listy

- Kalendarz po polsku, ręczna edycja dat, podpowiedzi przy błędnych liczbach i listy wyboru w ustawieniach.
- Wybór kontrahenta lub pozycji katalogowej w oknie nad formularzem. Potwierdzenia wystawienia i odrzucenia zmian nadal korzystają z okien Windows.
- Zakładki historii, oznaczenia statusów, wyszukiwanie klawiszem Enter i stronicowanie po 10 wyników w historii i kartotekach.
- Stany ładowania i pustej listy oraz zamykane powiadomienia o wyniku operacji.

### Weryfikacja

Dodano testy kontrastu, kalendarza, pól liczbowych i stronicowania. Test pulpitu Windows obejmuje obie gęstości i trzy motywy. Szczegóły zawiera [plan projektu](PROJECT_PLAN.md#testy-i-wyniki).

## 0.3.0 — stabilizacja GPUI — 21 grudnia 2026

Wydanie testowe dla Windows x64. Schemat SQLite pozostaje w wersji 4. Przed aktualizacją zamknij program i skopiuj [profil użytkownika](README.md#dane-i-kopie-zapasowe).

### Interfejs i dokumenty

- Odczyt historii i kartotek, zapis formularzy, wystawianie faktur i przygotowanie podglądu odbywają się w tle. Spóźniona odpowiedź na wcześniejsze wyszukiwanie nie zastępuje bieżącej listy.
- Podczas zapisu i otwartego dialogu program blokuje powtórzenie operacji i zamknięcie okna. Po anulowaniu przywraca fokus pola.
- Ponowne kliknięcie usuniętej pozycji nie usuwa sąsiedniego wiersza. Obsługa katalogu i podglądu toleruje zdarzenia dotyczące zamkniętego widoku.
- Przed wystawieniem aplikacja sprawdza, czy dane zgadzają się z potwierdzonymi. Jeśli podgląd zawiedzie po zapisie, użytkownik nadal otrzymuje numer wystawionej faktury.
- Dodano kontrolę przepełnienia sum w podglądzie oraz błędnego numeru strony i skali renderowania.

### Dane i diagnostyka

- Ujednolicono otwieranie połączenia SQLite przy starcie i odtwarzaniu kopii. Usunięto nieużywaną ścieżkę nadpisywania całej konfiguracji.
- Zaktualizowano zależności wskazane przez audyt RustSec, w tym obsługę SQLite, ZIP i JSON. Zachowano odczyt danych oraz kopii z 0.2.2.
- Aplikacja zapisuje lokalnie czas, wersję i kategorię zdarzenia w `errors.log`. Dziennik pomija treść błędów i zawartość formularzy.

### Kontrola jakości

- [GitHub Actions](.github/workflows/ci.yml) uruchamia formatowanie, Clippy, testy, kompilację i audyt zależności po wysłaniu zmian oraz przy pull requestach.
- Rozszerzono test GPUI o obsługę pól, szybkie zmiany widoków, ponowne kliknięcia i próbę zamknięcia w trakcie operacji.
- Dodano test prywatności dziennika oraz sprawdzanie błędnych danych podglądu.

## 0.2.2 — punkt wyjścia

Wydanie testowe obejmowało pulpit, kartoteki, konfigurację firmy, szkice, wystawianie faktur, historię, PDF, podgląd, druk, kopie ZIP i instalator Windows.

## Zasady wersjonowania

- Wersję programu określa [Cargo.toml](Cargo.toml). Przy zmianie wersji aktualizujemy wpis pakietu w [Cargo.lock](Cargo.lock), dokumentację i tę historię zmian.
- Przed 1.0.0 kolejny etap rozwoju zwiększa drugą liczbę, np. `0.3.0` → `0.4.0`. Poprawki w obrębie etapu zwiększają trzecią liczbę, np. `0.3.0` → `0.3.1`.
- Kandydatów do wydania oznaczamy kolejno `1.0.0-rc.1`, `1.0.0-rc.2` itd. Stabilne wydanie otrzyma numer `1.0.0` po spełnieniu kryteriów odbioru.
- Po wydaniu 1.0.0 stosujemy format `MAJOR.MINOR.PATCH`. Pierwsza liczba oznacza zmianę niezgodną wstecz, druga zgodne rozszerzenia, trzecia zgodne poprawki.
- Tagi Git mają prefiks `v`, np. `v0.3.0`. Numer migracji bazy jest niezależny od wersji programu.

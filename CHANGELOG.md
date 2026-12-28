# Dual Zone Garage — historia zmian

## 0.10.0 — instalacja i pierwsze uruchomienie — 28 grudnia 2026

**Wydanie testowe dla Windows x64.** Przed aktualizacją utwórz kopię zapasową ZIP i zamknij wszystkie okna programu. Schemat SQLite 6 i format ZIP 1 pozostają bez zmian.

### Co pobrać

| Plik | Przeznaczenie |
| --- | --- |
| `DualZoneGarage-0.10.0-x64.msi` | Instalacja lub aktualizacja programu na bieżącym koncie Windows |
| `dualzone-garage.exe` | Uruchomienie bez instalacji, z tym samym lokalnym profilem |
| `SHA256SUMS.txt` | Sumy kontrolne obu plików do porównania z wynikiem `Get-FileHash` |

Pakiety testowe są niepodpisane. [Instrukcja instalacji i pierwszego uruchomienia](https://github.com/KamilllSZCZ/DZG-invoice-GPUI/blob/v0.10.0/README.md#instalacja)

### Najważniejsze zmiany

- Kreator prowadzi przez dane firmy, logo, wygląd i domyślne wartości dokumentów, numerację oraz kopie. Można wznowić konfigurację po zamknięciu programu, odłożyć ją lub przywrócić zweryfikowany ZIP.
- Polski instalator MSI dodaje skrót w menu Start i opcjonalnie na pulpicie. Wykrywa działający program przed aktualizacją i pozostawia dane po odinstalowaniu.
- Samodzielny EXE ma metadane Windows oraz statycznie dołączone środowisko MSVC. Pakiety zawierają ten sam plik wykonywalny. Ich sumy SHA-256 znajdują się w `SHA256SUMS.txt`.
- Dodano testy instalatora, zestaw do prób offline w Windows Sandbox, przygotowanie wydania GitHub z tagu oraz instrukcję ze zrzutami aplikacji.
- Zaktualizowano zależności `zbus` i `zbus_macros` do 5.19.1 i ponowiono audyt całego pliku `Cargo.lock`.

## 0.9.0 — klawiatura, widok i wydajność — 27 grudnia 2026

Wydanie testowe dla Windows x64. Schemat SQLite 6 i format ZIP 1 pozostają bez zmian.

- Dodano [skróty klawiaturowe](README.md#skróty-klawiaturowe) i wyszukiwanie funkcji przez **Ctrl + K**. **Ctrl + S** zapisuje szkic lub formularz, a **Ctrl + P** otwiera okno drukowania z podglądu wystawionej faktury.
- Po powrocie na listę aplikacja przywraca stronę i przewinięcie. Lokalny plik `view.json` zachowuje układ okna, stan menu, filtry i sortowanie po zamknięciu programu.
- Uzupełniono nazwy kontrolek dostępne dla czytników ekranu, nawigację po polach wielowierszowych i komunikaty podczas zapisu, wystawiania i drukowania.
- Wyszukiwanie fragmentów numeru faktury korzysta z SQLite. Dodano [pomiary rejestru i PDF](tests/invoice_flow/performance.rs) oraz [test przewijania i zmian widoku](src/ui/performance.rs).
- Zaktualizowano pośrednią zależność `zbus` z 6.3.0 do 6.9.0. Pozostałe zgłoszenie dla gałęzi 5.x i wynik kontroli zależności Windows opisano w [planie projektu](PROJECT_PLAN.md#testy-i-wyniki).

## 0.8.0 — lokalne kopie i odzyskiwanie danych — 27 grudnia 2026

Wydanie testowe dla Windows x64. Zachowano schemat SQLite 6 i format ZIP 1. Przed aktualizacją zamknij aplikację i [zabezpiecz cały profil](README.md#dane-i-kopie-zapasowe).

- Dodano harmonogram działający podczas pracy programu. Domyślnie aplikacja tworzy kopię co 24 godziny i zachowuje siedem ostatnich automatycznych ZIP w katalogu profilu.
- W widoku kopii można wybrać katalog i limit, sprawdzić historię, ostatnią poprawną kopię oraz integralność bazy. Przed przywróceniem program podaje liczbę dokumentów i wpisów kartotek.
- Przed migracją starszego profilu powstaje sprawdzona kopia bezpieczeństwa. Błąd kolejnego skryptu wycofuje całą aktualizację schematu.
- Zapis ZIP i PDF chroni istniejące pliki. Po awarii aplikacja sprząta oznaczone katalogi robocze wydruku i rozpakowywania kopii.
- Zmieniono zapytania rejestru, aby korzystały z indeksów filtrowania. Dodano [testy awarii i przenoszenia danych](tests/data_safety.rs) oraz [opis architektury](architecture.md).

## 0.7.0 — szablony A4, podgląd i druk — 26 grudnia 2026

Wydanie testowe dla Windows x64. Przejście z 0.6.0 zachowuje schemat bazy 6. Przed aktualizacją zamknij aplikację i [skopiuj profil](README.md#dane-i-kopie-zapasowe).

- Dodano szablony Classic, Modern i [Dual Zone Garage](docs/example-invoice.pdf). Wcześniejszy wybór DZG pozostaje aktywny. Wystawione faktury zachowują poprzedni układ.
- Nowe dokumenty korzystają z osadzonych czcionek Lato, zachowują proporcje logo i wyrównują kwoty do prawej. Na kolejnych stronach tabela powtarza nagłówki, a stopka pokazuje numer strony i liczbę stron.
- W podglądzie można zmieniać skalę, dopasować stronę do okna lub szerokości, przechodzić między stronami i wybierać miniatury.
- Zapis PDF proponuje nazwę na podstawie numeru faktury. Druk z podglądu pozwala wybrać kolor albo skalę szarości oraz 150 lub 300 dpi.
- Rozszerzono testy o zgodność ustawień po aktualizacji, odtwarzanie wyglądu z kopii, długie dokumenty, układ podglądu i obrazy do wydruku.

## 0.6.0 — szkice, rabaty i numeracja faktur — 24 grudnia 2026

Wydanie testowe dla Windows x64. **Przed aktualizacją zamknij aplikację i [skopiuj profil](README.md#dane-i-kopie-zapasowe)**. Migracja 6 wprowadza kopię awaryjną i liczniki okresów. Starsza wersja nie otworzy nowej bazy.

- Edytor zapisuje zmiany w tle. Po nieoczekiwanym zamknięciu powstaje osobny szkic z ostatniej kopii awaryjnej.
- Pozycje obsługują opisy i rabaty procentowe od wartości netto przed zaokrągleniem. Edytor i dokument A4 pokazują sumy według stawek VAT.
- W edytorze można dodać uwagi do dokumentu i wybrać metodę oraz termin płatności. Program sprawdza poprawność pozycji i danych kontaktowych.
- W polach opisów i uwag klawisze Tab oraz Shift+Tab przenoszą fokus między kontrolkami bez zmiany treści.
- Ustawienia numeracji pokazują trzy następne numery i pominięte kolizje. Zmiana ustawień wymaga potwierdzenia. Przy powrocie do poprzedniego okresu program korzysta z jego licznika.
- Rozszerzono testy migracji, odtwarzania kopii, awarii zapisu, obliczeń i widoków GPUI. Przygotowano [materiał do konsultacji z księgowym](docs/verification-0.6.0.md).

## 0.5.0 — przebudowa widoków GPUI — 22 grudnia 2026

Wydanie testowe dla Windows x64. **Przed aktualizacją zamknij aplikację i skopiuj [cały profil](README.md#dane-i-kopie-zapasowe)**. Migracja 5 zapisuje kolejność edycji szkiców i wystawiania dokumentów. Starsza aplikacja nie otworzy zaktualizowanej bazy.

### Codzienna praca

- Pogrupowane menu, osobne listy faktur i szkiców, pomoc oraz informacje o aplikacji.
- Pulpit z wyborem okresu, rozliczeniem każdej waluty osobno, ostatnimi fakturami, szkicami i datą eksportu kopii ZIP.
- Podpowiedzi i zapis nabywcy w edytorze, wyszukiwanie w katalogu, duplikowanie i przesuwanie pozycji, błędy przy polach oraz podgląd przed wystawieniem.
- Sortowanie i filtrowanie dokumentów, szybki eksport PDF, druk oraz tworzenie szkicu z wystawionej faktury.

### Kartoteki i ustawienia

- Szczegóły kontrahenta z historią dokumentów, walidacją i ostrzeżeniem o możliwym duplikacie.
- Filtry usług i produktów, sortowanie według ceny netto, jednostki, podatku i nazwy oraz duplikowanie wpisów.
- Pięć sekcji ustawień, podgląd numeracji podczas edycji, wzór z danymi firmy i przywracanie domyślnych wartości wybranej sekcji.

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

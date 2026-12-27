<h1 align="center">Dual Zone Garage</h1>

<p align="center">
  <strong>Lokalny generator faktur dla Windows</strong><br>
  Przygotuj szkic, wystaw fakturę i zapisz ją jako PDF lub wydrukuj. Wszystko działa offline.
</p>

<p align="center">
  <code>Wydanie testowe 0.9.0</code> &nbsp; <code>Windows x64</code> &nbsp; <code>Rust + GPUI</code> &nbsp; <code>SQLite</code>
</p>

<p align="center">
  <a href="#instalacja">Instalacja</a> ·
  <a href="#pierwsza-faktura">Pierwsza faktura</a> ·
  <a href="docs/example-invoice.pdf"><strong>Przykładowa faktura PDF</strong></a> ·
  <a href="#dane-i-kopie-zapasowe">Kopie zapasowe</a> ·
  <a href="#kompilacja-i-testy">Kompilacja i testy</a>
</p>

## Funkcje

| Obszar | Co możesz zrobić |
| --- | --- |
| **Pulpit** | Sprawdź miesiąc, rok lub cały okres. Zobacz liczbę faktur, kwoty netto, VAT i brutto osobno dla każdej waluty, ostatnie dokumenty i czas eksportu kopii. |
| **Nowa faktura** | Dodaj pozycje z opisami i rabatami, sprawdź zestawienie według stawek VAT i obejrzyj podgląd A4 przed wystawieniem. |
| **Faktury** | Sortuj wyniki, filtruj po nabywcy, walucie i datach. Z menu wiersza otwórz podgląd, zapisz PDF, wydrukuj fakturę lub utwórz na jej podstawie nowy szkic. |
| **Wersje robocze** | Wróć do szkicu lub odzyskaj zmiany po awarii. Numer zostanie nadany przy wystawieniu. |
| **Kartoteki** | Sprawdź dane kontaktowe i dokumenty kontrahenta. Filtruj usługi i produkty, porównuj ceny netto i duplikuj wpisy katalogu. |
| **Ustawienia** | Uzupełnij dane firmy, sprawdź logo, następny numer i wygląd dokumentu. Dostosuj domyślne wartości, motyw i odstępy. |
| **Kopie zapasowe** | Ustaw harmonogram lokalny, wybierz katalog, sprawdź historię kopii i integralność bazy. Przed przywróceniem zobaczysz zawartość ZIP. |

## Instalacja

Jeśli masz gotowe wydanie, wybierz jeden z dwóch plików w lokalnym katalogu `dist/`. Jeśli pobierasz kod z GitHuba, przejdź do [instrukcji uruchomienia z kodu](#uruchomienie-z-kodu).

| Wariant | Plik | Sposób uruchomienia |
| --- | --- | --- |
| **Instalator MSI** | `DualZoneGarage-0.9.0-x64.msi` | Zainstaluj program na swoim koncie Windows i otwórz go z menu Start. |
| **Bez instalacji** | `dualzone-garage.exe` | Uruchom plik bezpośrednio. |

Pakiet testowy nie jest podpisany cyfrowo.

> [!IMPORTANT]
> Oba warianty korzystają z tego samego profilu. Przed pierwszym uruchomieniem na istniejącej bazie zamknij program i [skopiuj cały profil](#dane-i-kopie-zapasowe). Wersje 0.6.0, 0.7.0, 0.8.0 i 0.9.0 używają **schematu 6**. Przed migracją starszej bazy program tworzy i sprawdza kopię bezpieczeństwa. Wersja 0.5.0 nie otworzy schematu 6, a 0.6.0 nie obsługuje nowych szablonów. Do powrotu użyj kopii sprzed aktualizacji.

## Praca z interfejsem

- **Nawigacja** — przycisk obok tytułu zwija i rozwija menu. W wąskim oknie aplikacja sama pozostawia ikony z podpowiedziami. Menu **…** otwiera skróty do danych firmy, personalizacji i kopii zapasowych.
- **Wygląd** — w **Ustawienia → Personalizacja** wybierz motyw ciemny, jasny lub systemowy oraz odstępy komfortowe lub kompaktowe. Kliknij **Zapisz zmiany**.
- **Daty i liczby** — wpisz datę w formacie `RRRR-MM-DD` lub użyj kalendarza obok pola. W kwotach i ilościach możesz użyć przecinka lub kropki. Po najechaniu na ikonę błędu zobaczysz wskazówkę.
- **Wyszukiwanie** — w historii i kartotekach użyj przycisku **Szukaj** albo klawisza Enter. Listy mają po 10 wyników na stronie. Wybierz **Faktury** lub **Wersje robocze** i kliknij nagłówek kolumny, aby zmienić sortowanie. W kartotece kontrahentów ikona **↗** otwiera dane kontaktowe i powiązane dokumenty.
- **Przywracanie ustawień** — w wybranej sekcji użyj **Przywróć domyślne**, sprawdź formularz i zapisz zmiany. Funkcja obejmuje wartości domyślne, numerację, wygląd dokumentów i personalizację.
- **Powiadomienia** — potwierdzenia znikają po kilku sekundach. Komunikat błędu możesz zamknąć przyciskiem **×**.

### Skróty klawiaturowe

Naciśnij **Ctrl + K** lub wybierz lupę na górnym pasku. Wpisz fragment nazwy, np. „numer”, i zatwierdź pierwszy wynik klawiszem **Enter**. Inny wynik wybierzesz klawiszem **Tab**. Listę skrótów znajdziesz również w **Pomocy**.

| Skrót | Działanie |
| --- | --- |
| **Ctrl + N** | Otwiera nową fakturę. Przy niezapisanych zmianach program pyta o ich odrzucenie. |
| **Ctrl + S** | Zapisuje szkic bez nadawania numeru albo zmiany w formularzu. |
| **Ctrl + P** | Otwiera systemowe okno drukowania z podglądu wystawionej faktury. Domyślne ustawienia to kolor i 300 dpi. |
| **Ctrl + F** | Zaznacza tekst wyszukiwania na bieżącej liście. Z innych ekranów przechodzi do faktur. |
| **Ctrl + ,** | Otwiera dane firmy w ustawieniach. |
| **Esc** | Zamyka dialog, podgląd lub komunikat. W formularzu anuluje edycję z ochroną niezapisanych zmian. |
| **Tab** i **Shift + Tab** | Przenoszą fokus do następnej lub poprzedniej kontrolki, również w polach wielowierszowych. |
| **Ctrl + C**, **X**, **V** | Z przytrzymanym Ctrl kolejno kopiują, wycinają i wklejają tekst. |
| **Ctrl + Z**, **Ctrl + Y** | Cofają i ponawiają edycję tekstu. |

Przy powrocie do listy w tej samej sesji program pamięta stronę i przewinięcie. Po ponownym uruchomieniu przywraca położenie i rozmiar okna, zwinięcie menu oraz ostatnie zastosowane filtry i sortowanie każdej listy. Gdy brakuje dokumentu, wybierz **Wyczyść**. W kartotece usuń tekst wyszukiwania, naciśnij Enter i w razie potrzeby wybierz **Wszystkie**.

## Pierwsza faktura

1. **Skonfiguruj firmę.** Uzupełnij dane sprzedawcy. Sprawdź format numeru faktury i kolejny numer w liczniku.
2. **Wybierz nabywcę.** Na pulpicie kliknij **Nowa faktura**. Zacznij wpisywać nazwę lub NIP i wybierz podpowiedź. Nowy wpis możesz zapisać przyciskiem **Dodaj do kartoteki**. Jeśli wracasz do szkicu, sprawdź zapisane w nim dane.
3. **Uzupełnij szczegóły.** Podaj datę wystawienia. W menu **Termin** wybierz płatność w dniu wystawienia albo za 7, 14 lub 30 dni. Możesz też wpisać własną datę. Po zmianie daty wystawienia ponownie sprawdź termin. Wybierz lub wpisz metodę płatności, walutę i status VAT sprzedawcy.
4. **Dodaj pozycje.** Wpisz je ręcznie lub wybierz z katalogu. Sprawdź jednostkę, cenę netto, ilość i oznaczenie VAT. Możesz dodać opis i procentowy rabat. Pod pozycjami znajdziesz zestawienie VAT i pole na dodatkowe uwagi widoczne na fakturze.
5. **Sprawdź podgląd.** Przycisk **Podgląd** pokazuje dokument bez przydzielania numeru. Kliknij **Wróć do edycji**. Wybierz **Zapisz szkic**, aby zachować bieżącą wersję. Gdy sprawdzisz wszystkie dane, wybierz **Wystaw fakturę** i potwierdź.
6. **Zapisz PDF lub wydrukuj dokument.** W sekcji **Faktury** wyszukaj fragment numeru lub nazwy nabywcy. Możesz zawęzić wyniki do zakresu dat wystawienia, włącznie z obiema datami granicznymi. Wybierz działanie w menu **…** przy fakturze lub otwórz **Podgląd**. Opcja **Utwórz szkic** kopiuje nabywcę i pozycje, aktualizuje daty i zachowuje oryginalną fakturę.

> [!NOTE]
> Numer zależy od daty wystawienia. Aplikacja przydziela go i zapisuje fakturę w jednej transakcji. Po wystawieniu dokumentu nie można edytować ani usunąć.

### Szablony, podgląd i druk

Wybierz szablon w **Ustawienia → Wygląd dokumentów**, zapisz ustawienia i otwórz **Podgląd** w edytorze faktury.

| Szablon | Wygląd |
| --- | --- |
| **Classic** | Granatowy nagłówek tabeli i siatka kolumn. |
| **Modern** | Prosty układ z zielonym akcentem i lekkimi liniami. |
| **[Dual Zone Garage](docs/example-invoice.pdf)** | Grafit, pomarańcz i fiolet w kolorach marki. |

Po aktualizacji z 0.6.0 wybór **DZG** odpowiada **Dual Zone Garage**. Zmiana szablonu lub logo dotyczy przyszłych dokumentów. Wystawione faktury zachowują swój wygląd.

- **Cała strona** pokazuje kartkę wraz ze stopką. **Szerokość** ułatwia czytanie tabeli. Przyciski **−** i **+** zmieniają skalę w zakresie 10–200%, a **1:1** przywraca 100%.
- Użyj strzałek lub kliknij miniaturę. Dla długich dokumentów podgląd wczytuje miniatury w grupach po cztery i udostępnia skok na początek oraz koniec.
- Po wystawieniu wybierz **Zapisz PDF** i podaj wolną nazwę. Program zachowa istniejący plik, jeśli nazwy się powtórzą. Dla numeru `1/2028` program zaproponuje `Faktura-1-2028.pdf`. Plik A4 zawiera tekst i osadzone czcionki [Lato](assets/fonts/OFL.txt).
- W podglądzie wystawionej faktury wybierz **Drukuj**, kolor lub skalę szarości oraz 150 albo 300 dpi. Druk bezpośrednio z listy faktur używa koloru i 300 dpi. Program dopasowuje kartkę do dostępnego obszaru wydruku.

### Autozapis i odzyskiwanie

Program zapisuje kopię awaryjną w lokalnej bazie po około 0,9 s przerwy w edycji. Przy ciągłym pisaniu zleca zapis po około 4 s. Stan zapisu widać przy podsumowaniu kwot. Przy błędzie użyj **Zapisz szkic** i sprawdź dostęp do profilu oraz wolne miejsce.

Po awarii aplikacja przenosi ostatnią zapisaną kopię do **Wersji roboczych** jako osobny szkic i podaje jego identyfikator na pulpicie. Poprzedni ręczny zapis pozostaje dostępny. Zmiany po ostatnim udanym autozapisie mogą przepaść. Zapis ręczny, wystawienie lub potwierdzone odrzucenie zmian usuwa kopię awaryjną. Nadal wykonuj kopie ZIP bazy i plików firmy.

### Numeracja

W **Ustawienia → Numeracja** wpisz wzór z jednym tokenem `{counter}`. Dla resetu rocznego dodaj `{year}`, a dla miesięcznego także `{month}`. Możesz użyć `{prefix}`. Podgląd pokazuje trzy kolejne dostępne numery dla bieżącej daty. Program pomija zajęte numery i prosi o potwierdzenie zmiany ustawień. Po powrocie do wcześniejszego okresu korzysta z zapisanego dla niego licznika.

<details>
<summary><strong>Jak aplikacja oblicza netto, VAT i brutto?</strong></summary>

| Pole | Zasada |
| --- | --- |
| Cena jednostkowa netto | Do dwóch miejsc po przecinku. Program przechowuje kwotę jako całkowitą liczbę groszy. |
| Ilość | Do trzech miejsc po przecinku. |
| Rabat | Od 0 do 100% z dokładnością do dwóch miejsc. Puste pole oznacza brak rabatu. |
| VAT | Stawka procentowa z dokładnością do dwóch miejsc po przecinku albo oznaczenie `zw` lub `np`. |
| Waluta | Kod trzyliterowy. Aplikacja obsługuje waluty z dwiema cyframi po przecinku. |

Program mnoży cenę netto przez ilość i stosuje rabat do wyniku przed zaokrągleniem. Wartość netto pozycji po rabacie zaokrągla do grosza od połowy w górę. Od zaokrąglonego netto oblicza VAT i zaokrągla go w ten sam sposób. Na końcu sumuje zaokrąglone kwoty pozycji.

Oznaczenie VAT podaje użytkownik. Program łączy równoważne zapisy stawki, np. `23` i `23,00%`. Oznaczenia `0%`, `zw` i `np` pozostają osobno. [Przykłady i zakres weryfikacji z księgowym](docs/verification-0.6.0.md).

</details>

## Dane i kopie zapasowe

Aplikacja przechowuje profil lokalnie. Aby go otworzyć, wklej poniższą ścieżkę w pasku adresu Eksploratora plików.

```text
%APPDATA%\pl.dualzonegarage.invoices
```

- **Przed aktualizacją** zamknij aplikację i skopiuj cały katalog profilu w bezpieczne miejsce.
- **Podczas pracy** korzystaj z kopii ZIP. Program sprawdza integralność archiwum i prosi o potwierdzenie przed odtworzeniem danych.
- **Po odinstalowaniu** przez MSI profil pozostaje na dysku.

Plik `view.json` w profilu przechowuje ustawienia widoku, w tym tekst zastosowanych filtrów, który może zawierać nazwę klienta lub numer faktury. Plik jest lokalny i pozostaje poza ZIP. Po odtworzeniu kopii program resetuje filtry. Aby przywrócić domyślny układ, zamknij aplikację i zmień nazwę samego pliku `view.json`.

### Jak ustawić kopie automatyczne

Wybierz **Kopie zapasowe → Kopie automatyczne**. Ustawienia zapisują się od razu. Program sprawdza termin przy uruchomieniu i co minutę podczas pracy. Zaległą kopię wykona po ponownym otwarciu programu.

| Ustawienie | Domyślnie | Dostępne opcje |
| --- | --- | --- |
| Częstotliwość | Codziennie | Co godzinę, co 24 godziny, co 7 dni lub wyłączone |
| Katalog | `backups\` w profilu | **Wybierz katalog** na dysku lokalnym lub zewnętrznym |
| Liczba kopii | 7 | 3, 7, 14 albo 30 |

Po zapisaniu i zweryfikowaniu nowej kopii program może usunąć starsze, niezmienione kopie automatyczne z wybranego katalogu. Kopie ręczne, pliki z poprzedniego katalogu i kopie bezpieczeństwa zostają na dysku. Gdy dysk jest odłączony, podłącz go ponownie lub wybierz inny katalog.

**Ostatnia poprawna kopia** wskazuje najnowszy zarejestrowany ZIP zgodny z odciskiem zapisanym przy tworzeniu. **Odśwież** ponawia sprawdzenie. **Sprawdź** w historii otwiera szczegóły po pełnej weryfikacji archiwum. Historia obejmuje do 200 wpisów od wersji 0.8.0. Czas ostatniego ręcznego eksportu jest osobną informacją.

### Przenoszenie danych i odzyskiwanie

1. Na komputerze źródłowym wybierz **Utwórz kopię**. Przenieś utworzony ZIP na drugi komputer na chronionym nośniku.
2. W aplikacji docelowej wybierz **Kopie zapasowe → Przywróć z kopii**. Porównaj datę, wersję, rozmiar i liczby faktur, szkiców, kontrahentów oraz pozycji katalogu.
3. Potwierdź wyłącznie właściwą kopię. Operacja zastępuje bazę i zasoby firmy. Przed podmianą program zapisuje bieżący stan w `recovery\`. Harmonogram i historia pozostają na komputerze docelowym.
4. Wybierz **Sprawdź integralność** i sprawdź ostatni dokument. Po migracji sprawdź także ustawienia firmy oraz numerację.

Jeżeli uszkodzona baza uniemożliwia uruchomienie, zamknij aplikację i zabezpiecz cały katalog profilu, w tym `recovery\` i `backups\`. Zachowaj oryginał pod inną nazwą. Uruchom program z nowym profilem i przywróć ostatni sprawdzony ZIP. Bez prawidłowej kopii zachowaj uszkodzone pliki do odzyskiwania.

> [!IMPORTANT]
> ZIP zawiera dane firmy i klientów. Program nie szyfruje archiwum. Ogranicz dostęp do katalogu i trzymaj dodatkową kopię na osobnym nośniku. Nie uruchamiaj dwóch wersji na tym samym profilu.

### Lokalny dziennik błędów

W razie błędu program może utworzyć plik `errors.log` w katalogu profilu. Wpis zawiera czas w sekundach od początku epoki Unix, wersję aplikacji i kategorię zdarzenia. Program nie zapisuje w tym pliku treści komunikatów, ścieżek, danych klientów ani faktur. Po osiągnięciu 512 KiB przestaje dopisywać kolejne wpisy. Dziennik pozostaje poza kopią ZIP.

## Ograniczenia wydania testowego

- **Zakres funkcji.** Aplikacja nie obsługuje korekt, KSeF ani wysyłki faktur. Status VAT firmy i oznaczenia podatku podaje użytkownik.
- **Przed użyciem produkcyjnym** zweryfikuj szablon i obliczenia z księgowym. [Przykładowa faktura PDF](docs/example-invoice.pdf) zawiera wyłącznie dane testowe.
- **Podgląd i druk.** Czcionka systemowa Consolas jest potrzebna tylko dla faktur wystawionych przed 0.7.0. Druk korzysta z Windows PowerShell, .NET i systemowego okna drukarki. Przy dużych dokumentach przygotowanie podglądu lub wydruku może potrwać dłużej.

## Kompilacja i testy

Aplikacja jest napisana w Rust. Interfejs korzysta z GPUI Kit i GPUI 0.3, w tym z gotowych kontrolek edycji tekstu. Biblioteka `rfd` obsługuje systemowe okna wyboru plików i potwierdzeń.

### Uruchomienie z kodu

Zainstaluj Rust stable x64 MSVC z Cargo, narzędzia Visual Studio do programowania w C++, Windows SDK i CMake.

Otwórz PowerShell w katalogu projektu i uruchom aplikację.

```powershell
cargo run --locked
```

Pierwsza kompilacja pobiera zależności. Gdy są już dostępne lokalnie, możesz użyć `cargo run --locked --offline`.

### Weryfikacja

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

[Konfiguracja GitHub Actions](.github/workflows/ci.yml) obejmuje również sprawdzenie kodu aplikacji pod kątem `unwrap()`, `expect()` i `panic!` oraz audyt RustSec. Lokalnie audyt można wykonać poleceniem `cargo audit --file Cargo.lock` po zainstalowaniu narzędzia `cargo-audit`. Pobranie aktualnej bazy zgłoszeń wymaga internetu.

[Testy integracyjne](tests/invoice_flow.rs) obejmują m.in. wycofywanie transakcji, współbieżność, kopie zapasowe i PDF. [Testy dokumentów](tests/document_output.rs) obejmują trzy szablony, zgodność starszych faktur, dokument z 1000 pozycji i oba rozmiary wydruku. [Próby awarii](tests/data_safety.rs) obejmują wymuszone zakończenie procesu testowego, limit stron SQLite, utratę prawa zapisu do folderu tymczasowego, uszkodzenia oraz transfer między profilami. Dwa dodatkowe testy wymagają pulpitu Windows i korzystają z osobnych profili tymczasowych.

<details>
<summary><strong>Przykłady PDF i obrazy do porównania</strong></summary>

```powershell
$env:DZ_TEST_PDF = '1'
try {
    cargo test --locked --test document_output -- --nocapture
} finally {
    Remove-Item Env:DZ_TEST_PDF
}
```

W `target/verify070/` powstają dokumenty z fikcyjnymi danymi i obrazy stron. Porównaj numerację, nagłówki, marginesy, polskie znaki i kwoty na pierwszej i ostatniej stronie. Dla przykładu `dzg.pdf` suma brutto wynosi 444,63 PLN, a dla `multi.pdf` wynosi 5156,61 PLN. Plik `long.pdf` zawiera 1000 pozycji i 67 stron.

</details>

<details>
<summary><strong>Test renderowania ekranów GPUI</strong></summary>

```powershell
cargo test --locked --bin dualzone-garage renders_all_pages -- --ignored --nocapture
```

Test sprawdza 16 widoków w trzech motywach i obu gęstościach, wpisywanie tekstu i zmianę fokusu, szybką nawigację, ponowne kliknięcia, próbę zamknięcia podczas operacji oraz zapis szkicu, anulowanie, wystawienie z testowym potwierdzeniem i podgląd. W sekcji kopii kontroluje utworzenie ZIP, zmianę częstotliwości i limitu oraz integralność dokumentów. W podglądzie sprawdza zmianę strony, miniatury, zachowanie powiększenia i granice obrazu po dopasowaniu. Po zamknięciu testowego okna bez odrzucania zmian sprawdza odzyskanie ostatniej edycji w ponownie otwartej bazie.

Test sprawdza również skróty w aktywnym polu tekstowym, cofanie i ponawianie, wyszukiwanie funkcji, zamknięcie dialogu oraz powrót do filtrów i przewinięcia. Opcjonalna zmienna `DZ_TEST_CLIPBOARD=1` włącza kopiowanie, wycinanie i wklejanie testowego tekstu. Używaj jej na testowym pulpicie. Test próbuje odtworzyć poprzednią zawartość schowka obsługiwaną przez GPUI.

Zmienna `DZ_TEST_SCALE` w teście ustawia rozmiar okna odpowiadający przestrzeni dostępnej na ekranie Full HD. Przyjmuje procent od `100` do `200` lub `minimum` dla okna 680 × 440. Test nie zmienia ustawień DPI Windows.

</details>

<details>
<summary><strong>Wydajność rejestru, PDF i interfejsu</strong></summary>

```powershell
cargo test --locked --test invoice_flow large_register_and_pdf -- --ignored --nocapture
$env:DZ_PERF_ROUNDS = '1200'
try {
    cargo test --locked --bin dualzone-garage renders_all_pages -- --ignored --nocapture
} finally {
    Remove-Item Env:DZ_PERF_ROUNDS
}
```

[Pierwsza próba](tests/invoice_flow/performance.rs) mierzy jednostronicowy PDF i odczyty z tymczasowej bazy przy 10, 50 i 100 tys. dokumentów. Każdy pomiar obejmuje pięć powtórzeń. [Druga próba](src/ui/performance.rs) dodaje do testu GPUI 300 klatek przewijania Pomocy oraz po sześć zmian widoku na rundę. Wymaga widocznego okna. [Wyniki i warunki pomiarów](PROJECT_PLAN.md#testy-i-wyniki) dotyczą konkretnego komputera.

</details>

<details>
<summary><strong>Interaktywny test wystawiania faktury</strong></summary>

```powershell
cargo test --locked --test invoice_flow interactive_invoice -- --ignored --nocapture
```

1. Otwórz szkic z pulpitu i wpisz `Łódź` w polu miejsca wystawienia.
2. Dodaj usługę z katalogu. Sprawdź, czy formularz pokazuje nową pozycję i sumę **131,97 PLN brutto**.
3. Aby sprawdzić podział stron, wpisz długi, wielowierszowy opis pozycji. Otwórz **Podgląd**, sprawdź oznaczenie **BEZ NUMERU**, przejdź do ostatniej strony, przełącz **Szerokość** i **Cała strona**, a następnie wróć do edycji. Anuluj pierwsze potwierdzenie wystawienia. Sprawdź, czy pozycja przewijania formularza pozostała bez zmian.
4. Wystaw dokument w profilu testowym i zamknij aplikację.

Test ponownie otworzy bazę, sprawdzi zapis dokumentu, numer oraz kwoty, po czym usunie profil testowy. Pliki PDF wyeksportowane poza ten profil pozostaną na dysku.

</details>

### Kompilacja instalatora

Uruchom [skrypt budowania wydania](installer/build.ps1) w PowerShell 7 z katalogu projektu.

```powershell
./installer/build.ps1
```

Skrypt kompiluje aplikację w trybie `release`, pobiera WiX 3.14.1 i weryfikuje sumę SHA-256 pobranego archiwum.

| Katalog | Zawartość |
| --- | --- |
| `dist/` | Gotowe pliki EXE i MSI. Git pomija ten katalog. |
| `target/` | Pliki robocze Cargo i WiX. Po `cargo clean` kolejna kompilacja instalatora ponownie pobierze WiX. |

WiX zgłasza ostrzeżenie `ICE91` związane z instalacją w profilu użytkownika. Instalator obsługuje wyłącznie bieżące konto Windows.

### Dokumentacja projektu

- [Historia zmian](CHANGELOG.md) zawiera opis wydań i zasady wersjonowania.
- [Architektura aplikacji](architecture.md) opisuje odpowiedzialność warstw, przepływ danych i zabezpieczenia.
- [Plan projektu](PROJECT_PLAN.md) opisuje zakres aplikacji, strukturę kodu i etapy prac.
- [Archiwum Tauri 0.1.0](archive/tauri-0.1.0.zip) zawiera poprzedni kod i dokumentację. Możesz je pominąć przy kompilacji.

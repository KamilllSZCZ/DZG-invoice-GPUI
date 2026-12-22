<h1 align="center">Dual Zone Garage</h1>

<p align="center">
  <strong>Lokalny generator faktur dla Windows</strong><br>
  Przygotuj szkic, wystaw fakturę i zapisz ją jako PDF lub wydrukuj. Wszystko działa offline.
</p>

<p align="center">
  <code>Wydanie testowe 0.5.0</code> &nbsp; <code>Windows x64</code> &nbsp; <code>Rust + GPUI</code> &nbsp; <code>SQLite</code>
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
| **Nowa faktura** | Wybierz lub dodaj nabywcę, wyszukaj pozycje w katalogu, zmień ich kolejność i obejrzyj podgląd A4 przed wystawieniem. |
| **Faktury** | Sortuj wyniki, filtruj po nabywcy, walucie i datach. Z menu wiersza otwórz podgląd, zapisz PDF, wydrukuj fakturę lub utwórz na jej podstawie nowy szkic. |
| **Wersje robocze** | Wróć do edycji szkicu lub usuń go. Szkic pozostaje bez numeru do chwili wystawienia. |
| **Kartoteki** | Sprawdź dane kontaktowe i dokumenty kontrahenta. Filtruj usługi i produkty, porównuj ceny netto i duplikuj wpisy katalogu. |
| **Ustawienia** | Uzupełnij dane firmy, sprawdź logo, następny numer i wygląd dokumentu. Dostosuj domyślne wartości, motyw i odstępy. |
| **Kopie zapasowe** | Zapisz dane w archiwum ZIP i przywróć je po kontroli integralności oraz potwierdzeniu operacji. |

## Instalacja

Jeśli masz gotowe wydanie, wybierz jeden z dwóch plików w lokalnym katalogu `dist/`. Jeśli pobierasz kod z GitHuba, przejdź do [instrukcji uruchomienia z kodu](#uruchomienie-z-kodu).

| Wariant | Plik | Sposób uruchomienia |
| --- | --- | --- |
| **Instalator MSI** | `DualZoneGarage-0.5.0-x64.msi` | Zainstaluj program na swoim koncie Windows i otwórz go z menu Start. |
| **Bez instalacji** | `dualzone-garage.exe` | Uruchom plik bezpośrednio. |

Pakiet testowy nie jest podpisany cyfrowo.

> [!IMPORTANT]
> Oba warianty korzystają z tego samego profilu. Przed pierwszym uruchomieniem na istniejącej bazie zamknij program i [skopiuj cały profil](#dane-i-kopie-zapasowe). Pierwsze uruchomienie 0.5.0 automatycznie aktualizuje bazę do **schematu 5**. Wersja 0.4.0 nie otworzy zaktualizowanej bazy. Do powrotu potrzebna będzie kopia profilu sprzed aktualizacji.

## Praca z interfejsem

- **Nawigacja** — przycisk obok tytułu zwija i rozwija menu. W wąskim oknie aplikacja sama pozostawia ikony z podpowiedziami. Menu **…** otwiera skróty do danych firmy, personalizacji i kopii zapasowych.
- **Wygląd** — w **Ustawienia → Personalizacja** wybierz motyw ciemny, jasny lub systemowy oraz odstępy komfortowe lub kompaktowe. Kliknij **Zapisz zmiany**.
- **Daty i liczby** — wpisz datę w formacie `RRRR-MM-DD` lub użyj kalendarza obok pola. W kwotach i ilościach możesz użyć przecinka lub kropki. Po najechaniu na ikonę błędu zobaczysz wskazówkę.
- **Wyszukiwanie** — w historii i kartotekach użyj przycisku **Szukaj** albo klawisza Enter. Listy mają po 10 wyników na stronie. Wybierz **Faktury** lub **Wersje robocze** i kliknij nagłówek kolumny, aby zmienić sortowanie. W kartotece kontrahentów ikona **↗** otwiera dane kontaktowe i powiązane dokumenty.
- **Przywracanie ustawień** — w wybranej sekcji użyj **Przywróć domyślne**, sprawdź formularz i zapisz zmiany. Funkcja obejmuje wartości domyślne, numerację, wygląd dokumentów i personalizację.
- **Powiadomienia** — potwierdzenia znikają po kilku sekundach. Komunikat błędu możesz zamknąć przyciskiem **×**.

## Pierwsza faktura

1. **Skonfiguruj firmę.** Uzupełnij dane sprzedawcy. Sprawdź format numeru faktury i kolejny numer w liczniku.
2. **Wybierz nabywcę.** Na pulpicie kliknij **Nowa faktura**. Zacznij wpisywać nazwę lub NIP i wybierz podpowiedź. Nowy wpis możesz zapisać przyciskiem **Dodaj do kartoteki**. Jeśli wracasz do szkicu, sprawdź zapisane w nim dane.
3. **Uzupełnij szczegóły.** Wybierz lub wpisz daty, podaj metodę płatności, trzyliterowy kod waluty i status VAT sprzedawcy. Wartości domyślne dotyczą nowych formularzy.
4. **Dodaj pozycje.** Wpisz je ręcznie lub wybierz z katalogu. Sprawdź ceny netto, ilości i oznaczenia VAT, szczególnie w przypadku pozycji ze starszego katalogu.
5. **Sprawdź podgląd.** Przycisk **Podgląd** pokazuje dokument bez przydzielania numeru. Kliknij **Wróć do edycji**. Wybierz **Zapisz szkic**, aby wrócić do dokumentu bez przydzielania numeru. Gdy sprawdzisz wszystkie dane, wybierz **Wystaw fakturę** i potwierdź.
6. **Zapisz PDF lub wydrukuj dokument.** W sekcji **Faktury** wyszukaj fragment numeru lub nazwy nabywcy. Możesz zawęzić wyniki do zakresu dat wystawienia, włącznie z obiema datami granicznymi. Wybierz działanie w menu **…** przy fakturze lub otwórz **Podgląd**. Opcja **Utwórz szkic** kopiuje nabywcę i pozycje, aktualizuje daty i zachowuje oryginalną fakturę.

> [!NOTE]
> Numer zależy od daty wystawienia. Aplikacja przydziela go i zapisuje fakturę w jednej transakcji. Po wystawieniu dokumentu nie można edytować ani usunąć.

<details>
<summary><strong>Jak aplikacja oblicza netto, VAT i brutto?</strong></summary>

| Pole | Zasada |
| --- | --- |
| Cena jednostkowa netto | Do dwóch miejsc po przecinku. Program przechowuje kwotę jako całkowitą liczbę groszy. |
| Ilość | Do trzech miejsc po przecinku. |
| VAT | Stawka procentowa z dokładnością do dwóch miejsc po przecinku albo oznaczenie `zw` lub `np`. |
| Waluta | Kod trzyliterowy. Aplikacja obsługuje waluty z dwiema cyframi po przecinku. |

Dla każdej pozycji program zaokrągla wartość netto do grosza, od połowy w górę. Od zaokrąglonego netto oblicza VAT i zaokrągla go w ten sam sposób. Na końcu sumuje zaokrąglone kwoty pozycji.

Oznaczenie VAT podaje użytkownik. Sam katalog produktów i usług nie oblicza podatku.

</details>

## Dane i kopie zapasowe

Aplikacja przechowuje profil lokalnie. Aby go otworzyć, wklej poniższą ścieżkę w pasku adresu Eksploratora plików.

```text
%APPDATA%\pl.dualzonegarage.invoices
```

- **Przed aktualizacją** zamknij aplikację i skopiuj cały katalog profilu w bezpieczne miejsce.
- **Podczas pracy** korzystaj z kopii ZIP. Program sprawdza integralność archiwum i prosi o potwierdzenie przed odtworzeniem danych.
- **Po odinstalowaniu** przez MSI profil pozostaje na dysku.

Od wersji 0.5.0 aplikacja zapamiętuje w profilu czas ostatniego udanego eksportu ZIP. To informacja o eksporcie, bez sprawdzania dostępności pliku. Dla dokumentów sprzed aktualizacji kolejność ostatnich zmian wynika z identyfikatora do czasu kolejnego zapisu. Nie uruchamiaj dwóch wersji programu na tym samym profilu.

### Lokalny dziennik błędów

W razie błędu program może utworzyć plik `errors.log` w katalogu profilu. Wpis zawiera czas w sekundach od początku epoki Unix, wersję aplikacji i kategorię zdarzenia. Program nie zapisuje w tym pliku treści komunikatów, ścieżek, danych klientów ani faktur. Po osiągnięciu 512 KiB przestaje dopisywać kolejne wpisy. Dziennik pozostaje poza kopią ZIP.

## Ograniczenia wydania testowego

- **Zakres funkcji.** Aplikacja nie obsługuje korekt, KSeF ani wysyłki faktur. Status VAT firmy i oznaczenia podatku podaje użytkownik.
- **Przed użyciem produkcyjnym** zweryfikuj szablon i obliczenia z księgowym. [Przykładowa faktura PDF](docs/example-invoice.pdf) zawiera wyłącznie dane testowe.
- **Podgląd i druk.** Do renderowania potrzebna jest czcionka systemowa Consolas. Druk korzysta z Windows PowerShell, .NET i systemowego okna drukarki. Przy dużych dokumentach przygotowanie podglądu lub wydruku może potrwać dłużej.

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

[Testy integracyjne](tests/invoice_flow.rs) obejmują m.in. wycofywanie transakcji, współbieżność, kopie zapasowe i PDF. Dwa dodatkowe testy wymagają pulpitu Windows i korzystają z osobnych profili tymczasowych.

<details>
<summary><strong>Test renderowania ekranów GPUI</strong></summary>

```powershell
cargo test --locked --bin dualzone-garage renders_all_pages -- --ignored --nocapture
```

Test sprawdza 16 widoków w trzech motywach i obu gęstościach, wpisywanie tekstu i zmianę fokusu, szybką nawigację, ponowne kliknięcia, próbę zamknięcia podczas operacji oraz zapis szkicu, anulowanie, wystawienie z testowym potwierdzeniem i podgląd.

Zmienna `DZ_TEST_SCALE` w teście ustawia rozmiar okna odpowiadający przestrzeni dostępnej na ekranie Full HD. Przyjmuje procent od `100` do `200` lub `minimum` dla okna 680 × 440. Test nie zmienia ustawień DPI Windows.

</details>

<details>
<summary><strong>Interaktywny test wystawiania faktury</strong></summary>

```powershell
cargo test --locked --test invoice_flow interactive_invoice -- --ignored --nocapture
```

1. Otwórz szkic z pulpitu i wpisz `Łódź` w polu miejsca wystawienia.
2. Dodaj usługę z katalogu. Sprawdź, czy formularz pokazuje nową pozycję i sumę **131,97 PLN brutto**.
3. Otwórz **Podgląd**, sprawdź oznaczenie **BEZ NUMERU** i wróć do edycji. Anuluj pierwsze potwierdzenie wystawienia. Sprawdź, czy pozycja przewijania formularza pozostała bez zmian.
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
- [Plan projektu](PROJECT_PLAN.md) opisuje zakres aplikacji, strukturę kodu i etapy prac.
- [Archiwum Tauri 0.1.0](archive/tauri-0.1.0.zip) zawiera poprzedni kod i dokumentację. Możesz je pominąć przy kompilacji.

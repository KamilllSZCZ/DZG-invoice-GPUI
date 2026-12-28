<p align="center">
  <img src="installer/garage.svg" alt="" width="72" height="72">
</p>

<h1 align="center">Dual Zone Garage</h1>

<p align="center">
  <strong>Faktury dla Windows. Od pierwszego szkicu do wydruku A4.</strong><br>
  Wystawiaj faktury, prowadź kartotekę kontrahentów i zapisuj dokumenty jako PDF.<br>
  Aplikacja działa lokalnie, bez konta i połączenia z internetem.
</p>

<p align="center">
  <code>Windows x64</code> &nbsp; <code>Polski interfejs</code> &nbsp; <code>Tryb offline</code>
</p>

<p align="center">
  <a href="#instalacja">Instalacja</a> ·
  <a href="#pierwsze-uruchomienie">Konfiguracja</a> ·
  <a href="#pierwsza-faktura">Pierwsza faktura</a> ·
  <a href="docs/example-invoice.pdf">Przykładowy PDF</a> ·
  <a href="#dane-i-kopie-zapasowe">Kopie danych</a> ·
  <a href="#kompilacja-i-testy">Dla programistów</a>
</p>

![Pulpit z kwotami netto, VAT i brutto, numeracją oraz ostatnią fakturą na danych demonstracyjnych](docs/screenshots/dashboard.png)

> [!NOTE]
> **Wersja 0.10.0 służy do testów.** Przed użyciem w firmie sprawdź z księgowym zakres danych, numerację, obliczenia i wygląd dokumentów. Program nie wysyła faktur do KSeF.

## Instalacja

Pobierz [wydanie testowe v0.10.0 dla Windows x64](https://github.com/KamilllSZCZ/DZG-invoice-GPUI/releases/tag/v0.10.0) lub [zbuduj aplikację ze źródeł](#kompilacja-i-testy). Na stronie wydania rozwiń **Assets** i wybierz jeden z dwóch plików. Po lokalnej kompilacji oba warianty znajdziesz w katalogu `dist/`.

| Wariant | Kiedy go wybrać | Uruchomienie |
| --- | --- | --- |
| **Instalator MSI** | Do codziennej pracy na jednym koncie Windows | Otwórz `DualZoneGarage-0.10.0-x64.msi`. Wybierz, czy dodać skrót na pulpicie. Po instalacji uruchom program z menu Start. |
| **Samodzielny EXE** | Gdy chcesz uruchomić program bez instalatora | Umieść `dualzone-garage.exe` w wybranym folderze i otwórz go. |

Oba warianty korzystają z **tego samego profilu Windows**. Skopiowanie samego EXE na inny komputer nie przenosi faktur. Do pracy z gotowym pakietem nie potrzebujesz narzędzi programistycznych.

<details>
<summary><strong>Jak sprawdzić pobrany plik?</strong></summary>

Pobierz także `SHA256SUMS.txt` z tego samego wydania. W PowerShell otwórz katalog pobierania i oblicz sumę dla wybranego pliku.

```powershell
Get-FileHash .\DualZoneGarage-0.10.0-x64.msi -Algorithm SHA256
Get-Content .\SHA256SUMS.txt
```

Porównaj całą wartość `Hash` z wierszem odpowiadającym nazwie pliku. Wielkość liter nie ma znaczenia. Przy rozbieżności nie uruchamiaj pakietu. Suma pomaga sprawdzić integralność pobranego pliku. Bieżące pakiety testowe nie mają podpisu cyfrowego.

</details>

**Aktualizacja.** Utwórz i sprawdź [kopię ZIP](#dane-i-kopie-zapasowe), zamknij wszystkie okna programu i zabezpiecz cały folder profilu. Uruchom MSI lub wymień samodzielny EXE. Jeżeli instalator wykryje działający program, zapisz pracę, zamknij aplikację i ponów instalację.

**Odinstalowanie.** Usuń Dual Zone Garage z listy aplikacji w ustawieniach Windows. Instalator usuwa program i jego skróty. Baza, logo i kopie zapasowe pozostają w profilu.

## Pierwsze uruchomienie

Na nowym profilu wybierz **Rozpocznij konfigurację** lub **Przywróć z kopii ZIP**. Jeśli chcesz najpierw obejrzeć program, wybierz **Skonfiguruj później**. Dane firmy i dokumentów zmienisz w **Ustawieniach**, a harmonogram w **Kopiach zapasowych**.

| Kreator konfiguracji | Edycja szkicu |
| :---: | :---: |
| [![Kreator pierwszego uruchomienia z opcją przywrócenia archiwum](docs/screenshots/setup.png)](docs/screenshots/setup.png) | [![Formularz faktury z danymi demonstracyjnymi i podsumowaniem kwot](docs/screenshots/draft.png)](docs/screenshots/draft.png) |

1. Po powitaniu wpisz nazwę i adres sprzedawcy. Uzupełnij dane rejestrowe i kontaktowe zgodnie z potrzebami firmy.
2. Opcjonalnie dodaj logo PNG lub JPEG. Wybierz szablon **Classic**, **Modern** albo **Dual Zone Garage**. Określ, które pola mają być widoczne na fakturze.
3. Ustaw domyślną walutę, sposób i termin płatności. Sprawdź wzór numeracji oraz podgląd kolejnych numerów.
4. Wybierz katalog i częstotliwość kopii. Sprawdź podsumowanie i wybierz **Przejdź do pulpitu**.

Przycisk **Zapisz i dalej** zapisuje bieżący formularz. Logo i harmonogram zapisują się od razu. Po zwykłym zamknięciu programu możesz wrócić do przerwanego kroku.

## Pierwsza faktura

1. Na pulpicie wybierz **Nowa faktura**. Wpisz dane nabywcy lub wybierz go z kartoteki po nazwie albo NIP.
2. Sprawdź daty, walutę i płatność. Podaj status VAT sprzedawcy oraz właściwe oznaczenia podatku przy pozycjach.
3. Dodaj usługi lub produkty ręcznie albo **Z katalogu**. Sprawdź ilość, jednostkę, cenę netto, rabaty i sumy według stawek VAT.
4. Otwórz **Podgląd**. Możesz wrócić do edycji albo wybrać **Zapisz szkic**. Szkic pozostaje edytowalny i nie zajmuje numeru.
5. Wybierz **Wystaw fakturę** i sprawdź dane w oknie potwierdzenia. Po zatwierdzeniu program przydzieli numer według daty wystawienia.
6. W sekcji **Faktury** wyszukaj dokument po numerze lub nabywcy. Otwórz podgląd, aby zapisać PDF albo wydrukować dokument w kolorze lub skali szarości.

> [!IMPORTANT]
> Po wystawieniu faktury nie można jej edytować ani usunąć. Zachowuje dane stron, ceny, kwoty, logo i wygląd z chwili wystawienia. Polecenie **Utwórz szkic** przygotowuje osobny dokument.

<details>
<summary><strong>Numeracja, kwoty i szablony</strong></summary>

- W **Ustawienia → Numeracja** użyj jednego znacznika `{counter}`. Przy resecie rocznym dodaj `{year}`, przy miesięcznym także `{month}`. Dostępny jest również `{prefix}`. Program pomija zajęte numery i przechowuje liczniki osobno dla każdego okresu.
- Wpisz cenę netto z dokładnością do dwóch miejsc po przecinku, ilość do trzech, rabat i stawkę procentową do dwóch. Akceptowane są przecinek i kropka. Oznaczenia `0%`, `zw` i `np` pozostają rozdzielone.
- Program stosuje rabat przed zaokrągleniem netto pozycji. Od zaokrąglonego netto oblicza VAT. Obie kwoty zaokrągla do grosza od połowy w górę, a potem sumuje pozycje. Waluty muszą mieć dwie cyfry ułamkowe.
- Podgląd, PDF i druk korzystają z tego samego układu A4. Wybierz **Cała strona** albo **Szerokość** i przechodź między stronami za pomocą miniatur. Wydruk obsługuje 150 i 300 dpi. PDF zawiera tekst i osadzone czcionki [Lato](assets/fonts/OFL.txt).

</details>

## Skróty klawiaturowe

| Skrót | Działanie |
| --- | --- |
| **Ctrl + N** | Otwórz formularz faktury |
| **Ctrl + S** | Zapisz szkic lub formularz |
| **Ctrl + P** | Drukuj z podglądu wystawionej faktury |
| **Ctrl + F** | Ustaw kursor w wyszukiwarce listy lub przejdź do faktur |
| **Ctrl + K** | Wyszukaj funkcję programu |
| **Ctrl + ,** | Otwórz ustawienia |
| **Esc** | Zamknij dialog, wróć lub anuluj edycję |
| **Tab** / **Shift + Tab** | Przejdź do następnego lub poprzedniego pola |

W **Ustawienia → Personalizacja** wybierz motyw jasny, ciemny lub systemowy oraz odstępy komfortowe lub kompaktowe. Program zapamiętuje układ okna, filtry i sortowanie. Jeśli dokumentu brakuje na liście, sprawdź zakres dat i wybierz **Wyczyść**.

## Dane i kopie zapasowe

Wklej `%APPDATA%\pl.dualzonegarage.invoices` w pasku adresu Eksploratora plików. Folder zawiera bazę SQLite, zasoby firmy i lokalne ustawienia. Jednocześnie z profilu może korzystać jedna instancja programu.

| Zabezpieczenie | Jak działa |
| --- | --- |
| **Autozapis formularza** | Podczas edycji powstaje kopia awaryjna. Po awarii program może odzyskać zmiany jako osobny szkic w **Wersjach roboczych**. |
| **Kopia ręczna** | Wybierz **Kopie zapasowe → Utwórz kopię**. Zapisz ZIP z bazą i zasobami firmy na osobnym nośniku. W historii użyj **Sprawdź**. |
| **Kopie automatyczne** | Domyślnie program zachowuje siedem kopii dziennych w `backups\`. Możesz wybrać katalog, interwał godzinowy, dzienny lub tygodniowy, limit 3, 7, 14 albo 30 kopii lub wyłączyć harmonogram. |
| **Kopia bezpieczeństwa** | Przed migracją bazy i przed przywróceniem archiwum program zachowuje stan danych w `recovery\`. |

Harmonogram działa podczas pracy programu. Zaległą kopię aplikacja wykona po uruchomieniu. Limit obejmuje tylko rozpoznane kopie automatyczne w aktywnym katalogu. Kopie ręczne i bezpieczeństwa pozostają na dysku.

> [!WARNING]
> Baza i pliki ZIP zawierają dane firmy i klientów. Aplikacja nie szyfruje ich samodzielnie. Ogranicz dostęp do profilu i nośników z kopiami.

### Przenoszenie danych i odzyskiwanie

1. Na komputerze źródłowym utwórz i zweryfikuj kopię ZIP. Przenieś ją na zabezpieczonym nośniku.
2. Na komputerze docelowym wybierz **Przywróć z kopii ZIP** w kreatorze albo **Kopie zapasowe → Przywróć z kopii**.
3. Porównaj datę i zawartość archiwum. Potwierdzenie zastąpi bieżącą bazę i zasoby firmy. Po przywróceniu sprawdź harmonogram na tym komputerze.
4. Wybierz **Sprawdź integralność**. Sprawdź też ostatnią fakturę, numerację i dane sprzedawcy.

Jeżeli program nie może otworzyć uszkodzonej bazy, zamknij go i zabezpiecz cały folder profilu łącznie z `backups\` i `recovery\`. Zachowaj oryginał pod inną nazwą. Uruchom program z nowym profilem i przywróć ostatni sprawdzony ZIP. Jeśli brakuje prawidłowej kopii, zachowaj oryginały do odzyskiwania.

<details>
<summary><strong>Ustawienia lokalne i diagnostyka</strong></summary>

- `backups.json` przechowuje harmonogram i historię kopii. Te ustawienia pozostają na komputerze docelowym.
- `view.json` zawiera układ okna, krok konfiguracji, sortowanie i tekst filtrów. Może zawierać nazwę klienta lub numer dokumentu. Aby przywrócić domyślny widok, zamknij program i zmień nazwę samego pliku `view.json`.
- `errors.log` zawiera czas, wersję programu i kategorię błędu. Plik ma limit 512 KiB. Dziennik oraz oba pliki ustawień pozostają poza ZIP.

</details>

## Kompilacja i testy

### Uruchomienie z kodu

Do rozwoju aplikacji potrzebujesz **Rust stable x64 MSVC**, Cargo, narzędzi Visual Studio do programowania w C++, Windows SDK i CMake. Uruchom polecenia w katalogu projektu. Pierwsza kompilacja pobierze zależności.

```powershell
cargo run --locked
```

### Weryfikacja

```powershell
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked
```

<details>
<summary><strong>Testy GPUI, wystawiania, kopii i dużego rejestru</strong></summary>

Pierwsze dwa polecenia wymagają pulpitu Windows. Testy korzystają z profili tymczasowych.

```powershell
cargo test --locked --bin dualzone-garage renders_all_pages -- --ignored --nocapture
cargo test --locked --test invoice_flow interactive_invoice -- --ignored --nocapture
cargo test --locked --test data_safety
cargo test --locked --test invoice_flow large_register_and_pdf -- --ignored --nocapture
```

**Próba interaktywna**

1. Otwórz przygotowany szkic z pulpitu i wpisz `Łódź` w polu miejsca wystawienia.
2. Dodaj usługę z katalogu. Sprawdź, czy suma brutto wynosi **131,97 PLN**.
3. Dodaj długi wielowierszowy opis. Sprawdź oznaczenie **BEZ NUMERU**, przejdź do ostatniej strony, przełącz **Szerokość** i **Cała strona**, a potem wróć do edycji.
4. Anuluj pierwsze potwierdzenie wystawienia. Sprawdź położenie formularza i treść aktywnego pola. Wystaw dokument testowy i zamknij okno. Test ponownie otworzy bazę i sprawdzi numer, kwoty i utrwalone dane.

**Dodatkowe tryby testów**

- `DZ_TEST_SCALE=minimum` ustawia okno 680 × 440. Wartość od `100` do `200` symuluje przestrzeń roboczą przy danej skali Full HD.
- `DZ_TEST_CLIPBOARD=1` włącza test schowka na testowym pulpicie. `DZ_PERF_ROUNDS` uruchamia pomiar nawigacji zamiast zwykłego scenariusza GPUI.
- `DZ_TEST_PDF=1` w połączeniu z `cargo test --locked --test document_output -- --nocapture` zapisuje przykładowe pliki do kontroli w `target/document-output/`. [Warunki prób i wyniki](PROJECT_PLAN.md#testy-i-wyniki) są opisane osobno.

</details>

### Pakiety Windows

W PowerShell 7 uruchom [skrypt wydania](installer/build.ps1). Pobierze WiX, sprawdzi sumę archiwum, skompiluje aplikację i przygotuje w `dist/` samodzielny EXE, instalator MSI oraz `SHA256SUMS.txt`.

```powershell
./installer/build.ps1
./installer/verify.ps1
```

[Windows CI](.github/workflows/ci.yml) uruchamia kontrole Rust, testy pakietów i audyt zależności. Zasady podpisywania oraz publikacji z tagu Git opisuje [plan projektu](PROJECT_PLAN.md#budowanie-i-dystrybucja).

<details>
<summary><strong>Próba instalacji na czystym Windowsie</strong></summary>

Po kompilacji przygotuj [zestaw dla Windows Sandbox](installer/sandbox.ps1). To polecenie tworzy pliki testowe bez instalowania aplikacji na komputerze gospodarza.

```powershell
./installer/test.ps1 -PrepareSandbox
```

Na komputerze z dostępnym Windows Sandbox otwórz plik `DualZoneGarage.wsb` ze ścieżki podanej przez skrypt. Pozostaw obok niego folder `bundle`. Przy przenoszeniu projektu wygeneruj konfigurację ponownie, ponieważ zawiera bezwzględną ścieżkę na komputerze gospodarza.

[Scenariusz](installer/test.ps1) uruchamia aplikację z MSI i samodzielny EXE, sprawdza aktualizację, skróty, ochronę otwartego programu i zachowanie danych po odinstalowaniu. Na zwykłym pulpicie wykonuj próby instalacji wyłącznie na pustym koncie testowym.

Poczekaj na komunikat **`Windows Installer tests passed`**. W Windows Sandbox samo sprawdzanie pojedynczego MSI może potrwać około dwóch minut. Skrypt wyświetla ścieżkę do dzienników przed rozpoczęciem instalacji. W razie błędu sprawdź je przed zamknięciem piaskownicy.

</details>

---

[Historia zmian](CHANGELOG.md) · [Architektura](architecture.md) · [Plan projektu](PROJECT_PLAN.md) · [Zasady pracy nad kodem](AGENTS.md)

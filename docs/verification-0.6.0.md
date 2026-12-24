# Sprawdzenie obliczeń faktury z rabatem

**Dual Zone Garage 0.6.0 · 23 grudnia 2026 · do weryfikacji przez księgowego**

Poniższe wyniki opisują działanie programu na fikcyjnych danych. Dobór stawek służy wyłącznie testom. Przed użyciem produkcyjnym ustal z księgowym, które zasady i oznaczenia odpowiadają rzeczywistym transakcjom firmy.

## Dokument kontrolny w PLN

Wprowadź pozycje w profilu testowym. W kolumnie „Cena” podano cenę jednostkową netto przed rabatem.

| Pozycja | Ilość | Cena | Rabat | Stawka VAT | Netto | VAT | Brutto |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Wymiana części | 1,5 | 12,99 | 10% | 23% | 17,54 | 4,03 | 21,57 |
| Usługa testowa | 1,25 | 100,00 | 12,50% | 8% | 109,38 | 8,75 | 118,13 |
| **Razem** | | | | | **126,92** | **12,78** | **139,70** |

W pierwszej pozycji 1,5 × 12,99 × 0,90 daje 17,5365. Program zaokrągla wynik do 17,54 i od tej kwoty oblicza 23% VAT. W drugiej pozycji 109,375 po zaokrągleniu daje 109,38. Każda pozycja jest liczona osobno. Sumy w zestawieniu VAT wynikają z dodania zaokrąglonych kwot.

## Przypadki graniczne

| Dane wejściowe | Wynik programu | Co sprawdzić |
| --- | --- | --- |
| 0,5 × 0,01 zł, rabat 50% | Netto 0,00 zł | Brak zaokrąglenia przed rabatem |
| 1 × 0,01 zł, rabat 50%, VAT 50% | Netto 0,01 zł, VAT 0,01 zł | Dwie wartości równe połowie grosza |
| Dwie pozycje po 0,5 × 0,01 zł, VAT 50%, bez rabatu | Netto 0,02 zł, VAT 0,02 zł | Suma po zaokrągleniu każdej pozycji |
| 1 × 100,00 zł, rabat 100% | Netto, VAT i brutto po 0,00 zł | Dopuszczalność pozycji o zerowej wartości w danym przypadku |
| Oznaczenia `0%`, `zw`, `np` | Trzy oddzielne grupy | Podstawa użycia i wymagany opis każdej grupy |

## Zakres konsultacji

- [ ] Potwierdzić podstawę rabatu, jego precyzję i kolejność zaokrągleń.
- [ ] Porównać obliczenia pozycji i sumy według stawek z niezależnym wyliczeniem.
- [ ] Potwierdzić zakres danych stron, daty, treść uwag i wymagane oznaczenia dla obsługiwanych transakcji.
- [ ] Sprawdzić reguły numerowania, w tym powrót do wcześniejszego okresu.
- [ ] Porównać kwoty w edytorze, podglądzie, na PDF i wydruku.

Wynik konsultacji, datę i ewentualne zastrzeżenia zachowaj poza publicznym repozytorium. Przykłady odpowiadają [testom obliczeń](../src/services/calculation.rs) i [testom integracyjnym](../tests/invoice_flow.rs).

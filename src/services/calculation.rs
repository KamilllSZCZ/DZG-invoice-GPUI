use super::directories::price;
use crate::errors::AppError;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub name: String,
    pub unit: String,
    pub quantity: String,
    pub net_price: String,
    pub tax: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub discount: String,
}
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Amounts {
    pub net: i64,
    pub vat: i64,
    pub gross: i64,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Calculated {
    pub price_grosz: i64,
    pub quantity_milli: i64,
    pub amounts: Amounts,
}

pub(crate) fn invalid(s: impl Into<String>) -> AppError {
    AppError::new("invoice", s)
}
fn overflow() -> AppError {
    invalid("Kwota przekracza zakres obliczeń.")
}
fn round(n: i128, d: i128) -> Result<i64, AppError> {
    i64::try_from((n + d / 2) / d).map_err(|_| overflow())
}
pub fn quantity(s: &str) -> Result<i64, AppError> {
    let err = || invalid("Ilość musi być dodatnia i mieć najwyżej trzy miejsca po przecinku.");
    let (a, b) = match s.trim().split_once([',', '.']) {
        Some((a, b)) if (1..=3).contains(&b.len()) => (a, b),
        None => (s.trim(), ""),
        _ => return Err(err()),
    };
    if a.is_empty() || !a.bytes().chain(b.bytes()).all(|v| v.is_ascii_digit()) {
        return Err(err());
    }
    format!("{a}{b:0<3}")
        .parse::<i64>()
        .ok()
        .filter(|n| *n > 0)
        .ok_or_else(err)
}
pub fn tax_rate(value: &str) -> Result<i64, AppError> {
    let tax = value.trim().to_lowercase();
    let rate = match tax.as_str() {
        "zw" | "np" => 0,
        s => price(s.strip_suffix('%').unwrap_or(s))
            .ok()
            .filter(|r| *r <= 10000)
            .ok_or_else(|| invalid("Wpisz stawkę od 0 do 100%, zw lub np."))?,
    };
    Ok(rate)
}
/// Percentage in basis points. A blank field means no discount.
pub fn discount_rate(raw: &str) -> Result<i64, AppError> {
    let s = raw.trim();
    if s.is_empty() {
        return Ok(0);
    }
    price(s.strip_suffix('%').unwrap_or(s))
        .ok()
        .filter(|n| *n <= 10000)
        .ok_or_else(|| {
            invalid("Rabat musi wynosić od 0 do 100% i mieć najwyżej dwa miejsca po przecinku.")
        })
}
pub fn tax_label(raw: &str) -> Result<String, AppError> {
    let text = raw.trim().to_lowercase();
    if matches!(text.as_str(), "zw" | "np") {
        return Ok(text);
    }
    let n = tax_rate(&text)?;
    let value = super::directories::display_price(n);
    Ok(format!(
        "{}%",
        value.trim_end_matches('0').trim_end_matches(',')
    ))
}
pub fn calculate(line: &Line) -> Result<Calculated, AppError> {
    let price_grosz = price(&line.net_price)?;
    let quantity_milli = quantity(&line.quantity)?;
    let rate = tax_rate(&line.tax)?;
    let payable = i128::from(10000 - discount_rate(&line.discount)?);
    let base = i128::from(price_grosz) * i128::from(quantity_milli);
    // Split before multiplying by basis points. The remainder is rounded only
    // after the discount, without overflowing i128 even for two i64::MAX inputs.
    const DIVISOR: i128 = 1000 * 10000;
    let whole = (base / DIVISOR) * payable;
    let fraction = round((base % DIVISOR) * payable, DIVISOR)?;
    let net = i64::try_from(whole + i128::from(fraction)).map_err(|_| overflow())?;
    let vat = round(i128::from(net) * i128::from(rate), 10000)?;
    Ok(Calculated {
        price_grosz,
        quantity_milli,
        amounts: Amounts {
            net,
            vat,
            gross: net.checked_add(vat).ok_or_else(overflow)?,
        },
    })
}
impl Amounts {
    fn add(&mut self, a: &Self) -> Result<(), AppError> {
        self.net = self.net.checked_add(a.net).ok_or_else(overflow)?;
        self.vat = self.vat.checked_add(a.vat).ok_or_else(overflow)?;
        self.gross = self.gross.checked_add(a.gross).ok_or_else(overflow)?;
        Ok(())
    }
}
pub fn rows(lines: &[Line]) -> Result<Vec<Calculated>, AppError> {
    lines
        .iter()
        .enumerate()
        .map(|(i, l)| {
            calculate(l).map_err(|e| invalid(format!("Pozycja {} • {}", i + 1, e.message)))
        })
        .collect()
}
pub fn sum(rows: &[Calculated]) -> Result<Amounts, AppError> {
    let mut total = Amounts::default();
    for row in rows {
        total.add(&row.amounts)?;
    }
    Ok(total)
}
pub fn totals(lines: &[Line]) -> Result<Amounts, AppError> {
    sum(&rows(lines)?)
}
pub fn by_tax(
    lines: &[Line],
    rows: &[Calculated],
) -> Result<std::collections::BTreeMap<String, Amounts>, AppError> {
    if lines.len() != rows.len() {
        return Err(invalid("Brakuje wyliczeń dla pozycji faktury."));
    }
    let mut rates = std::collections::BTreeMap::<String, Amounts>::new();
    for (line, row) in lines.iter().zip(rows) {
        rates
            .entry(tax_label(&line.tax)?)
            .or_default()
            .add(&row.amounts)?;
    }
    Ok(rates)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn line(q: &str, p: &str, t: &str) -> Line {
        Line {
            quantity: q.into(),
            net_price: p.into(),
            tax: t.into(),
            ..Default::default()
        }
    }
    #[test]
    fn rounds_each_line_half_up() {
        let a = line("0,5", "0,01", "50%");
        assert_eq!(
            totals(&[a.clone(), a]).unwrap(),
            Amounts {
                net: 2,
                vat: 2,
                gross: 4
            }
        );
        assert_eq!(
            calculate(&line("1.125", "10", "7,50")).unwrap().amounts.vat,
            84
        );
    }
    #[test]
    fn rejects_invalid_and_overflow() {
        for l in [
            line("0", "1", "0"),
            line("1.0001", "2", "zw"),
            line("1", "1", ""),
            line("1", "1", "101"),
            line("2", "92233720368547758,07", "np"),
        ] {
            assert!(calculate(&l).is_err())
        }
        let a = line("1", "92233720368547758,07", "zw");
        assert!(totals(&[a.clone(), a]).is_err());
    }
    #[test]
    fn mixed_rates() {
        assert_eq!(
            totals(&[
                line("2", "10", "23"),
                line("1", "2", "np"),
                line("1", "3", "zw")
            ])
            .unwrap()
            .gross,
            2960
        );
    }

    #[test]
    fn discounts_are_applied_before_rounding_the_line() {
        let mut a = line("0,5", "0,01", "50%");
        a.discount = "50".into();
        assert_eq!(calculate(&a).unwrap().amounts, Amounts::default());
        a.quantity = "1".into();
        assert_eq!(
            calculate(&a).unwrap().amounts,
            Amounts {
                net: 1,
                vat: 1,
                gross: 2
            }
        );
        a.discount = "100%".into();
        assert_eq!(calculate(&a).unwrap().amounts, Amounts::default());
        for raw in ["-1", "101", "100.01", "0.001", "1%%", "zw", "%"] {
            a.discount = raw.into();
            assert!(calculate(&a).is_err(), "{raw}");
        }
    }

    #[test]
    fn maximal_inputs_never_overflow_intermediate_products() {
        let mut a = line("9223372036854775,807", "92233720368547758,07", "100");
        assert!(calculate(&a).is_err());
        a.discount = "100".into();
        assert_eq!(calculate(&a).unwrap().amounts.gross, 0);
        a.quantity = "2".into();
        a.tax = "np".into();
        a.discount = "50".into();
        assert_eq!(calculate(&a).unwrap().amounts.gross, i64::MAX);
        a.tax = "0.01".into();
        assert!(calculate(&a).is_err());
        assert_eq!(calculate(&line("0.001", "5", "0")).unwrap().amounts.net, 1);
        assert_eq!(
            calculate(&line("0.001", "4.99", "0")).unwrap().amounts.net,
            0
        );
    }

    #[test]
    fn vat_summary_merges_numeric_spellings_but_not_exemptions() {
        let lines =
            ["23", "23,00%", "23.0", "0", "ZW", "np", "7,50%"].map(|tax| line("1", "1", tax));
        let calculated = rows(&lines).unwrap();
        let rates = by_tax(&lines, &calculated).unwrap();
        assert_eq!(rates.len(), 5);
        assert_eq!(
            rates["23%"],
            Amounts {
                net: 300,
                vat: 69,
                gross: 369
            }
        );
        for key in ["0%", "zw", "np"] {
            assert_eq!(rates[key].gross, 100);
        }
        assert_eq!(rates["7,5%"].vat, 8);
        assert_eq!(
            rates.values().map(|a| a.gross).sum::<i64>(),
            totals(&lines).unwrap().gross
        );
        assert!(by_tax(&lines, &calculated[1..]).is_err());
    }
}

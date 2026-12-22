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
pub fn calculate(line: &Line) -> Result<Calculated, AppError> {
    let price_grosz = price(&line.net_price)?;
    let quantity_milli = quantity(&line.quantity)?;
    let rate = tax_rate(&line.tax)?;
    let net = round(i128::from(price_grosz) * i128::from(quantity_milli), 1000)?;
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
pub fn totals(lines: &[Line]) -> Result<Amounts, AppError> {
    let mut t = Amounts::default();
    for (i, line) in lines.iter().enumerate() {
        let a = calculate(line)
            .map_err(|e| invalid(format!("Pozycja {} • {}", i + 1, e.message)))?
            .amounts;
        t.net = t.net.checked_add(a.net).ok_or_else(overflow)?;
        t.vat = t.vat.checked_add(a.vat).ok_or_else(overflow)?;
        t.gross = t.gross.checked_add(a.gross).ok_or_else(overflow)?;
    }
    Ok(t)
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
}

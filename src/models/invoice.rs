use super::settings::{DocumentAppearanceSettings, DocumentDefaults, SellerProfile};
use crate::services::{
    calculation::{Amounts, Calculated, Line},
    directories::Customer,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    pub customer_id: Option<i64>,
    pub buyer: Customer,
    pub issued: String,
    pub sold: String,
    pub due: String,
    pub method: String,
    pub currency: String,
    pub place: String,
    pub notes: String,
    #[serde(default)]
    pub extra_notes: String,
    pub vat_status: String,
    pub lines: Vec<Line>,
}
pub fn payment_due(issued: &str, days: u32) -> Option<String> {
    if days > 3650 {
        return None;
    }
    let date = issued.parse::<jiff::civil::Date>().ok()?;
    if date.year() < 1 || date.to_string() != issued {
        return None;
    }
    date.checked_add(jiff::Span::new().days(i64::from(days)))
        .ok()
        .map(|date| date.to_string())
}
impl Draft {
    pub fn new(defaults: &DocumentDefaults) -> Self {
        let date = jiff::Zoned::now().date();
        Self {
            issued: date.to_string(),
            sold: date.to_string(),
            due: defaults
                .payment_term_days
                .and_then(|n| payment_due(&date.to_string(), n))
                .unwrap_or_default(),
            method: defaults.payment_method.clone().unwrap_or_default(),
            currency: defaults.currency.clone().unwrap_or_default(),
            place: defaults.issue_place.clone().unwrap_or_default(),
            notes: defaults.notes.clone().unwrap_or_default(),
            ..Self::default()
        }
    }
}
// Missing on snapshots issued before 0.7. Keep their original renderer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocumentLayout {
    #[default]
    Legacy,
    A4V1,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Invoice {
    #[serde(default)]
    pub layout: DocumentLayout,
    pub number: String,
    pub seller: SellerProfile,
    pub appearance: DocumentAppearanceSettings,
    pub logo: Option<String>,
    pub data: Draft,
    pub amounts: Amounts,
    pub rows: Vec<Calculated>,
}
#[derive(Clone, Debug)]
pub struct Summary {
    pub id: i64,
    pub number: Option<String>,
    pub customer: String,
    pub date: String,
    pub gross: Option<i64>,
    pub currency: String,
}

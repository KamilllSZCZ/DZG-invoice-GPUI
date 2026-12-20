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
    pub vat_status: String,
    pub lines: Vec<Line>,
}
impl Draft {
    pub fn new(defaults: &DocumentDefaults) -> Self {
        let date = jiff::Zoned::now().date();
        Self {
            issued: date.to_string(),
            sold: date.to_string(),
            due: defaults
                .payment_term_days
                .and_then(|n| date.checked_add(jiff::Span::new().days(i64::from(n))).ok())
                .map(|d| d.to_string())
                .unwrap_or_default(),
            method: defaults.payment_method.clone().unwrap_or_default(),
            currency: defaults.currency.clone().unwrap_or_default(),
            place: defaults.issue_place.clone().unwrap_or_default(),
            notes: defaults.notes.clone().unwrap_or_default(),
            ..Self::default()
        }
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Invoice {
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

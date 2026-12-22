//! Read-only projections. Never load a logo or a full snapshot for a list.
use super::{backup, calculation::Amounts, invoices::date};
use crate::{db::DatabaseState, errors::AppError, models::invoice::Summary};
use std::collections::BTreeMap;

#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    #[default]
    Date,
    Number,
    Buyer,
    Gross,
    Currency,
    Recent,
}
#[derive(Default, Clone)]
pub struct Filter {
    pub query: String,
    pub from: String,
    pub to: String,
    pub buyer: String,
    pub currency: String,
    pub customer_id: Option<i64>,
    pub issued: Option<bool>,
    pub sort: Sort,
    pub ascending: bool,
}
#[derive(Default)]
pub struct Results {
    pub rows: Vec<Summary>,
    pub count: usize,
}

fn summary(row: &rusqlite::Row<'_>) -> rusqlite::Result<Summary> {
    Ok(Summary {
        id: row.get(0)?,
        number: row.get(1)?,
        customer: row.get(2)?,
        date: row.get(3)?,
        gross: row.get(4)?,
        currency: row.get(5)?,
    })
}

pub fn search(
    db: &DatabaseState,
    f: &Filter,
    page: usize,
    size: usize,
) -> Result<Results, AppError> {
    for bound in [&f.from, &f.to] {
        if !bound.is_empty() {
            date(bound)?;
        }
    }
    if !f.from.is_empty() && !f.to.is_empty() && f.from > f.to {
        return Err(AppError::new("invoice", "Sprawdź kolejność dat."));
    }
    let sort = match f.sort {
        Sort::Date => "issue_date",
        Sort::Number if f.issued == Some(false) => "id",
        Sort::Number => "number COLLATE NOCASE",
        Sort::Buyer => "customer COLLATE NOCASE",
        Sort::Gross => "gross_grosz",
        Sort::Currency => "currency",
        Sort::Recent => "revision",
    };
    let dir = if f.ascending { "ASC" } else { "DESC" };
    let query = f.query.trim().to_lowercase();
    let buyer = f.buyer.trim().to_lowercase();
    db.with_connection(|c| {
        let where_sql = "WHERE (?1 IS NULL OR (number IS NOT NULL)=?1)
                 AND (?2='' OR issue_date>=?2) AND (?3='' OR issue_date<=?3)
                 AND (?4='' OR currency=?4 COLLATE NOCASE)
                 AND (?5 IS NULL OR customer_id=?5)";
        let currency = f.currency.trim();
        let params = rusqlite::params![f.issued, f.from, f.to, currency, f.customer_id];
        let mut sql = format!(
            "SELECT id,number,customer,issue_date,gross_grosz,currency
                 FROM invoices {where_sql} ORDER BY {sort} {dir},id {dir}"
        );
        let start = page.saturating_mul(size);
        if buyer.is_empty() && query.is_empty() {
            // The common case can stay entirely in SQLite, even for large archives.
            let count = c.query_row(
                &format!("SELECT count(*) FROM invoices {where_sql}"),
                params,
                |row| row.get::<_, i64>(0),
            )? as usize;
            if start >= count || size == 0 {
                return Ok(Results {
                    count,
                    rows: Vec::new(),
                });
            }
            sql.push_str(" LIMIT ?6 OFFSET ?7");
            let mut stmt = c.prepare(&sql)?;
            let rows = stmt
                .query_map(
                    rusqlite::params![
                        f.issued,
                        f.from,
                        f.to,
                        currency,
                        f.customer_id,
                        size.min(count) as i64,
                        start as i64
                    ],
                    summary,
                )?
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(Results { rows, count });
        }
        let mut stmt = c.prepare(&sql)?;
        let mut rows = stmt.query(params)?;
        let mut result = Results::default();
        while let Some(row) = rows.next()? {
            // SQLite NOCASE alone does not fold Polish characters.
            let name = row.get::<_, String>(2)?.to_lowercase();
            if !name.contains(&buyer) {
                continue;
            }
            if !name.contains(&query) {
                let id: i64 = row.get(0)?;
                if !row
                    .get::<_, Option<String>>(1)?
                    .unwrap_or_else(|| format!("Szkic #{id}"))
                    .to_lowercase()
                    .contains(&query)
                {
                    continue;
                }
            }
            if result.count >= start && result.rows.len() < size {
                result.rows.push(summary(row)?);
            }
            result.count += 1;
        }
        Ok(result)
    })
}
#[derive(Default, Clone, Copy, PartialEq, Eq)]
pub enum Period {
    #[default]
    Month,
    Year,
    All,
}
#[derive(Default)]
pub struct Overview {
    pub issued: usize,
    pub drafts: usize,
    pub totals: BTreeMap<String, Amounts>,
    pub recent: Vec<Summary>,
    pub working: Vec<Summary>,
    pub backup: Option<String>,
}
pub fn overview(
    db: &DatabaseState,
    period: Period,
    today: jiff::civil::Date,
) -> Result<Overview, AppError> {
    let prefix = match period {
        Period::Month => today.strftime("%Y-%m").to_string(),
        Period::Year => today.strftime("%Y").to_string(),
        Period::All => String::new(),
    };
    let backup = backup::last_export(db);
    db.with_connection(|c| {
        let mut data = Overview {
            backup,
            ..Default::default()
        };
        let mut stmt = c.prepare(
            "SELECT id, number, customer, issue_date, gross_grosz, currency, net_grosz, vat_grosz
             FROM invoices ORDER BY revision DESC, id DESC",
        )?;
        let mut rows = stmt.query([])?;
        while let Some(row) = rows.next()? {
            if row.get_ref(1)?.data_type() == rusqlite::types::Type::Null {
                data.drafts += 1;
                if data.working.len() < 3 {
                    data.working.push(summary(row)?);
                }
                continue;
            }
            if data.recent.len() < 4 {
                data.recent.push(summary(row)?);
            }
            if !row.get::<_, String>(3)?.starts_with(&prefix) {
                continue;
            }
            data.issued += 1;
            let totals = data.totals.entry(row.get(5)?).or_default();
            let add = |value: i64, column: usize| -> Result<i64, AppError> {
                value
                    .checked_add(row.get::<_, i64>(column)?)
                    .ok_or_else(|| {
                        AppError::new("invoice", "Suma faktur przekracza zakres obliczeń.")
                    })
            };
            totals.net = add(totals.net, 6)?;
            totals.vat = add(totals.vat, 7)?;
            totals.gross = add(totals.gross, 4)?;
        }
        Ok(data)
    })
}

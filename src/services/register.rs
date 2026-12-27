//! Read-only projections. Never load a logo or a full snapshot for a list.
use super::{backup, calculation::Amounts, invoices::date};
use crate::{db::DatabaseState, errors::AppError, models::invoice::Summary};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Sort {
    #[default]
    Date,
    Number,
    Buyer,
    Gross,
    Currency,
    Recent,
}
#[derive(Default, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Filter {
    pub query: String,
    pub from: String,
    pub to: String,
    pub buyer: String,
    pub currency: String,
    #[serde(skip)]
    pub customer_id: Option<i64>,
    #[serde(skip)]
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

// Optional predicates must not mask indexed columns behind OR branches.
fn filters(f: &Filter) -> (String, Vec<rusqlite::types::Value>) {
    let mut clause = String::from("WHERE 1");
    let mut values = Vec::new();
    if let Some(issued) = f.issued {
        // Many drafts share NULL. Prefer the ordered date / revision index
        // over looking up all NULLs and building a temporary sort table.
        clause.push_str(" AND (number IS NOT NULL)=?");
        values.push(i64::from(issued).into());
    }
    for (predicate, value) in [
        (" AND issue_date>=?", f.from.as_str()),
        (" AND issue_date<=?", f.to.as_str()),
        (" AND currency=? COLLATE NOCASE", f.currency.trim()),
    ] {
        if !value.is_empty() {
            clause.push_str(predicate);
            values.push(value.to_owned().into());
        }
    }
    if let Some(id) = f.customer_id {
        clause.push_str(" AND customer_id=?");
        values.push(id.into());
    }
    (clause, values)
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
        let (mut where_sql, mut params) = filters(f);
        // Numeric fragments need no Unicode case folding. Keep draft labels
        // ("Szkic #…") on the existing path so the id is still searchable.
        let number_fragment = f.issued == Some(true)
            && !query.is_empty()
            && query
                .bytes()
                .all(|c| c.is_ascii_digit() || matches!(c, b'/' | b'-' | b'.'));
        if number_fragment {
            where_sql.push_str(" AND (instr(number,?) > 0 OR instr(customer,?) > 0)");
            params.extend([query.clone().into(), query.clone().into()]);
        }
        let mut sql = format!(
            "SELECT id,number,customer,issue_date,gross_grosz,currency
                 FROM invoices {where_sql} ORDER BY {sort} {dir},id {dir}"
        );
        let start = page.saturating_mul(size);
        if buyer.is_empty() && query.is_empty() {
            // The common case can stay entirely in SQLite, even for large archives.
            let count = c.query_row(
                &format!("SELECT count(*) FROM invoices {where_sql}"),
                rusqlite::params_from_iter(params.iter()),
                |row| row.get::<_, i64>(0),
            )? as usize;
            if start >= count || size == 0 {
                return Ok(Results {
                    count,
                    rows: Vec::new(),
                });
            }
            sql.push_str(" LIMIT ? OFFSET ?");
            params.push((size.min(count) as i64).into());
            params.push((start as i64).into());
            let mut stmt = c.prepare(&sql)?;
            let rows = stmt
                .query_map(rusqlite::params_from_iter(params.iter()), summary)?
                .collect::<Result<Vec<_>, _>>()?;
            return Ok(Results { rows, count });
        }
        let mut stmt = c.prepare(&sql)?;
        let mut rows = stmt.query(rusqlite::params_from_iter(params.iter()))?;
        let mut result = Results::default();
        while let Some(row) = rows.next()? {
            if !number_fragment || !buyer.is_empty() {
                // SQLite NOCASE alone does not fold Polish characters.
                let name = row.get::<_, String>(2)?.to_lowercase();
                if !name.contains(&buyer) {
                    continue;
                }
                if !number_fragment && !name.contains(&query) {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numeric_search_still_matches_buyers_and_respects_scope_and_pagination() {
        let dir = tempfile::tempdir().unwrap();
        let db = DatabaseState::open(dir.path().into()).unwrap();
        db.with_connection(|c|{
            c.execute_batch("INSERT INTO invoices(customer,issue_date,currency,snapshot,number,net_grosz,vat_grosz,gross_grosz)
                VALUES ('Łódź 12','2026-03-01','PLN','{}','1/2026',1,0,1),
                       ('Poznań','2026-03-01','PLN','{}','12/2026',2,0,2),
                       ('Łódź','2026-03-01','PLN','{}',NULL,NULL,NULL,NULL)")?;
            Ok(())
        }).unwrap();
        let mut filter = Filter {
            issued: Some(true),
            query: "12".into(),
            ..Default::default()
        };
        let found = search(&db, &filter, 1, 1).unwrap();
        assert_eq!((found.count, found.rows[0].id), (2, 1));
        filter.buyer = "łÓDŹ".into();
        assert_eq!(search(&db, &filter, 0, 10).unwrap().count, 1);
        filter.issued = Some(false);
        filter.query = "3".into();
        assert_eq!(search(&db, &filter, 0, 10).unwrap().rows[0].id, 3);
    }

    #[test]
    fn date_customer_and_recent_queries_use_indexes_on_large_register() {
        let dir = tempfile::tempdir().unwrap();
        let db = DatabaseState::open(dir.path().into()).unwrap();
        let filter = Filter {
            from: "2026-03-01".into(),
            to: "2026-03-01".into(),
            issued: Some(false),
            ..Default::default()
        };
        db.with_connection(|c| {
            c.execute_batch("WITH RECURSIVE seq(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM seq WHERE x<20000)
                INSERT INTO invoices(customer,issue_date,currency,snapshot,revision)
                SELECT 'Test',CASE WHEN x%50=0 THEN '2026-03-01' ELSE '2025-01-01' END,'PLN','{}',x FROM seq;")?;
            for (f,sort,index) in [
                (filter.clone(),"issue_date","invoices_date"),
                (Filter{customer_id:Some(1),..Default::default()},"id","invoices_customer"),
                (Filter::default(),"revision","invoices_revision"),
            ] {
                let (conditions,params)=filters(&f);
                let sql=format!("EXPLAIN QUERY PLAN SELECT id,customer FROM invoices {conditions} ORDER BY {sort} DESC,id DESC LIMIT 20");
                let plan=c.prepare(&sql)?.query_map(rusqlite::params_from_iter(params.iter()),|r|r.get::<_,String>(3))?.collect::<Result<Vec<_>,_>>()?.join(" ");
                assert!(plan.contains(index),"{plan}");
            }
            Ok(())
        }).unwrap();
        let now = std::time::Instant::now();
        for page in 0..20 {
            let result = search(&db, &filter, page, 20).unwrap();
            assert_eq!(result.rows.len(), 20);
            assert_eq!(result.count, 400);
            assert_eq!(result.rows[0].id, 20000 - 1000 * page as i64);
        }
        eprintln!("20 pages from 20000 records in {:?}", now.elapsed());
    }
}

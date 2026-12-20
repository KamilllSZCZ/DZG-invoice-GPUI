use super::{
    calculation::{calculate, invalid, totals},
    numbering, settings,
};
use crate::{
    db::DatabaseState,
    errors::AppError,
    models::{invoice::*, settings::*},
};
use jiff::civil::Date;
use rusqlite::{Connection, TransactionBehavior, params};

fn encode<T: serde::Serialize>(data: &T) -> Result<String, AppError> {
    serde_json::to_string(data).map_err(|_| invalid("Nie udało się zakodować dokumentu."))
}
fn decode<T: serde::de::DeserializeOwned>(data: &str) -> Result<T, AppError> {
    serde_json::from_str(data).map_err(|_| invalid("Nieprawidłowy zapis dokumentu."))
}
fn write(
    c: &Connection,
    id: Option<i64>,
    d: &Draft,
    issued: Option<&Invoice>,
) -> Result<i64, AppError> {
    let snapshot = match issued {
        Some(i) => encode(i)?,
        None => encode(d)?,
    };
    let sql = if id.is_some() {
        "UPDATE invoices SET customer_id=?1,customer=?2,issue_date=?3,currency=?4,snapshot=?5,number=?6,net_grosz=?7,vat_grosz=?8,gross_grosz=?9 WHERE id=?10 AND number IS NULL"
    } else {
        "INSERT INTO invoices(customer_id,customer,issue_date,currency,snapshot,number,net_grosz,vat_grosz,gross_grosz,id) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)"
    };
    let count = c.execute(
        sql,
        params![
            d.customer_id,
            d.buyer.name,
            d.issued,
            d.currency,
            snapshot,
            issued.map(|i| &i.number),
            issued.map(|i| i.amounts.net),
            issued.map(|i| i.amounts.vat),
            issued.map(|i| i.amounts.gross),
            id
        ],
    )?;
    if count != 1 {
        return Err(invalid("Szkic nie istnieje lub został już wystawiony."));
    }
    Ok(id.unwrap_or_else(|| c.last_insert_rowid()))
}
pub fn save(db: &DatabaseState, id: Option<i64>, d: &Draft) -> Result<i64, AppError> {
    db.with_connection(|c| write(c, id, d, None))
}
pub fn draft(db: &DatabaseState, id: i64) -> Result<Draft, AppError> {
    db.with_connection(|c| {
        decode(&c.query_row(
            "SELECT snapshot FROM invoices WHERE id=? AND number IS NULL",
            [id],
            |r| r.get::<_, String>(0),
        )?)
    })
}
pub fn issued(db: &DatabaseState, id: i64) -> Result<Invoice, AppError> {
    db.with_connection(|c| {
        decode(&c.query_row(
            "SELECT snapshot FROM invoices WHERE id=? AND number IS NOT NULL",
            [id],
            |r| r.get::<_, String>(0),
        )?)
    })
}
pub fn delete_draft(db: &DatabaseState, id: i64) -> Result<(), AppError> {
    db.with_connection(|c| {
        if c.execute("DELETE FROM invoices WHERE id=? AND number IS NULL", [id])? == 1 {
            Ok(())
        } else {
            Err(invalid("Można usunąć tylko szkic."))
        }
    })
}
fn date(s: &str) -> Result<Date, AppError> {
    s.parse::<Date>()
        .ok()
        .filter(|d| d.year() > 0 && d.to_string() == s)
        .ok_or_else(|| invalid("Sprawdź daty. Użyj formatu RRRR-MM-DD."))
}
pub fn validate(d: &Draft) -> Result<Date, AppError> {
    let issue = date(&d.issued)?;
    date(&d.sold)?;
    if date(&d.due)? < issue {
        return Err(invalid("Termin płatności poprzedza wystawienie."));
    }
    if d.currency.len() != 3 || !d.currency.bytes().all(|c| c.is_ascii_uppercase()) {
        return Err(invalid("Wpisz trzyliterowy kod waluty wielkimi literami."));
    }
    if d.buyer.name.trim().is_empty() || d.buyer.address.trim().is_empty() {
        return Err(invalid("Podaj nazwę i adres nabywcy."));
    }
    if d.vat_status.trim().is_empty() || d.method.trim().is_empty() {
        return Err(invalid("Podaj status VAT sprzedawcy i metodę płatności."));
    }
    if d.lines.is_empty()
        || d.lines
            .iter()
            .any(|l| l.name.trim().is_empty() || l.unit.trim().is_empty())
    {
        return Err(invalid("Dodaj pozycje z nazwą i jednostką."));
    }
    Ok(issue)
}
pub fn issue(db: &DatabaseState, id: Option<i64>, d: &Draft) -> Result<Invoice, AppError> {
    let issue = validate(d)?;
    let amounts = totals(&d.lines)?;
    let rows = d
        .lines
        .iter()
        .map(calculate)
        .collect::<Result<Vec<_>, _>>()?;
    db.with_assets(|| {
        let logo = settings::get_company_logo_data_url_locked(db)?;
        db.with_connection(|c| {
            let tx = c.transaction_with_behavior(TransactionBehavior::Immediate)?;
            let seller: SellerProfile = settings::read_json(&tx, "company")?.unwrap_or_default();
            if [&seller.name, &seller.address]
                .iter()
                .any(|v| v.as_deref().unwrap_or("").trim().is_empty())
            {
                return Err(invalid(
                    "Uzupełnij nazwę i adres sprzedawcy w danych firmy.",
                ));
            }
            let appearance: DocumentAppearanceSettings =
                settings::read_json(&tx, "appearance")?.unwrap_or_default();
            let number = numbering::allocate_number_in_transaction(
                &tx,
                &DocumentTypeKey::invoice(),
                issue.year() as u16,
                issue.month() as u8,
            )?
            .formatted_number;
            let invoice = Invoice {
                data: d.clone(),
                seller,
                number,
                amounts,
                rows,
                appearance,
                logo,
            };
            write(&tx, id, d, Some(&invoice))?;
            tx.commit()?;
            Ok(invoice)
        })
    })
}
pub fn history(
    db: &DatabaseState,
    query: &str,
    from: &str,
    to: &str,
    limit: Option<usize>,
) -> Result<Vec<Summary>, AppError> {
    if !from.is_empty() {
        date(from)?;
    }
    if !to.is_empty() {
        date(to)?;
    }
    if !from.is_empty() && !to.is_empty() && from > to {
        return Err(invalid("Sprawdź kolejność dat."));
    }
    let q = query.trim().to_lowercase();
    db.with_connection(|c|{
 let mut stmt=c.prepare("SELECT id,number,customer,issue_date,gross_grosz,currency FROM invoices WHERE (?1='' OR issue_date>=?1) AND (?2='' OR issue_date<=?2) ORDER BY issue_date DESC,id DESC")?;
 let mut rows=stmt.query(params![from,to])?;
 let mut result=Vec::new();
 while let Some(r)=rows.next()?{
 let s=Summary{id:r.get(0)?,number:r.get(1)?,customer:r.get(2)?,date:r.get(3)?,gross:r.get(4)?,currency:r.get(5)?};
 if s.customer.to_lowercase().contains(&q)||s.number.as_deref().unwrap_or("szkic").to_lowercase().contains(&q){
 result.push(s);
 if limit==Some(result.len()){break}
 }
 }
 Ok(result)
 })
}

pub(super) fn check_archive(c: &Connection) -> Result<(), AppError> {
    let mut stmt=c.prepare("SELECT snapshot,number,net_grosz,vat_grosz,gross_grosz,customer,issue_date,currency FROM invoices")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let raw: String = r.get(0)?;
        let data = if let Some(number) = r.get::<_, Option<String>>(1)? {
            let i: Invoice = decode(&raw)?;
            validate(&i.data)?;
            if i.number!=number||i.amounts!=totals(&i.data.lines)?||i.rows!=i.data.lines.iter().map(calculate).collect::<Result<Vec<_>,_>>()?
 || i.amounts.net!=r.get::<_,i64>(2)?||i.amounts.vat!=r.get::<_,i64>(3)?||i.amounts.gross!=r.get::<_,i64>(4)?
 || !c.query_row("SELECT EXISTS(SELECT 1 FROM issued_numbers WHERE document_type='invoice' AND formatted_number=?1)",[number],|r|r.get::<_,bool>(0))?{return Err(invalid("Niespójna faktura w kopii."))}
            i.data
        } else {
            decode::<Draft>(&raw)?
        };
        if data.buyer.name != r.get::<_, String>(5)?
            || data.issued != r.get::<_, String>(6)?
            || data.currency != r.get::<_, String>(7)?
        {
            return Err(invalid("Niespójny indeks dokumentów."));
        }
    }
    Ok(())
}

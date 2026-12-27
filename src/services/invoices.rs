use super::{
    calculation::{self, Amounts, Calculated, calculate, invalid, totals},
    numbering, settings,
};
use crate::{
    db::DatabaseState,
    errors::AppError,
    models::{invoice::*, settings::*},
};
use jiff::civil::Date;
use rusqlite::{Connection, TransactionBehavior, params};

pub(super) fn encode<T: serde::Serialize>(data: &T) -> Result<String, AppError> {
    serde_json::to_string(data).map_err(|_| invalid("Nie udało się zakodować dokumentu."))
}
pub(super) fn decode<T: serde::de::DeserializeOwned>(data: &str) -> Result<T, AppError> {
    serde_json::from_str(data).map_err(|_| invalid("Nieprawidłowy zapis dokumentu."))
}
pub(super) fn write(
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
        "UPDATE invoices SET revision=(SELECT COALESCE(MAX(revision),0)+1 FROM invoices),customer_id=?1,customer=?2,issue_date=?3,currency=?4,snapshot=?5,number=?6,net_grosz=?7,vat_grosz=?8,gross_grosz=?9 WHERE id=?10 AND number IS NULL"
    } else {
        "INSERT INTO invoices(revision,customer_id,customer,issue_date,currency,snapshot,number,net_grosz,vat_grosz,gross_grosz,id) VALUES((SELECT COALESCE(MAX(revision),0)+1 FROM invoices),?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)"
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
    db.with_connection(|c| {
        let tx = c.transaction()?;
        let key = write(&tx, id, d, None)?;
        super::recovery::finish(&tx, id)?;
        tx.commit()?;
        Ok(key)
    })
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
pub(super) fn date(s: &str) -> Result<Date, AppError> {
    s.parse::<Date>()
        .ok()
        .filter(|d| d.year() > 0 && d.to_string() == s)
        .ok_or_else(|| invalid("Sprawdź daty. Użyj formatu RRRR-MM-DD."))
}
fn base_errors(d: &Draft) -> [Option<&'static str>; 13] {
    let mut errors = [None; 13];
    for (i, text) in [
        (0, &d.buyer.name),
        (1, &d.buyer.address),
        (8, &d.method),
        (11, &d.vat_status),
    ] {
        if text.trim().is_empty() {
            errors[i] = Some("Uzupełnij to pole.");
        }
    }
    for (i, raw) in [(5, &d.issued), (6, &d.sold), (7, &d.due)] {
        if date(raw).is_err() {
            errors[i] = Some("Podaj datę RRRR-MM-DD.");
        }
    }
    if errors[7].is_none() && errors[5].is_none() && d.due < d.issued {
        errors[7] = Some("Termin płatności poprzedza wystawienie.");
    }
    if d.currency.len() != 3 || !d.currency.bytes().all(|c| c.is_ascii_uppercase()) {
        errors[9] = Some("Wpisz trzyliterowy kod waluty wielkimi literami.");
    }
    errors
}
pub fn field_errors(d: &Draft) -> [Option<&'static str>; 13] {
    let mut errors = base_errors(d);
    if !d.buyer.name.trim().is_empty()
        && super::directories::Entry::Customer(d.buyer.clone())
            .validate()
            .is_err()
    {
        errors[3] = Some("Sprawdź adres e-mail nabywcy.");
    }
    for (i, s) in [
        (0, &d.buyer.name),
        (1, &d.buyer.address),
        (2, &d.buyer.tax_id),
        (4, &d.buyer.phone),
        (8, &d.method),
        (10, &d.place),
        (11, &d.vat_status),
        (12, &d.notes),
    ] {
        if invalid_text(s) {
            errors[i] = Some("Usuń niedozwolone znaki sterujące.");
        }
    }
    errors
}
fn invalid_text(s: &str) -> bool {
    s.chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
}
fn check_required(d: &Draft, errors: [Option<&'static str>; 13]) -> Result<Date, AppError> {
    if let Some(error) = errors.into_iter().flatten().next() {
        return Err(invalid(error));
    }
    if d.lines.is_empty() {
        return Err(invalid("Dodaj co najmniej jedną pozycję."));
    }
    for (index, line) in d.lines.iter().enumerate() {
        if line.name.trim().is_empty() || line.unit.trim().is_empty() {
            return Err(invalid(format!(
                "Pozycja {} • uzupełnij nazwę i jednostkę.",
                index + 1
            )));
        }
    }
    date(&d.issued)
}
fn checked(d: &Draft) -> Result<(Date, Vec<Calculated>, Amounts), AppError> {
    let date = check_required(d, field_errors(d))?;
    if invalid_text(&d.extra_notes) {
        return Err(invalid("Usuń znaki sterujące z dodatkowych uwag."));
    }
    for (index, line) in d.lines.iter().enumerate() {
        if [&line.description, &line.name, &line.unit]
            .iter()
            .any(|v| invalid_text(v))
        {
            return Err(invalid(format!(
                "Pozycja {} • usuń znaki sterujące z tekstu.",
                index + 1
            )));
        }
    }
    let rows = calculation::rows(&d.lines)?;
    let total = calculation::sum(&rows)?;
    Ok((date, rows, total))
}
pub fn validate(d: &Draft) -> Result<Date, AppError> {
    checked(d).map(|v| v.0)
}

pub fn preview(db: &DatabaseState, d: &Draft) -> Result<Invoice, AppError> {
    let (_, rows, amounts) = checked(d)?;
    let settings = settings::get_settings(db)?;
    let seller = settings.company;
    if [&seller.name, &seller.address]
        .iter()
        .any(|v| v.as_deref().is_none_or(|s| s.trim().is_empty()))
    {
        return Err(invalid(
            "Uzupełnij nazwę i adres sprzedawcy w danych firmy.",
        ));
    }
    Ok(Invoice {
        layout: DocumentLayout::A4V1,
        number: "• PODGLĄD • BEZ NUMERU".into(),
        data: d.clone(),
        seller,
        appearance: settings.appearance,
        logo: settings::get_company_logo_data_url(db)?,
        amounts,
        rows,
    })
}
pub fn copy_as_draft(db: &DatabaseState, id: i64) -> Result<i64, AppError> {
    let original = issued(db, id)?;
    let defaults = settings::get_settings(db)?.document_defaults;
    let dates = Draft::new(&defaults);
    let data = Draft {
        issued: dates.issued,
        sold: dates.sold,
        due: dates.due,
        ..original.data
    };
    db.with_connection(|c| write(c, None, &data, None))
}
pub fn issue(db: &DatabaseState, id: Option<i64>, d: &Draft) -> Result<Invoice, AppError> {
    let (issue, rows, amounts) = checked(d)?;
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
            let appearance = settings::read_appearance(&tx)?;
            let number = numbering::allocate_number_in_transaction(
                &tx,
                &DocumentTypeKey::invoice(),
                issue.year() as u16,
                issue.month() as u8,
            )?
            .formatted_number;
            let invoice = Invoice {
                layout: DocumentLayout::A4V1,
                data: d.clone(),
                seller,
                number,
                amounts,
                rows,
                appearance,
                logo,
            };
            write(&tx, id, d, Some(&invoice))?;
            super::recovery::finish(&tx, id)?;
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
    let filter = super::register::Filter {
        query: query.into(),
        from: from.into(),
        to: to.into(),
        ..Default::default()
    };
    Ok(super::register::search(db, &filter, 0, limit.unwrap_or(usize::MAX))?.rows)
}

pub(super) fn check_archive(c: &Connection) -> Result<(), AppError> {
    let mut stmt = c.prepare(
        "SELECT snapshot,number,net_grosz,vat_grosz,gross_grosz,customer,
        issue_date,currency,customer_id FROM invoices",
    )?;
    let mut reserved = c.prepare(
        "SELECT EXISTS(SELECT 1 FROM issued_numbers
        WHERE document_type='invoice' AND formatted_number=?1)",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let raw: String = r.get(0)?;
        let data = if let Some(number) = r.get::<_, Option<String>>(1)? {
            let i: Invoice = decode(&raw)?;
            // Current contact validation must not reject previously issued invoices.
            check_required(&i.data, base_errors(&i.data))?;
            if i.number != number
                || i.amounts != totals(&i.data.lines)?
                || i.rows
                    != i.data
                        .lines
                        .iter()
                        .map(calculate)
                        .collect::<Result<Vec<_>, _>>()?
                || i.amounts.net != r.get::<_, i64>(2)?
                || i.amounts.vat != r.get::<_, i64>(3)?
                || i.amounts.gross != r.get::<_, i64>(4)?
                || !reserved.query_row([number], |r| r.get::<_, bool>(0))?
            {
                return Err(invalid("Niespójne dane wystawionej faktury."));
            }
            i.data
        } else {
            decode::<Draft>(&raw)?
        };
        if data.buyer.name != r.get::<_, String>(5)?
            || data.issued != r.get::<_, String>(6)?
            || data.currency != r.get::<_, String>(7)?
            || data.customer_id != r.get::<_, Option<i64>>(8)?
        {
            return Err(invalid("Niespójny indeks dokumentów."));
        }
    }
    Ok(())
}

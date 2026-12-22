use crate::{db::DatabaseState, errors::AppError};
use rusqlite::params;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Directory {
    Customers,
    Catalog,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
pub struct Customer {
    pub name: String,
    pub address: String,
    pub tax_id: String,
    pub email: String,
    pub phone: String,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Item {
    pub name: String,
    pub kind: String,
    pub unit: String,
    pub price_grosz: i64,
    pub tax_label: String,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    Customer(Customer),
    Item(Item),
}
impl Entry {
    pub fn name(&self) -> &str {
        match self {
            Self::Customer(v) => &v.name,
            Self::Item(v) => &v.name,
        }
    }
    pub fn matches(&self, query: &str) -> bool {
        let query = query.trim().to_lowercase();
        match self {
            Self::Customer(v) => [&v.name, &v.tax_id, &v.address, &v.email, &v.phone]
                .iter()
                .any(|s| s.to_lowercase().contains(&query)),
            Self::Item(v) => [&v.name, &v.unit, &v.tax_label]
                .iter()
                .any(|s| s.to_lowercase().contains(&query)),
        }
    }
    pub fn validate(&self) -> Result<(), AppError> {
        if self.name().trim().is_empty() {
            return Err(invalid("Wpisz nazwę."));
        }
        match self {
            Self::Customer(v)
                if !v.email.is_empty()
                    && (v.email.contains(char::is_whitespace)
                        || !v.email.split_once('@').is_some_and(|(a, b)| {
                            !a.is_empty()
                                && !b.contains('@')
                                && b.contains('.')
                                && !b.split('.').any(str::is_empty)
                        })) =>
            {
                Err(invalid("Sprawdź adres e-mail."))
            }
            Self::Item(v)
                if v.unit.trim().is_empty()
                    || v.tax_label.trim().is_empty()
                    || v.price_grosz < 0
                    || !matches!(v.kind.as_str(), "service" | "product") =>
            {
                Err(invalid(
                    "Uzupełnij rodzaj, jednostkę, cenę i oznaczenie podatku.",
                ))
            }
            _ => Ok(()),
        }
    }
}
fn invalid(message: &str) -> AppError {
    AppError::new("directory_error", message)
}

pub fn price(text: &str) -> Result<i64, AppError> {
    let err = || invalid("Podaj nieujemną cenę z najwyżej dwoma miejscami po przecinku.");
    let text = text.trim();
    let (whole, part) = match text.split_once([',', '.']) {
        Some((whole, fraction)) if (1..=2).contains(&fraction.len()) => (whole, fraction),
        Some(_) => return Err(err()),
        None => (text, ""),
    };
    if whole.is_empty()
        || !whole
            .bytes()
            .chain(part.bytes())
            .all(|b| b.is_ascii_digit())
    {
        return Err(err());
    }
    format!("{whole}{part:0<2}").parse().map_err(|_| err())
}
pub fn display_price(value: i64) -> String {
    format!("{},{:02}", value / 100, value % 100)
}

pub fn save(db: &DatabaseState, id: Option<i64>, entry: Entry) -> Result<(), AppError> {
    save_entry(db, id, entry).map(|_| ())
}
pub fn save_entry(db: &DatabaseState, id: Option<i64>, entry: Entry) -> Result<i64, AppError> {
    entry.validate()?;
    db.with_connection(|c|{
 let changed=match entry{
 Entry::Customer(v)=>{
 let sql=if id.is_some(){"UPDATE customers SET name=?1,address=?2,tax_id=?3,email=?4,phone=?5 WHERE id=?6"}else{"INSERT INTO customers(name,address,tax_id,email,phone,id) VALUES(?1,?2,?3,?4,?5,?6)"};
 c.execute(sql,params![v.name.trim(),v.address,v.tax_id,v.email,v.phone,id])?
 }
 Entry::Item(v)=>{
 let sql=if id.is_some(){"UPDATE catalog_items SET name=?1,kind=?2,unit=?3,price_grosz=?4,tax_label=?5 WHERE id=?6"}else{"INSERT INTO catalog_items(name,kind,unit,price_grosz,tax_label,id) VALUES(?1,?2,?3,?4,?5,?6)"};
 c.execute(sql,params![v.name.trim(),v.kind,v.unit.trim(),v.price_grosz,v.tax_label.trim(),id])?
 }
 };
 if changed!=1{return Err(invalid("Wpis nie istnieje."))} Ok(id.unwrap_or_else(||c.last_insert_rowid()))
 })
}

pub fn similar(a: &Customer, b: &Customer) -> bool {
    let normalize = |s: &str| {
        s.chars()
            .filter(|c| c.is_alphanumeric())
            .flat_map(char::to_lowercase)
            .collect::<String>()
    };
    let tax = normalize(&a.tax_id);
    let name = normalize(&a.name);
    (!tax.is_empty() && tax == normalize(&b.tax_id))
        || (!name.is_empty() && name == normalize(&b.name))
}

pub fn list(
    db: &DatabaseState,
    dir: Directory,
    query: &str,
) -> Result<Vec<(i64, Entry)>, AppError> {
    let query = query.trim().to_lowercase();
    db.with_connection(|c|{
 let sql=match dir{
 Directory::Customers=>"SELECT id,name,address,tax_id,email,phone FROM customers ORDER BY name COLLATE NOCASE,id",
 Directory::Catalog=>"SELECT id,name,kind,unit,price_grosz,tax_label FROM catalog_items ORDER BY name COLLATE NOCASE,id"
 };
 let mut stmt=c.prepare(sql)?;
 let mut rows=stmt.query([])?;
 let mut result=Vec::new();
 while let Some(r)=rows.next()?{
 let entry=match dir{
 Directory::Customers=>Entry::Customer(Customer{name:r.get(1)?,address:r.get(2)?,tax_id:r.get(3)?,email:r.get(4)?,phone:r.get(5)?}),
 Directory::Catalog=>Entry::Item(Item{name:r.get(1)?,kind:r.get(2)?,unit:r.get(3)?,price_grosz:r.get(4)?,tax_label:r.get(5)?})
 };
 let found=entry.matches(&query);
 if found{result.push((r.get(0)?,entry))}
 }
 Ok(result)
 })
}

pub fn remove(db: &DatabaseState, dir: Directory, id: i64) -> Result<(), AppError> {
    db.with_connection(|c| {
        let sql = match dir {
            Directory::Customers => "DELETE FROM customers WHERE id=?1",
            Directory::Catalog => "DELETE FROM catalog_items WHERE id=?1",
        };
        match c.execute(sql, [id]) {
            Ok(1) => Ok(()),
            Ok(_) => Err(invalid("Wpis nie istnieje.")),
            Err(e) if e.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) => {
                Err(invalid("Nie można usunąć powiązanego wpisu."))
            }
            Err(e) => Err(e.into()),
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Directory::*;
    #[test]
    fn exact_price() {
        for (s, n) in [
            ("0", 0),
            ("1.2", 120),
            ("0,01", 1),
            ("92233720368547758,07", i64::MAX),
        ] {
            assert_eq!(price(s).unwrap(), n);
            assert_eq!(price(&display_price(n)).unwrap(), n)
        }
        for s in ["1.234", "-1", "1,", "1e3", "92233720368547758,08", ""] {
            assert!(price(s).is_err())
        }
    }
    #[test]
    fn directories_round_trip_and_restrict_linked_deletes() {
        let temp = tempfile::tempdir().unwrap();
        let db = DatabaseState::open(temp.path().join("db")).unwrap();
        let mut v = Customer {
            name: "Łódź".into(),
            address: String::new(),
            tax_id: "123".into(),
            email: String::new(),
            phone: String::new(),
        };
        save(&db, None, Entry::Customer(v.clone())).unwrap();
        let id = list(&db, Customers, "ŁÓDŹ").unwrap()[0].0;
        v.name = "Nowa".into();
        save(&db, Some(id), Entry::Customer(v.clone())).unwrap();
        assert_eq!(
            list(&db, Customers, "123").unwrap(),
            vec![(id, Entry::Customer(v))]
        );
        let item = Entry::Item(Item {
            name: "Serwis".into(),
            kind: "service".into(),
            unit: "h".into(),
            price_grosz: 101,
            tax_label: "test".into(),
        });
        save(&db, None, item.clone()).unwrap();
        let path = temp.path().join("copy.zip");
        let summary = super::super::backup::create_backup(&db, path.clone()).unwrap();
        remove(&db, Catalog, 1).unwrap();
        assert!(list(&db, Catalog, "").unwrap().is_empty());
        super::super::backup::restore_backup(&db, path, true, &summary.fingerprint).unwrap();
        assert_eq!(list(&db, Catalog, "serwis").unwrap(), vec![(1, item)]);
        db.with_connection(|c|{c.execute_batch("CREATE TABLE links(customer INTEGER REFERENCES customers(id) ON DELETE RESTRICT);INSERT INTO links VALUES(1);")?;Ok(())}).unwrap();
        assert!(remove(&db, Customers, id).is_err());
    }
}

use dualzone_garage_lib::{
    db::DatabaseState,
    models::{invoice::Draft, settings::*},
    services::{
        backup, calculation::Line, directories::*, document::Document, invoices::*, numbering,
        settings,
    },
};

fn setup() -> (tempfile::TempDir, DatabaseState, Draft) {
    setup_profile("profile")
}

fn setup_profile(name: &str) -> (tempfile::TempDir, DatabaseState, Draft) {
    let temp = tempfile::tempdir().unwrap();
    let db = DatabaseState::open(temp.path().join(name)).unwrap();
    settings::save_company_settings(
        &db,
        SellerProfile {
            name: Some("Sprzedawca testowy".into()),
            address: Some("Łódź, ul. Żółta 1".into()),
            bank_account: Some("Konto testowe".into()),
            ..Default::default()
        },
    )
    .unwrap();
    let buyer = Customer {
        name: "Nabywca Łąka & Syn".into(),
        address: "Kraków, ul. Próbna 2".into(),
        ..Default::default()
    };
    save_customer(&db, buyer.clone());
    let d = Draft {
        buyer,
        customer_id: Some(1),
        issued: "2028-02-29".into(),
        sold: "2028-02-27".into(),
        due: "2028-03-10".into(),
        currency: "PLN".into(),
        method: "Przelew".into(),
        vat_status: "Test".into(),
        notes: "Zażółć gęślą jaźń <TEST>".into(),
        lines: vec![Line {
            name: "Wymiana części".into(),
            unit: "szt.".into(),
            quantity: "1,5".into(),
            net_price: "12,99".into(),
            tax: "23%".into(),
        }],
        ..Default::default()
    };
    (temp, db, d)
}
fn save_customer(db: &DatabaseState, c: Customer) {
    dualzone_garage_lib::services::directories::save(db, None, Entry::Customer(c)).unwrap();
}

#[test]
#[ignore = "interactive Windows test: enter Łódź, add the catalog service and issue the prepared draft"]
fn interactive_invoice() {
    let key = "pl.dualzonegarage.invoices";
    let (temp, db, data) = setup_profile(key);
    dualzone_garage_lib::services::directories::save(
        &db,
        None,
        Entry::Item(Item {
            name: "Usługa testowa".into(),
            kind: "service".into(),
            unit: "h".into(),
            price_grosz: 10000,
            tax_label: "8%".into(),
        }),
    )
    .unwrap();
    let id = dualzone_garage_lib::services::invoices::save(&db, None, &data).unwrap();
    drop(db);
    let status = std::process::Command::new(env!("CARGO_BIN_EXE_dualzone-garage"))
        .env("APPDATA", temp.path())
        .status()
        .unwrap();
    assert!(status.success(), "{status}");
    let db = DatabaseState::open_single_instance(temp.path().join(key)).unwrap();
    let invoice = issued(&db, id).expect("the original draft should have been issued");
    assert_eq!(invoice.number, "1/2028");
    assert_eq!(invoice.data.buyer, data.buyer);
    assert_eq!(invoice.data.place, "Łódź");
    assert_eq!(invoice.data.lines.len(), 2);
    assert_eq!(invoice.amounts.net, 11949);
    assert_eq!(invoice.amounts.vat, 1248);
    assert_eq!(invoice.amounts.gross, 13197);
    assert!(draft(&db, id).is_err());
}
#[test]
fn workflow() {
    let (temp, db, d) = setup();
    let id = dualzone_garage_lib::services::invoices::save(&db, None, &Draft::default()).unwrap();
    dualzone_garage_lib::services::invoices::save(&db, Some(id), &d).unwrap();
    assert_eq!(draft(&db, id).unwrap(), d);
    let i = issue(&db, Some(id), &d).unwrap();
    assert_eq!(i.amounts.gross, 2397);
    assert_eq!(i.number, "1/2028");
    assert!(draft(&db, id).is_err());
    assert!(delete_draft(&db, id).is_err());
    assert!(dualzone_garage_lib::services::invoices::save(&db, Some(id), &d).is_err());
    assert!(issue(&db, Some(id), &d).is_err());
    assert!(remove(&db, Directory::Customers, 1).is_err());
    let mut customer = d.buyer.clone();
    customer.name = "Zmiana".into();
    dualzone_garage_lib::services::directories::save(&db, Some(1), Entry::Customer(customer))
        .unwrap();
    settings::save_company_settings(&db, SellerProfile::default()).unwrap();
    assert_eq!(issued(&db, id).unwrap().data.buyer.name, d.buyer.name);
    assert_eq!(
        issued(&db, id).unwrap().seller.name.as_deref(),
        Some("Sprzedawca testowy")
    );
    for q in ["łĄKA", "1/2028"] {
        assert_eq!(
            history(&db, q, "2028-02-29", "2028-02-29", None)
                .unwrap()
                .len(),
            1
        )
    }
    assert!(history(&db, "", "2028-03-01", "", None).unwrap().is_empty());
    let path = temp.path().join("test.zip");
    let b = backup::create_backup(&db, path.clone()).unwrap();
    backup::restore_backup(&db, path, true, &b.fingerprint).unwrap();
    assert_eq!(issued(&db, id).unwrap().data, d);
    db.with_connection(|c| {
        assert!(c.execute("DELETE FROM invoices", []).is_err());
        assert!(c.execute("UPDATE invoices SET currency='USD'", []).is_err());
        Ok(())
    })
    .unwrap();
}
#[test]
fn failed_write_rolls_back_number() {
    let (_temp, db, mut d) = setup();
    d.customer_id = Some(999);
    assert!(issue(&db, None, &d).is_err());
    assert_eq!(
        numbering::get_numbering_settings(&db).unwrap()[0].next_counter,
        1
    );
    d.customer_id = None;
    d.issued = "2027-02-29".into();
    assert!(issue(&db, None, &d).is_err());
    d.issued = "2028-02-29".into();
    assert_eq!(issue(&db, None, &d).unwrap().number, "1/2028");
}
#[test]
fn multipage_pdf() {
    let (_temp, db, mut d) = setup();
    d.lines = vec![d.lines[0].clone(); 55];
    let doc = Document::new(&issue(&db, None, &d).unwrap()).unwrap();
    assert!(doc.count() > 1);
    assert!(doc.png(doc.count(), 1).is_err());
    assert!(doc.png(0, 0).is_err());
    assert!(doc.png(0, u32::MAX).is_err());
    let pdf = doc.pdf().unwrap();
    assert!(pdf.starts_with(b"%PDF-"));
    assert!(doc.png(0, 1).unwrap().starts_with(b"\x89PNG"));
    if std::env::var_os("DZ_TEST_PDF").is_some() {
        std::fs::write("target/test-invoice.pdf", pdf).unwrap()
    }
}
#[test]
fn inconsistent_snapshot_cannot_overflow_rendering() {
    let (_temp, db, mut d) = setup();
    d.lines.push(d.lines[0].clone());
    let mut invoice = issue(&db, None, &d).unwrap();
    invoice.rows[0].amounts.net = i64::MAX;
    assert!(Document::new(&invoice).is_err());
}

#[test]
fn concurrent_issue_and_reopen() {
    let (temp, db, d) = setup();
    let db = std::sync::Arc::new(db);
    let issued_numbers = std::thread::scope(|scope| {
        let handles = (0..8)
            .map(|_| scope.spawn(|| issue(&db, None, &d).unwrap().number))
            .collect::<Vec<_>>();
        handles
            .into_iter()
            .map(|h| h.join().unwrap())
            .collect::<std::collections::BTreeSet<_>>()
    });
    assert_eq!(issued_numbers.len(), 8);
    let id = dualzone_garage_lib::services::invoices::save(&db, None, &d).unwrap();
    drop(db);
    let fresh = DatabaseState::open(temp.path().join("profile")).unwrap();
    assert_eq!(history(&fresh, "", "", "", None).unwrap().len(), 9);
    assert_eq!(draft(&fresh, id).unwrap(), d);
    delete_draft(&fresh, id).unwrap();
    assert_eq!(issue(&fresh, None, &d).unwrap().number, "9/2028");
}
#[test]
fn invalid_data_never_allocates_a_number() {
    let (_temp, db, d) = setup();
    for field in [
        "tax", "status", "due", "currency", "customer", "method", "empty",
    ] {
        let mut bad = d.clone();
        match field {
            "tax" => bad.lines[0].tax.clear(),
            "status" => bad.vat_status.clear(),
            "due" => bad.due = "2027-01-01".into(),
            "currency" => bad.currency = "PL".into(),
            "customer" => bad.buyer.address.clear(),
            "method" => bad.method.clear(),
            _ => bad.lines.clear(),
        }
        assert!(issue(&db, None, &bad).is_err(), "{field}");
    }
    assert!(history(&db, "", "", "", None).unwrap().is_empty());
    assert_eq!(issue(&db, None, &d).unwrap().number, "1/2028");
}

#[test]
fn preview_and_copy_leave_the_number_and_original_intact() {
    use dualzone_garage_lib::services::{invoices, register::*};
    let (_temp, db, d) = setup();
    let mut series = numbering::default_series();
    series.format = "DEMO-{counter}".into();
    series.next_counter = 32;
    assert!(numbering::preview_series(&db, &series).is_err());
    series.reset_policy = Some(NumberResetPolicy::Never);
    assert_eq!(
        numbering::preview_series(&db, &series)
            .unwrap()
            .formatted_number,
        "DEMO-32"
    );
    let sample = preview(&db, &d).unwrap();
    assert!(sample.number.contains("PODGLĄD"));
    assert_eq!(sample.amounts.gross, 2397);
    assert_eq!(search(&db, &Filter::default(), 0, 1).unwrap().count, 0);
    let id = invoices::save(&db, None, &d).unwrap();
    let invoice = issue(&db, Some(id), &d).unwrap();
    assert_eq!(invoice.number, "1/2028");
    let copy = copy_as_draft(&db, id).unwrap();
    assert_ne!(id, copy);
    let mut next = draft(&db, copy).unwrap();
    assert_eq!(next.lines, d.lines);
    assert_eq!(next.issued, Draft::new(&Default::default()).issued);
    assert_eq!(next.customer_id, d.customer_id);
    next.lines.clear();
    invoices::save(&db, Some(copy), &next).unwrap();
    assert_eq!(issued(&db, id).unwrap().data, d);
    assert!(copy_as_draft(&db, copy).is_err());
    assert_eq!(issue(&db, None, &d).unwrap().number, "2/2028");
}
#[test]
fn register_separates_periods_currencies_and_recent_edits() {
    use dualzone_garage_lib::services::{invoices, register::*};
    let (temp, db, mut d) = setup();
    let day = "2028-02-29".parse().unwrap();
    let first = invoices::save(&db, None, &d).unwrap();
    let second = invoices::save(&db, None, &d).unwrap();
    invoices::save(&db, Some(first), &d).unwrap();
    issue(&db, None, &d).unwrap();
    d.currency = "EUR".into();
    issue(&db, None, &d).unwrap();
    d.issued = "2028-01-02".into();
    issue(&db, None, &d).unwrap();
    d.issued = "2027-01-02".into();
    d.customer_id = None;
    issue(&db, None, &d).unwrap();
    let month = overview(&db, Period::Month, day).unwrap();
    assert_eq!((month.issued, month.drafts), (2, 2));
    assert_eq!((month.working[0].id, month.working[1].id), (first, second));
    assert_eq!(month.recent[0].date, d.issued);
    assert_eq!(month.totals["EUR"].gross, 2397);
    assert_eq!(month.totals["PLN"].net, 1949);
    assert_eq!(month.totals["PLN"].vat, 448);
    assert_eq!(
        overview(&db, Period::Year, day).unwrap().totals["EUR"].gross,
        4794
    );
    assert_eq!(overview(&db, Period::All, day).unwrap().issued, 4);
    assert!(month.backup.is_none());
    backup::create_backup(&db, temp.path().join("export.zip")).unwrap();
    assert!(overview(&db, Period::All, day).unwrap().backup.is_some());
    let mut filter = Filter {
        customer_id: Some(1),
        ..Default::default()
    };
    assert_eq!(search(&db, &filter, 0, 1).unwrap().count, 5);
    filter.issued = Some(true);
    filter.buyer = "łąKA".into();
    filter.currency = "eur".into();
    filter.query = "/2028".into();
    filter.from = "2028-01-02".into();
    filter.to = "2028-02-29".into();
    filter.ascending = true;
    let page = search(&db, &filter, 0, 1).unwrap();
    assert_eq!(page.count, 2);
    assert_eq!(page.rows.len(), 1);
    assert_eq!(page.rows[0].date, filter.from);
    assert_eq!(search(&db, &filter, 1, 1).unwrap().rows[0].date, filter.to);
    assert!(search(&db, &filter, 2, 1).unwrap().rows.is_empty());
    filter.to = "2027-12-30".into();
    assert!(search(&db, &filter, 0, 2).is_err());
    let drafts = Filter {
        issued: Some(false),
        sort: Sort::Recent,
        ..Default::default()
    };
    assert_eq!(search(&db, &drafts, 0, 1).unwrap().rows[0].id, first);
}
#[test]
fn contact_matching_and_field_feedback() {
    let (_temp, _db, mut d) = setup();
    let mut customer = d.buyer.clone();
    customer.name = "NABYWCA łąka & syn".into();
    assert!(similar(&customer, &d.buyer));
    customer.name = "Inna firma".into();
    assert!(!similar(&customer, &d.buyer));
    customer.tax_id = "123-45".into();
    d.buyer.tax_id = "12345".into();
    assert!(similar(&customer, &d.buyer));
    customer.email = "bad@".into();
    assert!(Entry::Customer(customer).validate().is_err());
    d.currency = "zł".into();
    d.due = "2028-01-01".into();
    let fields = field_errors(&d);
    assert!(fields[7].is_some() && fields[9].is_some());
    assert!(fields[5].is_none());
}

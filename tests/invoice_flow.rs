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

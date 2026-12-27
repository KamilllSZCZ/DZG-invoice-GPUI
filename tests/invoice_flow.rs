use dualzone_garage_lib::{
    db::DatabaseState,
    models::{invoice::Draft, settings::*},
    services::{
        backup,
        calculation::{self, Line},
        directories::*,
        document::Document,
        invoices::{self, *},
        numbering, recovery, settings,
    },
};

#[path = "invoice_flow/performance.rs"]
mod performance;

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
            ..Default::default()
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
    let process = std::process::Command::new(env!("CARGO_BIN_EXE_dualzone-garage"))
        .env("APPDATA", temp.path())
        .output()
        .unwrap();
    // A native UI Automation callback can panic as the process exits with code 0.
    let stderr = String::from_utf8_lossy(&process.stderr);
    assert!(
        process.status.success() && !stderr.contains("panicked"),
        "{} {stderr}",
        process.status
    );
    let db = DatabaseState::open_single_instance(temp.path().join(key)).unwrap();
    let view = dualzone_garage_lib::services::view::load(&db);
    assert!(view.window.is_some(), "window preferences were not saved");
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

#[test]
fn crash_recovery_preserves_manual_version_and_replays_once() {
    let (temp, db, mut d) = setup();
    let original = d.clone();
    let id = invoices::save(&db, None, &d).unwrap();
    let session = recovery::Session::default();
    let stale = session.checkpoint();
    d.extra_notes = "Wersja po zmianach".into();
    d.lines[0].discount = "12,".into();
    session.checkpoint().store(&db, Some(id), Some(&d)).unwrap();
    stale.store(&db, Some(id), Some(&original)).unwrap();
    let path = temp.path().join("checkpoint.zip");
    let archive = backup::create_backup(&db, path.clone()).unwrap();
    drop(db);
    let reopened = DatabaseState::open_single_instance(temp.path().join("profile")).unwrap();
    let copy = recovery::recover(&reopened).unwrap().unwrap();
    assert_ne!(id, copy);
    assert_eq!(draft(&reopened, id).unwrap(), original);
    assert_eq!(draft(&reopened, copy).unwrap(), d);
    assert_eq!(recovery::recover(&reopened).unwrap(), None);
    assert_eq!(
        numbering::get_numbering_settings(&reopened).unwrap()[0].next_counter,
        1
    );
    backup::restore_backup(&reopened, path, true, &archive.fingerprint).unwrap();
    assert_eq!(draft(&reopened, copy).unwrap(), d);
    assert_eq!(recovery::recover(&reopened).unwrap(), None);
}
#[test]
fn cancelled_and_finalized_edits_cannot_be_resurrected() {
    let (_temp, db, d) = setup();
    let session = recovery::Session::default();
    session.checkpoint().store(&db, None, Some(&d)).unwrap();
    let queued = session.checkpoint();
    session.invalidate();
    recovery::discard(&db).unwrap();
    queued.store(&db, None, Some(&d)).unwrap();
    assert_eq!(recovery::recover(&db).unwrap(), None);
    session.checkpoint().store(&db, None, Some(&d)).unwrap();
    let id = invoices::save(&db, None, &d).unwrap();
    assert_eq!(recovery::recover(&db).unwrap(), None);
    session.checkpoint().store(&db, Some(id), Some(&d)).unwrap();
    issue(&db, Some(id), &d).unwrap();
    assert!(session.checkpoint().store(&db, Some(id), Some(&d)).is_err());
    assert_eq!(recovery::recover(&db).unwrap(), None);
    assert_eq!(history(&db, "", "", "", None).unwrap().len(), 1);
}
#[test]
fn failed_save_and_issue_keep_checkpoint_and_number() {
    let (_temp, db, mut d) = setup();
    let id = invoices::save(&db, None, &d).unwrap();
    d.lines[0].description = "Dane do odzyskania".into();
    let session = recovery::Session::default();
    session.checkpoint().store(&db, Some(id), Some(&d)).unwrap();
    db.with_connection(|c|{
        c.execute_batch("CREATE TEMP TRIGGER fail_update BEFORE UPDATE ON invoices BEGIN SELECT RAISE(ABORT,'test'); END;")?;
        Ok(())
    }).unwrap();
    assert!(invoices::save(&db, Some(id), &d).is_err());
    assert!(issue(&db, Some(id), &d).is_err());
    let recovered = recovery::recover(&db).unwrap().unwrap();
    assert_eq!(draft(&db, recovered).unwrap(), d);
    assert_eq!(issue(&db, None, &d).unwrap().number, "1/2028");
}
#[test]
fn issue_across_months_and_years_with_non_sequential_dates() {
    let (_temp, db, mut d) = setup();
    let series = NumberingSeriesSettings {
        reset_policy: Some(NumberResetPolicy::Monthly),
        format: "{year}/{month}/{counter}".into(),
        next_counter: 10,
        ..numbering::default_series()
    };
    numbering::save_numbering_settings(&db, series).unwrap();
    for (date, number) in [
        ("2027-12-31", "2027/12/10"),
        ("2028-01-01", "2028/01/1"),
        ("2028-02-29", "2028/02/1"),
        ("2027-12-30", "2027/12/11"),
        ("2028-01-16", "2028/01/2"),
    ] {
        d.issued = date.into();
        d.sold = date.into();
        d.due = dualzone_garage_lib::models::invoice::payment_due(date, 14).unwrap();
        assert_eq!(issue(&db, None, &d).unwrap().number, number);
    }
}
#[test]
fn validation_and_deadlines_handle_unusual_inputs() {
    use dualzone_garage_lib::models::invoice::payment_due;
    let (_temp, db, mut d) = setup();
    assert_eq!(payment_due("2028-02-28", 1).as_deref(), Some("2028-02-29"));
    assert_eq!(payment_due("2028-12-31", 0).as_deref(), Some("2028-12-31"));
    assert_eq!(payment_due("9999-12-31", 1), None);
    assert_eq!(payment_due("2028-01-01", 3651), None);
    d.buyer.email = "brak@".into();
    assert!(preview(&db, &d).is_err());
    d.buyer.email.clear();
    d.lines[0].discount = "100,01".into();
    assert!(issue(&db, None, &d).is_err());
    d.lines[0].discount.clear();
    d.extra_notes = "test\u{1}".into();
    assert!(preview(&db, &d).is_err());
    d.extra_notes.clear();
    assert_eq!(issue(&db, None, &d).unwrap().number, "1/2028");
}
#[test]
fn discounted_form_snapshot_pdf_and_print_agree() {
    let (temp, db, mut d) = setup();
    d.extra_notes = "Druga uwaga. Łódź i Żyrardów.".into();
    d.lines[0].discount = "10".into();
    d.lines[0].description = "Opis części i zakres prac.\nPróba po wymianie.".into();
    d.lines.push(Line {
        name: "Usługa testowa".into(),
        quantity: "1,25".into(),
        unit: "h".into(),
        net_price: "100".into(),
        tax: "8%".into(),
        discount: "12,50%".into(),
        description: "Dodatkowa diagnostyka".into(),
    });
    let expected = calculation::Amounts {
        net: 12692,
        vat: 1278,
        gross: 13970,
    };
    assert_eq!(calculation::totals(&d.lines).unwrap(), expected);
    assert_eq!(preview(&db, &d).unwrap().amounts, expected);
    let id = invoices::save(&db, None, &d).unwrap();
    issue(&db, Some(id), &d).unwrap();
    let stored = issued(&db, id).unwrap();
    assert_eq!(stored.amounts, expected);
    assert_eq!(stored.data, d);
    let summary = history(&db, "", "", "", None).unwrap().remove(0);
    assert_eq!(summary.gross, Some(expected.gross));
    let copied = copy_as_draft(&db, id).unwrap();
    assert_eq!(draft(&db, copied).unwrap().lines, d.lines);
    let path = temp.path().join("discounts.zip");
    let zip = backup::create_backup(&db, path.clone()).unwrap();
    backup::restore_backup(&db, path, true, &zip.fingerprint).unwrap();
    let doc = Document::new(&issued(&db, id).unwrap()).unwrap();
    assert_eq!(doc.count(), 1);
    let pdf = doc.pdf().unwrap();
    let print = doc.png(0, 2).unwrap();
    if std::env::var_os("DZ_TEST_PDF").is_some() {
        std::fs::write("target/discount-test.pdf", pdf).unwrap();
        std::fs::write("target/discount-print.png", print).unwrap();
    }
    d.lines[0].name = "Nazwa długa bez odstępów ".to_owned() + &"Ł".repeat(1500);
    d.lines[0].description = "Opis & zakres <próba>\n".repeat(120);
    let doc = Document::new(&preview(&db, &d).unwrap()).unwrap();
    assert!(doc.count() >= 4);
    assert!(doc.pdf().unwrap().starts_with(b"%PDF-"));
}

#[test]
fn upgrade_v5_and_restore_its_zip_without_changing_originals() {
    let (temp, db, d) = setup();
    let mut snapshot = serde_json::to_value(&d).unwrap();
    snapshot.as_object_mut().unwrap().remove("extra_notes");
    for key in ["discount", "description"] {
        snapshot["lines"][0].as_object_mut().unwrap().remove(key);
    }
    let old_number = issue(&db, None, &d).unwrap().number;
    let id = invoices::save(&db, None, &d).unwrap();
    db.with_connection(|c| {
        c.execute_batch(
            "DROP TABLE draft_recovery; DROP TABLE period_counters; PRAGMA user_version=5;",
        )?;
        c.execute(
            "UPDATE invoices SET snapshot=?1 WHERE id=?2",
            rusqlite::params![snapshot.to_string(), id],
        )?;
        Ok(())
    })
    .unwrap();
    let path = temp.path().join("v5.zip");
    let zip = backup::create_backup(&db, path.clone()).unwrap();
    assert_eq!(zip.schema_version, 5);
    drop(db);
    let db = DatabaseState::open(temp.path().join("profile")).unwrap();
    assert_eq!(draft(&db, id).unwrap(), d);
    assert_eq!(issued(&db, 1).unwrap().number, old_number);
    assert_eq!(issue(&db, Some(id), &d).unwrap().number, "2/2028");
    let restored = backup::restore_backup(&db, path, true, &zip.fingerprint).unwrap();
    assert_eq!(restored.restored_schema_version, 6);
    assert_eq!(draft(&db, id).unwrap(), d);
    assert_eq!(issue(&db, Some(id), &d).unwrap().number, "2/2028");
}

#[test]
fn pre_070_garage_preference_is_distinct_from_current_modern() {
    let (_temp, db, draft) = setup();
    db.with_connection(|c| {
        c.execute(
            r#"INSERT INTO settings (key, value_json) VALUES ('appearance', '{"template":"modern"}')"#,
            [],
        )?;
        Ok(())
    }).unwrap();
    let mut appearance = settings::get_settings(&db).unwrap().appearance;
    assert_eq!(appearance.template.as_deref(), Some("dzg"));
    assert_eq!(preview(&db, &draft).unwrap().appearance, appearance);
    assert_eq!(issue(&db, None, &draft).unwrap().appearance, appearance);
    appearance.template = Some("modern".into());
    settings::save_appearance_settings(&db, appearance.clone()).unwrap();
    assert_eq!(preview(&db, &draft).unwrap().appearance, appearance);
    assert_eq!(issue(&db, None, &draft).unwrap().appearance, appearance);
    assert_eq!(
        issued(&db, 1).unwrap().appearance.template.as_deref(),
        Some("dzg")
    );
}

#[test]
fn issued_layout_and_logo_survive_settings_changes_and_restore() {
    use dualzone_garage_lib::models::invoice::DocumentLayout;

    let (temp, db, draft) = setup();
    let source = temp.path().join("test-logo.png");
    image::RgbImage::from_pixel(120, 40, image::Rgb([255, 111, 0]))
        .save(&source)
        .unwrap();
    settings::set_company_logo(&db, source).unwrap();
    let mut appearance = DocumentAppearanceSettings {
        template: Some("dzg".into()),
        show_logo: Some(true),
        ..Default::default()
    };
    settings::save_appearance_settings(&db, appearance.clone()).unwrap();
    let proof = preview(&db, &draft).unwrap();
    let original = issue(&db, None, &draft).unwrap();
    assert_eq!(proof.layout, DocumentLayout::A4V1);
    assert_eq!(original.layout, proof.layout);
    assert_eq!(original.appearance, appearance);
    assert!(proof.logo.is_some());
    assert_eq!(original.logo, proof.logo);
    let pixels = Document::new(&original).unwrap().png(0, 1).unwrap();

    appearance.template = Some("modern".into());
    settings::save_appearance_settings(&db, appearance.clone()).unwrap();
    settings::remove_company_logo(&db).unwrap();
    let next = preview(&db, &draft).unwrap();
    assert_eq!(next.appearance, appearance);
    assert!(next.logo.is_none());
    let check_snapshot = || {
        let saved = issued(&db, 1).unwrap();
        assert_eq!(saved.layout, original.layout);
        assert_eq!(saved.logo, original.logo);
        assert_eq!(saved.appearance, original.appearance);
        assert!(Document::new(&saved).unwrap().png(0, 1).unwrap() == pixels);
    };
    check_snapshot();
    let path = temp.path().join("invoices.zip");
    let archive = backup::create_backup(&db, path.clone()).unwrap();
    backup::restore_backup(&db, path, true, &archive.fingerprint).unwrap();
    check_snapshot();
}

#[test]
fn largest_net_price_remains_printable_at_the_upper_boundary() {
    let (_temp, db, mut d) = setup();
    let line = &mut d.lines[0];
    line.net_price = "92233720368547758,07".into();
    line.quantity = "2".into();
    line.discount = "50".into();
    line.tax = "np".into();
    let original = issue(&db, None, &d).unwrap();
    assert_eq!(original.amounts.gross, i64::MAX);
    let doc = Document::new(&original).unwrap();
    assert!(doc.pdf().unwrap().starts_with(b"%PDF-"));
    assert!(doc.png(0, 2).unwrap().starts_with(b"\x89PNG"));
}

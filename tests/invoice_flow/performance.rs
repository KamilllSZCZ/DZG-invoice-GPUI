use super::{DatabaseState, Document, issue, issued, setup};
use dualzone_garage_lib::services::register::{self, Filter, Period};
use std::time::Instant;

// Expand one real snapshot in a disposable profile. Exclude fixture generation from measurements.
fn expand(db: &DatabaseState, count: i64) {
    db.with_connection(|conn|{
        let tx=conn.transaction()?;
        tx.execute(
            "WITH RECURSIVE seq(n) AS (
                SELECT max(id)+1 FROM invoices
                UNION ALL SELECT n+1 FROM seq WHERE n < ?1
            ), docs AS (
                SELECT n, n || '/2028' num, 'Łódź – nabywca ' || n buyer FROM seq
            )
            INSERT INTO invoices (id,revision,customer,issue_date,currency,number,net_grosz,vat_grosz,gross_grosz,snapshot)
            SELECT n,n,buyer,issue_date,currency,num,net_grosz,vat_grosz,gross_grosz,
                json_set(snapshot,'$.number',num,'$.data.buyer.name',buyer,'$.data.customer_id',NULL)
            FROM invoices CROSS JOIN docs WHERE invoices.id=1", [count])?;
        tx.execute(
            "INSERT INTO issued_numbers (document_type,formatted_number)
             SELECT (SELECT document_type FROM issued_numbers LIMIT 1), number FROM invoices WHERE id > (SELECT count(*) FROM issued_numbers)",[])?;
        tx.commit()?;
        Ok(())
    }).unwrap();
    assert_eq!(
        issued(db, count).unwrap().data.buyer.name,
        format!("Łódź – nabywca {count}")
    );
}

fn measure(label: &str, mut work: impl FnMut()) {
    let mut samples = [0.; 5];
    for sample in &mut samples {
        let start = Instant::now();
        work();
        *sample = start.elapsed().as_secs_f64() * 1000.;
    }
    let first = samples[0];
    samples.sort_by(f64::total_cmp);
    eprintln!(
        "{label}: first {first:.2} ms, median {:.2} ms, max {:.2} ms",
        samples[2], samples[4]
    );
}

#[test]
#[ignore = "local benchmark: writes 100,000 synthetic documents to a temporary SQLite database"]
fn large_register_and_pdf() {
    let (_temp, db, data) = setup();
    let invoice = issue(&db, None, &data).unwrap();
    measure("PDF", || {
        let doc = Document::new(&invoice).unwrap();
        assert_eq!(doc.count(), 1);
        assert!(doc.pdf().unwrap().starts_with(b"%PDF-"));
    });
    for count in [10_000, 50_000, 100_000] {
        expand(&db, count);
        for (case, text, expected) in [
            ("list", "", count as usize),
            ("number", "9999/2028", count as usize / 10_000),
            ("buyer", "łÓDŹ", count as usize - 1),
            ("absent", "Nieistniejący", 0),
        ] {
            let filter = Filter {
                query: text.into(),
                issued: Some(true),
                ..Default::default()
            };
            measure(&format!("{count} {case}"), || {
                let result = register::search(&db, &filter, 0, 10).unwrap();
                assert_eq!(result.count, expected);
                assert_eq!(result.rows.len(), expected.min(10));
            });
        }
        measure(&format!("{count} dashboard"), || {
            let stats = register::overview(&db, Period::All, data.issued.parse().unwrap()).unwrap();
            assert_eq!(stats.issued as i64, count);
            assert_eq!(stats.recent.len(), 4);
        });
    }
}

use base64::Engine;
use dualzone_garage_lib::{
    models::{
        invoice::{DocumentLayout, Draft, Invoice},
        settings::{DocumentAppearanceSettings, SellerProfile},
    },
    services::{
        calculation::{self, Line},
        directories::Customer,
        document::{Document, PrintOptions},
    },
};
use std::fs;

fn sample(style: &str, items: usize) -> Invoice {
    let mut logo = resvg::tiny_skia::Pixmap::new(192, 192).unwrap();
    let icon =
        resvg::usvg::Tree::from_str(include_str!("../installer/garage.svg"), &Default::default())
            .unwrap();
    resvg::render(
        &icon,
        resvg::tiny_skia::Transform::from_scale(3., 3.),
        &mut logo.as_mut(),
    );
    let data = Draft {
        issued: "2026-12-24".into(),
        sold: "2026-12-23".into(),
        due: "2027-01-07".into(),
        place: "Łódź".into(),
        method: "Przelew".into(),
        currency: "PLN".into(),
        vat_status: "dane testowe".into(),
        buyer: Customer {
            name: "Przykładowy Nabywca & Spółka".into(),
            address: "ul. Próbna 8\n00-000 Warszawa".into(),
            ..Default::default()
        },
        notes: "Dokument demonstracyjny. Wszystkie dane i stawki są przykładowe.".into(),
        lines: (0..items)
            .map(|n| match n % 3 {
                0 => Line {
                    name: "Diagnostyka układu hamulcowego".into(),
                    description: "Pomiar siły hamowania i kontrola przewodów.".into(),
                    quantity: "1,5".into(),
                    unit: "h".into(),
                    net_price: "160".into(),
                    tax: "23%".into(),
                    discount: "10".into(),
                },
                1 => Line {
                    name: "Wymiana oleju silnikowego".into(),
                    quantity: "1".into(),
                    unit: "usł.".into(),
                    net_price: "110".into(),
                    tax: "8%".into(),
                    ..Default::default()
                },
                _ => Line {
                    name: "Filtr oleju".into(),
                    quantity: "1".into(),
                    unit: "szt.".into(),
                    net_price: "48,90".into(),
                    tax: "23%".into(),
                    ..Default::default()
                },
            })
            .collect(),
        ..Default::default()
    };
    let rows = calculation::rows(&data.lines).unwrap();
    Invoice {
        number: "WZÓR / 12 / 2026".into(),
        layout: DocumentLayout::A4V1,
        seller: SellerProfile {
            name: Some("Dual Zone Garage • Przykład".into()),
            address: Some("ul. Przykładowa 12".into()),
            postal_code: Some("00-000".into()),
            city: Some("Łódź".into()),
            email: Some("biuro@example.invalid".into()),
            ..Default::default()
        },
        appearance: DocumentAppearanceSettings {
            template: Some(style.into()),
            ..Default::default()
        },
        logo: Some(format!(
            "data:image/png;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(logo.encode_png().unwrap())
        )),
        amounts: calculation::sum(&rows).unwrap(),
        rows,
        data,
    }
}

#[test]
fn three_stored_templates_and_legacy_snapshot() {
    let mut previews = Vec::new();
    for template in ["classic", "modern", "dzg"] {
        let original = sample(template, 3);
        let mut stored = serde_json::to_value(&original).unwrap();
        let invoice: Invoice = serde_json::from_value(stored.clone()).unwrap();
        let doc = Document::new(&invoice).unwrap();
        assert_eq!(doc.count(), 1);
        let image = doc.png(0, 1).unwrap();
        assert!(!previews.contains(&image));
        previews.push(image);
        assert!(doc.pdf().unwrap().starts_with(b"%PDF-"));
        stored.as_object_mut().unwrap().remove("layout");
        let old: Invoice = serde_json::from_value(stored).unwrap();
        assert_eq!(old.layout, DocumentLayout::Legacy);
        assert_eq!(old.data, original.data);
        #[cfg(windows)]
        assert!(
            Document::new(&old)
                .unwrap()
                .pdf()
                .unwrap()
                .starts_with(b"%PDF-")
        );
    }
}

#[test]
fn windows_filename_and_bounded_rasters() {
    let mut i = sample("modern", 1);
    i.number = r#"FV:12/03\2026?*<>|"#.into();
    let doc = Document::new(&i).unwrap();
    assert_eq!(doc.filename(), "Faktura-FV-12-03-2026.pdf");
    assert!(
        doc.print_png(
            0,
            PrintOptions {
                dpi: 0,
                grayscale: false
            }
        )
        .is_err()
    );
    assert!(doc.print_png(1, PrintOptions::default()).is_err());
    let png = doc.thumbnail(0).unwrap();
    let image = image::load_from_memory(&png).unwrap();
    assert_eq!((image.width(), image.height()), (144, 204));
    for (dpi, dimensions) in [(150, (1240, 1754)), (300, (2480, 3508))] {
        let bytes = doc
            .print_png(
                0,
                PrintOptions {
                    dpi,
                    grayscale: dpi == 150,
                },
            )
            .unwrap();
        if dpi == 150 {
            let pixels = image::load_from_memory(&bytes).unwrap().to_rgb8();
            assert!(pixels.pixels().all(|p| p[0] == p[1] && p[1] == p[2]));
        }
        let decoder = image::ImageReader::new(std::io::Cursor::new(bytes))
            .with_guessed_format()
            .unwrap();
        assert_eq!(decoder.into_dimensions().unwrap(), dimensions);
    }
}

#[test]
fn long_invoice_random_access_and_page_breaks() {
    let mut invoice = sample("dzg", 1000);
    invoice.data.lines[1].description = "Zażółć gęślą jaźń <&>\n".repeat(120);
    invoice.data.lines[2].name = "WWWŁ".repeat(500);
    let doc = Document::new(&invoice).unwrap();
    assert!(doc.count() > 50);
    for index in [doc.count() - 1, doc.count() / 2, 0] {
        assert!(doc.thumbnail(index).unwrap().starts_with(b"\x89PNG"));
    }
    assert!(doc.thumbnail(doc.count()).is_err());
    let pdf = doc.pdf().unwrap();
    let pages = format!("/Count {}", doc.count());
    assert!(
        pdf.windows(pages.len())
            .any(|part| part == pages.as_bytes())
    );
    if std::env::var_os("DZ_TEST_PDF").is_some() {
        let path = std::path::Path::new("target/document-output");
        fs::create_dir_all(path).unwrap();
        fs::write(path.join("long.pdf"), pdf).unwrap();
    }
}

#[test]
fn document_verification_fixtures() {
    let export = std::env::var_os("DZ_TEST_PDF").is_some();
    let path = std::path::Path::new("target/document-output");
    if export {
        fs::create_dir_all(path).unwrap();
    }
    for (name, template, items) in [
        ("classic", "classic", 3),
        ("modern", "modern", 3),
        ("dzg", "dzg", 3),
        ("multi", "dzg", 34),
        ("edge", "classic", 1),
    ] {
        let mut invoice = sample(template, items);
        if name == "edge" {
            invoice.data.lines[0].net_price = "92233720368547758,07".into();
            invoice.data.lines[0].quantity = "1".into();
            invoice.data.lines[0].discount.clear();
            invoice.data.lines[0].tax = "np".into();
            invoice.data.lines[0].description = "Zażółć gęślą jaźń <&>\n".repeat(92);
            invoice.data.buyer.name = "W".repeat(180);
            invoice.rows = calculation::rows(&invoice.data.lines).unwrap();
            invoice.amounts = calculation::sum(&invoice.rows).unwrap();
        }
        let doc = Document::new(&invoice).unwrap();
        if items == 34 || name == "edge" {
            assert!(doc.count() > 1);
        } else {
            assert_eq!(doc.count(), 1);
        }
        let pdf = doc.pdf().unwrap();
        assert!(pdf.starts_with(b"%PDF-"));
        if !export {
            continue;
        }
        fs::write(path.join(format!("{name}.pdf")), pdf).unwrap();
        for index in 0..doc.count() {
            fs::write(
                path.join(format!("{name}-{index}.png")),
                doc.png(index, 1).unwrap(),
            )
            .unwrap();
            if matches!(name, "dzg" | "multi") {
                for dpi in [150, 300] {
                    let dir = path.join(format!("{name}-{dpi}-{}p", doc.count()));
                    fs::create_dir_all(&dir).unwrap();
                    fs::write(
                        dir.join(format!("{index:08}.png")),
                        doc.print_png(
                            index,
                            PrintOptions {
                                dpi,
                                grayscale: dpi == 150,
                            },
                        )
                        .unwrap(),
                    )
                    .unwrap();
                }
            }
        }
        eprintln!("{name}  {} pages", doc.count());
    }
}

use super::{
    calculation::{self, invalid},
    directories::display_price as money,
};
use crate::{errors::AppError, models::invoice::Invoice};
use pdf_writer::{Content, Finish, Name, Pdf, Rect, Ref};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn text(x: i32, y: i32, size: i32, s: &str, bold: bool, right: bool) -> String {
    format!(
        "<text x='{x}' y='{y}' font-size='{size}' font-weight='{}' text-anchor='{}'>{}</text>",
        if bold { "bold" } else { "normal" },
        if right { "end" } else { "start" },
        escape(s)
    )
}
fn wrap(s: &str, width: usize) -> Vec<String> {
    let mut out = vec![];
    for line in s.lines() {
        let mut buf = String::new();
        for word in line.split_whitespace() {
            if !buf.is_empty() && buf.chars().count() + 1 + word.chars().count() > width {
                out.push(std::mem::take(&mut buf))
            }
            if !buf.is_empty() {
                buf.push(' ')
            }
            for c in word.chars().filter(|c| !c.is_control()) {
                if buf.chars().count() >= width {
                    out.push(std::mem::take(&mut buf))
                }
                buf.push(c)
            }
        }
        out.push(buf)
    }
    out
}
struct Layout {
    pages: Vec<String>,
    current: String,
    y: i32,
    accent: &'static str,
}
impl Layout {
    fn page(&mut self) {
        if !self.current.is_empty() {
            self.pages.push(std::mem::take(&mut self.current));
        }
        self.current = format!(
            "<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='800' height='1132' font-family='Consolas' fill='#222433'><rect width='800' height='1132' fill='white'/><rect x='48' y='42' width='704' height='5' fill='{}'/>",
            self.accent
        );
        self.y = 78;
    }
    fn add(&mut self, s: String) {
        self.current.push_str(&s);
    }
    fn reserve(&mut self, h: i32) {
        if self.y + h > 1056 {
            self.page()
        }
    }
    fn paragraph(&mut self, s: &str, bold: bool) {
        for l in wrap(s, 88) {
            self.reserve(20);
            self.add(text(48, self.y, 14, &l, bold, false));
            self.y += 20;
        }
    }
    fn heading(&mut self) {
        self.reserve(62);
        self.add(format!(
            "<rect x='48' y='{}' width='704' height='28' rx='3' fill='#e9ebf1'/>",
            self.y - 18
        ));
        for (x, label) in [
            (56, "Pozycja"),
            (306, "Ilość"),
            (420, "Cena netto"),
            (525, "Netto"),
            (589, "VAT"),
            (662, "Podatek"),
            (744, "Brutto"),
        ] {
            self.add(text(x, self.y, 12, label, true, x != 56))
        }
        self.y += 31;
    }
    fn item(&mut self, values: [String; 7]) {
        // Keep unusually large numbers intact rather than splitting a price across lines.
        if [10, 15, 14, 8, 10, 11]
            .into_iter()
            .zip(&values[1..])
            .any(|(width, v)| v.chars().count() > width)
        {
            self.reserve(65);
            self.paragraph(&values[0], true);
            self.reserve(65);
            self.paragraph(
                &format!(
                    "Ilość {}   Cena netto {}   VAT {}",
                    values[1], values[2], values[4]
                ),
                false,
            );
            self.paragraph(
                &format!(
                    "Netto {}   Podatek {}   Brutto {}",
                    values[3], values[5], values[6]
                ),
                false,
            );
            self.y += 12;
            return;
        }
        let cells = values
            .iter()
            .zip([26, 10, 15, 14, 8, 10, 11])
            .map(|(s, w)| wrap(s, w))
            .collect::<Vec<_>>();
        let height = cells.iter().map(Vec::len).max().unwrap_or(1);
        if self.y + 18 * height.min(48) as i32 > 1056 {
            self.page();
            self.heading()
        }
        for n in 0..height {
            if self.y > 1040 {
                self.page();
                self.heading()
            }
            for (cell, x) in cells.iter().zip([56, 306, 420, 525, 589, 662, 744]) {
                if let Some(s) = cell.get(n) {
                    self.add(text(x, self.y, 12, s, false, x != 56))
                }
            }
            self.y += 18;
        }
        self.add(format!(
            "<path d='M48 {}h704' stroke='#dbdde4'/>",
            self.y - 6
        ));
        self.y += 13;
    }
}
fn layout(i: &Invoice) -> Result<Vec<String>, AppError> {
    let d = &i.data;
    let a = &i.appearance;
    let s = &i.seller;
    let mut p = Layout {
        pages: vec![],
        current: String::new(),
        y: 0,
        accent: if a.template.as_deref() == Some("modern") {
            "#ff6f00"
        } else {
            "#353747"
        },
    };
    p.page();
    if let Some(logo) = i.logo.as_ref().filter(|_| a.show_logo != Some(false))
        && (logo.starts_with("data:image/png;base64,")
            || logo.starts_with("data:image/jpeg;base64,"))
        && logo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ":;/+,=".contains(c))
    {
        p.add(format!(
            "<image x='638' y='54' width='112' height='50' xlink:href='{logo}'/>"
        ));
    }
    for line in wrap(&format!("Faktura {}", i.number), 40) {
        p.reserve(32);
        p.add(text(48, p.y + 6, 25, &line, true, false));
        p.y += 32;
    }
    p.y += 10;
    p.paragraph(
        &format!(
            "Wystawienie  {}    Sprzedaż  {}    {}",
            d.issued, d.sold, d.place
        ),
        false,
    );
    p.y += 12;
    let mut seller = vec![s.name.clone().unwrap_or_default()];
    if a.show_address != Some(false) {
        seller.extend([
            s.address.clone().unwrap_or_default(),
            format!(
                "{} {} {}",
                s.postal_code.as_deref().unwrap_or(""),
                s.city.as_deref().unwrap_or(""),
                s.country.as_deref().unwrap_or("")
            ),
        ])
    }
    for (flag, v, prefix) in [
        (None, &s.tax_id, "NIP "),
        (None, &s.registration_id, "Nr rej. "),
        (a.show_email, &s.email, ""),
        (a.show_phone, &s.phone, ""),
        (a.show_website, &s.website, ""),
    ] {
        if let Some(v) = v.as_ref().filter(|_| flag != Some(false)) {
            seller.push(format!("{prefix}{v}"))
        }
    }
    seller.push(format!("Status VAT  {}", d.vat_status));
    let b = &d.buyer;
    let mut buyer = vec![b.name.clone(), b.address.clone()];
    if !b.tax_id.is_empty() {
        buyer.push(format!("NIP {}", b.tax_id))
    }
    buyer.extend([b.email.clone(), b.phone.clone()]);
    let columns = [seller, buyer].map(|v| {
        v.iter()
            .filter(|s| !s.trim().is_empty())
            .flat_map(|s| wrap(s, 43))
            .collect::<Vec<_>>()
    });
    p.reserve(62);
    p.add(text(48, p.y, 14, "SPRZEDAWCA", true, false));
    p.add(text(412, p.y, 14, "NABYWCA", true, false));
    p.y += 24;
    for n in 0..columns[0].len().max(columns[1].len()) {
        p.reserve(20);
        for (col, x) in columns.iter().zip([48, 412]) {
            if let Some(v) = col.get(n) {
                p.add(text(x, p.y, 14, v, n == 0, false));
            }
        }
        p.y += 20;
    }
    p.y += 26;
    p.heading();
    let rates = calculation::by_tax(&d.lines, &i.rows)?;
    if calculation::sum(&i.rows)? != i.amounts {
        return Err(invalid("Niespójne sumy dokumentu."));
    }
    for (index, (l, r)) in d.lines.iter().zip(&i.rows).enumerate() {
        let rate = calculation::tax_label(&l.tax)?;
        let mut name = format!("{}. {}", index + 1, l.name);
        if calculation::discount_rate(&l.discount)? > 0 {
            name.push_str(&format!(
                "\nRabat {}%",
                l.discount.trim().trim_end_matches('%').trim()
            ));
        }
        if !l.description.trim().is_empty() {
            name.push('\n');
            name.push_str(&l.description);
        }
        p.item([
            name,
            format!("{} {}", l.quantity, l.unit),
            money(r.price_grosz),
            money(r.amounts.net),
            rate,
            money(r.amounts.vat),
            money(r.amounts.gross),
        ]);
    }
    p.y += 8;
    for (rate, calculation::Amounts { net, vat, gross }) in rates {
        p.paragraph(
            &format!(
                "VAT {rate}    Netto {}    Podatek {}    Brutto {}",
                money(net),
                money(vat),
                money(gross)
            ),
            false,
        )
    }
    p.reserve(110);
    p.y += 13;
    p.paragraph(
        &format!(
            "Razem netto {}    VAT {}",
            money(i.amounts.net),
            money(i.amounts.vat)
        ),
        true,
    );
    p.y += 10;
    p.add(text(
        48,
        p.y,
        21,
        &format!("Brutto   {} {}", money(i.amounts.gross), d.currency),
        true,
        false,
    ));
    p.y += 38;
    p.paragraph(
        &format!("Termin płatności  {}    Metoda  {}", d.due, d.method),
        false,
    );
    if let Some(bank) = s
        .bank_account
        .as_ref()
        .filter(|_| a.show_bank_account != Some(false))
    {
        p.paragraph(&format!("Rachunek  {bank}"), false)
    }
    if !d.notes.is_empty() {
        p.y += 14;
        p.paragraph(&d.notes, false)
    }
    if !d.extra_notes.trim().is_empty() {
        p.y += 14;
        p.reserve(42);
        p.paragraph("Dodatkowe uwagi", true);
        p.paragraph(&d.extra_notes, false);
    }
    if let Some(footer) = &a.footer {
        p.y += 16;
        p.paragraph(footer, false)
    }
    p.pages.push(p.current);
    let count = p.pages.len();
    for (idx, page) in p.pages.iter_mut().enumerate() {
        page.push_str(&text(
            48,
            1090,
            12,
            &i.number.chars().take(80).collect::<String>(),
            false,
            false,
        ));
        page.push_str(&text(
            752,
            1090,
            12,
            &format!("{} / {}", idx + 1, count),
            true,
            true,
        ));
        page.push_str("</svg>");
    }
    Ok(p.pages)
}

pub struct Document {
    pages: Vec<usvg::Tree>,
}
impl Document {
    pub fn new(invoice: &Invoice) -> Result<Self, AppError> {
        let mut opt = usvg::Options::default();
        let fonts = std::path::PathBuf::from(
            std::env::var_os("WINDIR").ok_or_else(|| invalid("Brak katalogu Windows."))?,
        )
        .join("Fonts");
        for file in ["consola.ttf", "consolab.ttf"] {
            opt.fontdb_mut()
                .load_font_file(fonts.join(file))
                .map_err(|_| invalid("Brak czcionki Consolas."))?
        }
        let pages = layout(invoice)?
            .iter()
            .map(|svg| {
                usvg::Tree::from_str(svg, &opt).map_err(|_| invalid("Błąd układu dokumentu."))
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self { pages })
    }
    pub fn count(&self) -> usize {
        self.pages.len()
    }
    pub fn png(&self, index: usize, scale: u32) -> Result<Vec<u8>, AppError> {
        let tree = self
            .pages
            .get(index)
            .ok_or_else(|| invalid("Brak strony."))?;
        if !(1..=4).contains(&scale) {
            return Err(invalid("Nieobsługiwana skala podglądu."));
        }
        let mut pix = tiny_skia::Pixmap::new(800 * scale, 1132 * scale)
            .ok_or_else(|| invalid("Brak pamięci."))?;
        resvg::render(
            tree,
            tiny_skia::Transform::from_scale(scale as f32, scale as f32),
            &mut pix.as_mut(),
        );
        pix.encode_png().map_err(|_| invalid("Błąd podglądu."))
    }
    pub fn pdf(&self) -> Result<Vec<u8>, AppError> {
        let mut pdf = Pdf::new();
        let mut alloc = Ref::new(1);
        let root = alloc.bump();
        let tree = alloc.bump();
        pdf.catalog(root).pages(tree);
        let ids = self.pages.iter().map(|_| alloc.bump()).collect::<Vec<_>>();
        pdf.pages(tree)
            .kids(ids.iter().copied())
            .count(ids.len() as i32);
        for (page, id) in self.pages.iter().zip(ids) {
            let (chunk, x) = svg2pdf::to_chunk(page, Default::default())
                .map_err(|_| invalid("Błąd konwersji PDF."))?;
            let mut map = HashMap::new();
            let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| alloc.bump()));
            let stream = alloc.bump();
            let name = Name(b"Invoice");
            let mut target = pdf.page(id);
            target
                .parent(tree)
                .media_box(Rect::new(0., 0., 595., 842.))
                .contents(stream);
            let reference = map
                .get(&x)
                .ok_or_else(|| invalid("Brak zawartości strony PDF."))?;
            target.resources().x_objects().pair(name, *reference);
            target.finish();
            let mut content = Content::new();
            content
                .transform([595., 0., 0., 842., 0., 0.])
                .x_object(name);
            pdf.stream(stream, &content.finish());
            pdf.extend(&chunk);
        }
        Ok(pdf.finish())
    }
}

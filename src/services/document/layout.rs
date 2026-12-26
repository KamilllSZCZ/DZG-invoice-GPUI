//! A4 in 800 × 1132 layout units. Only geometry and type metrics use floating point.
use super::{AppError, Invoice, calculation, escape, invalid, money};
use std::fmt::Write as _;
use ttf_parser::Face;

const LEFT: i32 = 48;
const RIGHT: i32 = 752;
const BOTTOM: i32 = 1052;
const INK: &str = "#192332";
const SOFT: &str = "#49566a";
const RULE: &str = "#cbd2db";
const NUMBERS: [i32; 6] = [360, 446, 527, 580, 654, 742];

#[derive(Clone, Copy, PartialEq)]
enum Style {
    Classic,
    Modern,
    Garage,
}
impl Style {
    fn accent(self) -> &'static str {
        match self {
            Self::Classic => "#203552",
            Self::Modern => "#006e67",
            Self::Garage => "#78208b",
        }
    }
    fn tint(self) -> &'static str {
        match self {
            Self::Classic => "#eef2f6",
            Self::Modern => "#e7f5f2",
            Self::Garage => "#f5eff8",
        }
    }
}

struct Fonts {
    regular: Face<'static>,
    bold: Face<'static>,
}
impl Fonts {
    fn new() -> Result<Self, AppError> {
        let read =
            |bytes| Face::parse(bytes, 0).map_err(|_| invalid("Nie można odczytać kroju Lato."));
        Ok(Self {
            regular: read(super::REGULAR)?,
            bold: read(super::BOLD)?,
        })
    }
    fn advance(&self, c: char, size: i32, bold: bool) -> f32 {
        let face = if bold { &self.bold } else { &self.regular };
        let units = face
            .glyph_index(c)
            .and_then(|id| face.glyph_hor_advance(id))
            .unwrap_or(face.units_per_em());
        f32::from(units) * size as f32 / f32::from(face.units_per_em())
    }
    fn width(&self, value: &str, size: i32, bold: bool) -> f32 {
        value.chars().map(|c| self.advance(c, size, bold)).sum()
    }
    fn wrap(&self, value: &str, width: i32, size: i32, bold: bool) -> Vec<String> {
        let max = width as f32 - 3.;
        let space = self.advance(' ', size, bold);
        let mut lines = Vec::new();
        for paragraph in value.lines() {
            let mut line = String::new();
            let mut x = 0.;
            for word in paragraph.split_whitespace() {
                if !line.is_empty() {
                    if x + space + self.width(word, size, bold) > max {
                        lines.push(std::mem::take(&mut line));
                        x = 0.;
                    } else {
                        line.push(' ');
                        x += space;
                    }
                }
                for c in word.chars().filter(|v| !v.is_control()) {
                    let w = self.advance(c, size, bold);
                    if x + w > max && !line.is_empty() {
                        lines.push(std::mem::take(&mut line));
                        x = 0.;
                    }
                    x += w;
                    line.push(c);
                }
            }
            lines.push(line);
        }
        lines
    }
}

struct Sheet {
    fonts: Fonts,
    style: Style,
    done: Vec<String>,
    svg: String,
    y: i32,
    reference: String,
}

impl Sheet {
    fn rect(&mut self, x: i32, y: i32, width: i32, height: i32, color: &str) {
        let _ = write!(
            self.svg,
            "<rect x='{x}' y='{y}' width='{width}' height='{height}' fill='{color}'/>"
        );
    }
    fn label(&mut self, x: i32, y: i32, size: i32, value: &str, bold: bool, color: &str) {
        self.print(x, y, size, value, bold, (color, "start"))
    }
    fn right(&mut self, x: i32, y: i32, size: i32, value: &str, bold: bool, color: &str) {
        self.print(x, y, size, value, bold, (color, "end"))
    }
    fn print(
        &mut self,
        x: i32,
        y: i32,
        size: i32,
        value: &str,
        bold: bool,
        (color, anchor): (&str, &str),
    ) {
        let weight = if bold { 700 } else { 400 };
        let _ = write!(
            self.svg,
            "<text x='{x}' y='{y}' font-size='{size}' font-weight='{weight}' fill='{color}' text-anchor='{anchor}'>{}</text>",
            escape(value)
        );
    }
    fn start(&mut self) {
        let first = self.svg.is_empty();
        if !first {
            self.done.push(std::mem::take(&mut self.svg));
        }
        self.svg="<svg xmlns='http://www.w3.org/2000/svg' xmlns:xlink='http://www.w3.org/1999/xlink' width='800' height='1132' font-family='Lato'><rect width='800' height='1132' fill='white'/>".into();
        self.y = 48;
        if !first {
            self.label(LEFT, 61, 14, &self.reference.clone(), true, INK);
            self.right(RIGHT, 61, 12, "CIĄG DALSZY", true, self.style.accent());
            self.rect(LEFT, 73, 704, 1, RULE);
            self.y = 90;
        }
    }
    fn reserve(&mut self, h: i32) {
        if self.y + h > BOTTOM {
            self.start()
        }
    }
    fn finish(mut self) -> Vec<String> {
        self.done.push(std::mem::take(&mut self.svg));
        let mut pages = std::mem::take(&mut self.done);
        let count = pages.len();
        let reference = std::mem::take(&mut self.reference);
        for (index, page) in pages.iter_mut().enumerate() {
            self.svg = std::mem::take(page);
            self.rect(LEFT, 1070, 704, 1, RULE);
            self.label(LEFT, 1093, 12, &reference, true, SOFT);
            self.right(
                RIGHT,
                1093,
                12,
                &format!("Strona {} / {count}", index + 1),
                true,
                SOFT,
            );
            self.svg.push_str("</svg>");
            *page = std::mem::take(&mut self.svg);
        }
        pages
    }
    fn header(&mut self, i: &Invoice) {
        let d = &i.data;
        let logo = i.logo.as_deref().filter(|data| {
            i.appearance.show_logo != Some(false)
                && (data.starts_with("data:image/png;base64,")
                    || data.starts_with("data:image/jpeg;base64,"))
                && data
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || ":;/+,=".contains(c))
        });
        let accent = self.style.accent();
        let (x, title, size) = match self.style {
            Style::Classic => {
                self.rect(LEFT, 42, 704, 2, accent);
                (LEFT, "FAKTURA", 27)
            }
            Style::Modern => {
                self.rect(LEFT, 43, 38, 5, accent);
                (LEFT, "Faktura", 34)
            }
            Style::Garage => {
                self.rect(LEFT, 42, 7, 67, "#ff6f00");
                self.rect(LEFT, 109, 7, 17, accent);
                (69, "FAKTURA", 30)
            }
        };
        self.label(
            x,
            82,
            size,
            title,
            true,
            if self.style == Style::Classic {
                accent
            } else {
                INK
            },
        );
        if let Some(data) = logo {
            let _ = write!(
                self.svg,
                "<image x='580' y='51' width='172' height='74' preserveAspectRatio='xMaxYMid meet' xlink:href='{data}'/>"
            );
        }
        self.y = 94;
        for line in self.fonts.wrap(
            &i.number,
            if logo.is_some() { 566 } else { RIGHT } - x,
            22,
            true,
        ) {
            self.reserve(28);
            self.label(x, self.y + 21, 22, &line, true, accent);
            self.y += 28;
        }
        self.y += 20;
        self.reserve(60);
        let place = self.fonts.wrap(&d.place, 250, 14, true);
        let height = 56 + 18 * place.len().saturating_sub(1).min(1) as i32;
        self.reserve(height);
        if self.style != Style::Modern {
            self.rect(LEFT, self.y, 704, height, self.style.tint());
        } else {
            self.rect(LEFT, self.y, 704, 1, RULE);
        }
        let pad = if self.style == Style::Modern { 0 } else { 12 };
        for (x, k, v) in [
            (48, "DATA WYSTAWIENIA", &d.issued),
            (253, "DATA SPRZEDAŻY", &d.sold),
        ] {
            self.label(x + pad, self.y + 20, 11, k, true, SOFT);
            self.label(x + pad, self.y + 41, 14, v, true, INK);
        }
        if !place.is_empty() {
            self.label(
                470 + pad,
                self.y + 20,
                11,
                "MIEJSCE WYSTAWIENIA",
                true,
                SOFT,
            );
        }
        self.y += 27;
        for line in &place {
            self.reserve(18);
            self.label(470 + pad, self.y + 14, 14, line, true, INK);
            self.y += 18;
        }
        if place.is_empty() {
            self.y += 18;
        }
        self.y += 33;
    }
    fn parties(&mut self, i: &Invoice) {
        let d = &i.data;
        let a = &i.appearance;
        let s = &i.seller;
        let b = &d.buyer;
        let mut seller = Vec::new();
        if a.show_address != Some(false) {
            seller.push(s.address.clone().unwrap_or_default());
            seller.push(
                [&s.postal_code, &s.city, &s.country]
                    .into_iter()
                    .filter_map(|f| f.as_deref())
                    .collect::<Vec<_>>()
                    .join(" "),
            );
        }
        for (show, value, prefix) in [
            (None, &s.tax_id, "NIP "),
            (None, &s.registration_id, "Nr rej. "),
            (a.show_email, &s.email, ""),
            (a.show_phone, &s.phone, ""),
            (a.show_website, &s.website, ""),
        ] {
            if let Some(v) = value
                .as_ref()
                .filter(|v| show != Some(false) && !v.trim().is_empty())
            {
                seller.push(format!("{prefix}{v}"));
            }
        }
        seller.push(format!("Status VAT   {}", d.vat_status));
        let mut buyer = vec![b.address.clone()];
        if !b.tax_id.is_empty() {
            buyer.push(format!("NIP {}", b.tax_id));
        }
        buyer.extend([b.email.clone(), b.phone.clone()]);
        let parts = [
            (s.name.as_deref().unwrap_or_default(), seller),
            (b.name.as_str(), buyer),
        ]
        .map(|(name, details)| {
            let mut lines = self
                .fonts
                .wrap(name, 333, 16, true)
                .into_iter()
                .map(|s| (s, true))
                .collect::<Vec<_>>();
            for v in details.iter().filter(|v| !v.trim().is_empty()) {
                lines.extend(
                    self.fonts
                        .wrap(v, 333, 14, false)
                        .into_iter()
                        .map(|s| (s, false)),
                );
            }
            lines
        });
        let height = parts[0].len().max(parts[1].len());
        for n in 0..height {
            if n == 0 || self.y + 21 > BOTTOM {
                self.reserve(48);
                for (x, label) in [(48, "SPRZEDAWCA"), (414, "NABYWCA")] {
                    self.label(x, self.y + 11, 11, label, true, self.style.accent());
                    if self.style == Style::Classic {
                        self.rect(x, self.y + 18, 338, 1, RULE);
                    }
                }
                self.y += 26;
            }
            for (col, x) in parts.iter().zip([48, 414]) {
                if let Some((line, bold)) = col.get(n) {
                    self.label(
                        x,
                        self.y + 15,
                        if *bold { 16 } else { 14 },
                        line,
                        *bold,
                        INK,
                    );
                }
            }
            self.y += 21;
        }
        self.y += 24;
    }
    fn heading(&mut self) {
        let dark = self.style != Style::Modern;
        let (bg, fg) = match self.style {
            Style::Classic => ("#203552", "white"),
            Style::Modern => ("#e7f5f2", "#13433f"),
            Style::Garage => ("#22232d", "white"),
        };
        self.rect(LEFT, self.y, 704, 34, bg);
        if self.style == Style::Garage {
            self.rect(LEFT, self.y, 5, 34, "#ff6f00");
        }
        self.label(60, self.y + 22, 12, "Nazwa pozycji", true, fg);
        for (x, label) in
            NUMBERS
                .into_iter()
                .zip(["Ilość", "Cena netto", "Netto", "Stawka", "VAT", "Brutto"])
        {
            self.right(x, self.y + 22, 12, label, true, fg)
        }
        if !dark {
            self.rect(LEFT, self.y + 33, 704, 1, self.style.accent());
        }
        self.y += 34;
    }
    fn item(
        &mut self,
        n: usize,
        l: &calculation::Line,
        r: &calculation::Calculated,
    ) -> Result<(), AppError> {
        let row = [
            format!("{} {}", l.quantity, l.unit),
            money(r.price_grosz),
            money(r.amounts.net),
            calculation::tax_label(&l.tax)?,
            money(r.amounts.vat),
            money(r.amounts.gross),
        ];
        let wide = row
            .iter()
            .zip([77, 78, 73, 46, 66, 80])
            .any(|(s, w)| self.fonts.width(s, 13, true) > w as f32);
        let width = if wide { 678 } else { 212 };
        let description_width = if self.style == Style::Classic {
            width
        } else {
            548
        };
        let mut lines = self
            .fonts
            .wrap(&format!("{n}. {}", l.name), width, 14, true)
            .into_iter()
            .map(|line| (line, true))
            .collect::<Vec<_>>();
        if calculation::discount_rate(&l.discount)? > 0 {
            lines.push((
                format!("Rabat {}%", l.discount.trim().trim_end_matches('%').trim()),
                false,
            ));
        }
        lines.extend(
            self.fonts
                .wrap(&l.description, description_width, 13, false)
                .into_iter()
                .map(|s| (s, false)),
        );
        let extra = if wide { 72 } else { 0 };
        let needed = 16 + 19 * lines.len().min(60) as i32 + extra;
        // Move whole rows to a fresh page where possible. Oversized descriptions
        // flow through repeated headings without orphaning an empty table.
        let chunk = if needed <= BOTTOM - 90 - 34 {
            needed
        } else {
            54
        };
        if n == 1 {
            self.reserve(chunk + 34);
            self.heading();
        } else if self.y + chunk > BOTTOM {
            self.start();
            self.heading();
        }
        self.y += 8;
        if !wide {
            for (x, value) in NUMBERS.into_iter().zip(&row) {
                self.right(x, self.y + 14, 13, value, x == 742, INK);
            }
        }
        for (idx, (line, bold)) in lines.iter().enumerate() {
            if self.y + 27 > BOTTOM {
                self.start();
                self.heading();
                self.label(
                    60,
                    self.y + 19,
                    12,
                    &format!("Pozycja {n}  ·  ciąg dalszy"),
                    true,
                    self.style.accent(),
                );
                self.y += 28;
            }
            if self.style == Style::Classic {
                for x in [48, 276, 364, 450, 531, 584, 658, 751] {
                    if !wide || x == 48 || x == 751 {
                        self.rect(
                            x,
                            self.y - if idx == 0 { 8 } else { 0 },
                            1,
                            19 + if idx == 0 { 8 } else { 0 }
                                + if idx + 1 == lines.len() { 8 } else { 0 },
                            RULE,
                        );
                    }
                }
            }
            self.label(
                60,
                self.y + 14,
                if *bold { 14 } else { 13 },
                line,
                *bold,
                if *bold { INK } else { SOFT },
            );
            self.y += 19;
        }
        if wide {
            let quantity = self.fonts.wrap(&row[0], 211, 13, true);
            for (idx, qty) in quantity.iter().enumerate() {
                if self.y + 43 > BOTTOM {
                    self.start();
                    self.heading();
                }
                if idx == 0 {
                    self.amount_row([("Ilość", qty), ("Cena netto", &row[1]), ("Stawka", &row[3])]);
                } else {
                    self.right(270, self.y + 16, 13, qty, true, INK);
                    self.y += 19;
                }
            }
            if self.y + 49 > BOTTOM {
                self.start();
                self.heading();
            }
            self.amount_row([("Netto", &row[2]), ("VAT", &row[4]), ("Brutto", &row[5])]);
        }
        self.y += 8;
        self.rect(LEFT, self.y, 704, 1, RULE);
        Ok(())
    }
    fn amount_row(&mut self, cells: [(&str, &str); 3]) {
        for ((key, value), x) in cells.into_iter().zip([270, 506, 742]) {
            self.right(x, self.y + 14, 11, key, true, SOFT);
            self.right(x, self.y + 31, 13, value, true, INK);
        }
        self.y += 36;
    }
    fn totals(
        &mut self,
        i: &Invoice,
        rates: std::collections::BTreeMap<String, calculation::Amounts>,
    ) {
        let count = rates.len();
        let needed = 22 + 26 + 25 * count.min(40) as i32 + 97;
        if needed <= BOTTOM - 90 {
            self.reserve(needed);
        }
        self.y += 22;
        for (n, (label, a)) in rates.into_iter().enumerate() {
            let keep = if n + 1 == count { 122 } else { 25 };
            if n == 0 || self.y + keep > BOTTOM {
                self.reserve(32 + keep);
                self.label(
                    LEFT,
                    self.y + 14,
                    13,
                    "Zestawienie VAT",
                    true,
                    self.style.accent(),
                );
                for (x, label) in [(357, "Netto"), (550, "VAT"), (742, "Brutto")] {
                    self.right(x, self.y + 14, 12, label, true, SOFT);
                }
                self.rect(LEFT, self.y + 23, 704, 1, RULE);
                self.y += 26;
            }
            self.label(60, self.y + 17, 13, &label, true, INK);
            self.amounts(&a, false);
            self.y += 25;
        }
        self.reserve(97);
        self.rect(LEFT, self.y, 704, 28, self.style.tint());
        self.label(60, self.y + 18, 13, "Razem", true, INK);
        self.amounts(&i.amounts, true);
        self.y += 39;
        let accent = self.style.accent();
        let fg = if self.style == Style::Garage {
            "white"
        } else {
            INK
        };
        if self.style == Style::Garage {
            self.rect(LEFT, self.y, 704, 50, "#22232d");
            self.rect(LEFT, self.y, 6, 50, "#ff6f00");
        } else {
            self.rect(LEFT, self.y + 49, 704, 2, accent);
        }
        let total = format!("{} {}", money(i.amounts.gross), i.data.currency);
        self.label(60, self.y + 31, 15, "Wartość brutto", true, fg);
        self.right(
            740,
            self.y + 34,
            25,
            &total,
            true,
            if self.style == Style::Modern {
                accent
            } else {
                fg
            },
        );
        self.y += 58;
    }
    fn amounts(&mut self, a: &calculation::Amounts, bold: bool) {
        for (x, v) in [(357, a.net), (550, a.vat), (742, a.gross)] {
            self.right(x, self.y + 17, 13, &money(v), bold, INK);
        }
    }
    fn section(&mut self, title: &str, lines: Vec<String>) {
        if lines.is_empty() {
            return;
        }
        self.reserve(35 + 20 * lines.len().min(4) as i32);
        self.y += 14;
        self.label(LEFT, self.y + 13, 12, title, true, self.style.accent());
        self.y += 21;
        for line in lines {
            self.reserve(20);
            self.label(LEFT, self.y + 15, 14, &line, false, INK);
            self.y += 20;
        }
    }
}

pub(super) fn pages(i: &Invoice) -> Result<Vec<String>, AppError> {
    let d = &i.data;
    let a = &i.appearance;
    let rates = calculation::by_tax(&d.lines, &i.rows)?;
    if calculation::sum(&i.rows)? != i.amounts || rates.is_empty() {
        return Err(invalid("Niespójne sumy dokumentu."));
    }
    let style = match a.template.as_deref().unwrap_or("classic") {
        "classic" => Style::Classic,
        "modern" => Style::Modern,
        "dzg" => Style::Garage,
        _ => return Err(invalid("Nieobsługiwany wariant dokumentu.")),
    };
    let fonts = Fonts::new()?;
    let mut reference = format!("Faktura   {}", i.number);
    if fonts.width(&reference, 14, true) > 543. {
        reference = fonts
            .wrap(&reference, 510, 14, true)
            .into_iter()
            .next()
            .unwrap_or_default()
            + "…";
    }
    let mut page = Sheet {
        fonts,
        style,
        reference,
        svg: String::new(),
        done: vec![],
        y: 0,
    };
    page.start();
    page.header(i);
    page.parties(i);
    for (idx, (line, row)) in d.lines.iter().zip(&i.rows).enumerate() {
        page.item(idx + 1, line, row)?;
    }
    let mut payment = format!(
        "Termin płatności   {}      •      Metoda   {}",
        d.due, d.method
    );
    if a.show_bank_account != Some(false)
        && let Some(account) = i.seller.bank_account.as_deref().filter(|v| !v.is_empty())
    {
        payment.push_str(&format!("\nRachunek   {account}"));
    }
    let sections = [
        ("PŁATNOŚĆ", payment.as_str()),
        ("UWAGI", d.notes.as_str()),
        ("DODATKOWE UWAGI", d.extra_notes.as_str()),
        (
            "INFORMACJE OD SPRZEDAWCY",
            a.footer.as_deref().unwrap_or_default(),
        ),
    ]
    .map(|(title, body)| (title, page.fonts.wrap(body.trim(), 704, 14, false)));
    // Keep short payment details and notes with the VAT summary. Large blocks
    // may still flow to the next sheet, leaving room for their opening lines.
    let tail: i32 = sections
        .iter()
        .filter(|(_, lines)| !lines.is_empty())
        .map(|(_, lines)| 35 + 20 * lines.len().min(20) as i32)
        .sum();
    let summary = 22 + 26 + 25 * rates.len().min(40) as i32 + 97;
    if tail <= 290 && summary + tail <= BOTTOM - 90 {
        page.reserve(summary + tail);
    }
    page.totals(i, rates);
    for (title, lines) in sections {
        page.section(title, lines);
    }
    Ok(page.finish())
}

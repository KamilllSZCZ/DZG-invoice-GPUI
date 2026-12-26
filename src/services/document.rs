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
mod layout;
mod legacy;

const REGULAR: &[u8] = include_bytes!("../../assets/fonts/Lato-Regular.ttf");
const BOLD: &[u8] = include_bytes!("../../assets/fonts/Lato-Bold.ttf");
pub const LATO_LICENSE: &str = include_str!("../../assets/fonts/OFL.txt");

#[derive(Clone, Copy, Debug)]
pub struct PrintOptions {
    pub dpi: u32,
    pub grayscale: bool,
}
impl Default for PrintOptions {
    fn default() -> Self {
        Self {
            dpi: 300,
            grayscale: false,
        }
    }
}

// Only parse the pages requested by the viewer, exporter or print spooler.
pub struct Document {
    pages: Vec<String>,
    options: usvg::Options<'static>,
    filename: String,
}

fn filename(number: &str) -> String {
    let mut name = String::new();
    for c in number.trim().chars().take(100) {
        if c.is_control() || r#"<>:"/\|?*"#.contains(c) {
            if !name.ends_with('-') {
                name.push('-');
            }
        } else {
            name.push(c);
        }
    }
    let stem = name.trim_matches([' ', '.', '-']);
    if stem.is_empty() {
        "Faktura.pdf".into()
    } else {
        format!("Faktura-{stem}.pdf")
    }
}

impl Document {
    pub fn new(invoice: &Invoice) -> Result<Self, AppError> {
        use crate::models::invoice::DocumentLayout;
        let mut options = usvg::Options::default();
        let pages = match invoice.layout {
            DocumentLayout::Legacy => {
                let fonts = std::path::PathBuf::from(
                    std::env::var_os("WINDIR").ok_or_else(|| invalid("Brak katalogu Windows."))?,
                )
                .join("Fonts");
                for file in ["consola.ttf", "consolab.ttf"] {
                    options
                        .fontdb_mut()
                        .load_font_file(fonts.join(file))
                        .map_err(|_| invalid("Starsza faktura wymaga czcionki Consolas."))?;
                }
                legacy::layout(invoice)?
            }
            DocumentLayout::A4V1 => {
                for font in [REGULAR, BOLD] {
                    options.fontdb_mut().load_font_data(font.to_vec());
                }
                layout::pages(invoice)?
            }
        };
        Ok(Self {
            pages,
            options,
            filename: filename(&invoice.number),
        })
    }

    pub fn filename(&self) -> &str {
        &self.filename
    }

    pub fn count(&self) -> usize {
        self.pages.len()
    }
    fn tree(&self, index: usize) -> Result<usvg::Tree, AppError> {
        let svg = self
            .pages
            .get(index)
            .ok_or_else(|| invalid("Brak strony."))?;
        usvg::Tree::from_str(svg, &self.options).map_err(|_| invalid("Błąd układu dokumentu."))
    }
    pub fn thumbnail(&self, index: usize) -> Result<Vec<u8>, AppError> {
        self.raster(index, 144, 204, false)
    }
    pub fn png(&self, index: usize, scale: u32) -> Result<Vec<u8>, AppError> {
        if !(1..=4).contains(&scale) {
            return Err(invalid("Nieobsługiwana skala podglądu."));
        }
        self.raster(index, 800 * scale, 1132 * scale, false)
    }
    pub fn print_png(&self, index: usize, options: PrintOptions) -> Result<Vec<u8>, AppError> {
        let dpi = options.dpi;
        if !matches!(dpi, 150 | 300) {
            return Err(invalid("Wybierz 150 lub 300 dpi."));
        }
        self.raster(
            index,
            (2100 * dpi + 127) / 254,
            (2970 * dpi + 127) / 254,
            options.grayscale,
        )
    }
    fn raster(
        &self,
        index: usize,
        width: u32,
        height: u32,
        grayscale: bool,
    ) -> Result<Vec<u8>, AppError> {
        let tree = self.tree(index)?;
        let mut pix =
            tiny_skia::Pixmap::new(width, height).ok_or_else(|| invalid("Brak pamięci."))?;
        resvg::render(
            &tree,
            tiny_skia::Transform::from_scale(width as f32 / 800., height as f32 / 1132.),
            &mut pix.as_mut(),
        );
        if grayscale {
            // Some print drivers ignore PageSettings.Color. Send neutral pixels directly.
            for pixel in pix.data_mut().as_chunks_mut::<4>().0 {
                let luminance =
                    77 * u32::from(pixel[0]) + 150 * u32::from(pixel[1]) + 29 * u32::from(pixel[2]);
                pixel[..3].fill(((luminance + 128) / 256) as u8);
            }
        }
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
        for (index, id) in ids.into_iter().enumerate() {
            let page = self.tree(index)?;
            let (chunk, x) = svg2pdf::to_chunk(&page, Default::default())
                .map_err(|_| invalid("Błąd konwersji PDF."))?;
            let mut map = HashMap::new();
            let chunk = chunk.renumber(|old| *map.entry(old).or_insert_with(|| alloc.bump()));
            let stream = alloc.bump();
            let name = Name(b"Invoice");
            let mut target = pdf.page(id);
            target
                .parent(tree)
                .media_box(Rect::new(0., 0., 595.276, 841.89))
                .contents(stream);
            let reference = map
                .get(&x)
                .ok_or_else(|| invalid("Brak zawartości strony PDF."))?;
            target.resources().x_objects().pair(name, *reference);
            target.finish();
            let mut content = Content::new();
            content
                .transform([595.276, 0., 0., 841.89, 0., 0.])
                .x_object(name);
            pdf.stream(stream, &content.finish());
            pdf.extend(&chunk);
        }
        Ok(pdf.finish())
    }
}

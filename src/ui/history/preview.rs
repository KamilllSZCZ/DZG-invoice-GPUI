use super::*;
use dualzone_garage_lib::services::document::PrintOptions;
use gpui_kit::component::{
    Disableable,
    scroll::{ScrollableElement, ScrollbarAxis},
};

const STRIP: usize = 4;
const MIN_ZOOM: u16 = 10;
const MAX_ZOOM: u16 = 200;
#[derive(Clone, Copy, PartialEq, Debug)]
enum Zoom {
    Page,
    Width,
    Percent(u16),
}
impl Zoom {
    fn scale(self, viewport: &ScrollHandle) -> f32 {
        let size = viewport.bounds().size;
        let width = f32::from(size.width) / 800.;
        let height = f32::from(size.height) / 1132.;
        match self {
            Self::Percent(n) => f32::from(n) / 100.,
            Self::Width => width,
            Self::Page => width.min(height),
        }
    }

    fn percent(self, viewport: &ScrollHandle) -> u16 {
        (self.scale(viewport) * 100.).round() as u16
    }
}

pub(super) struct Preview {
    document: Arc<Document>,
    index: usize,
    image: Arc<Image>,
    number: String,
    zoom: Zoom,
    strip: Vec<(usize, Arc<Image>)>,
}

fn png(bytes: Vec<u8>) -> Arc<Image> {
    Arc::new(Image::from_bytes(ImageFormat::Png, bytes))
}
impl Preview {
    fn render(
        doc: Arc<Document>,
        number: String,
        index: usize,
        strip: Vec<(usize, Arc<Image>)>,
    ) -> Result<Self, AppError> {
        let image = png(doc.png(index, 2)?);
        let start = index / STRIP * STRIP;
        let strip = if doc.count() > 1 && !strip.iter().any(|(i, _)| *i == index) {
            (start..(start + STRIP).min(doc.count()))
                .map(|i| Ok((i, png(doc.thumbnail(i)?))))
                .collect::<Result<Vec<_>, AppError>>()?
        } else {
            strip
        };
        Ok(Self {
            document: doc,
            index,
            image,
            number,
            zoom: Zoom::Page,
            strip,
        })
    }
    pub(super) fn new(i: &Invoice) -> Result<Self, AppError> {
        Self::render(Arc::new(Document::new(i)?), i.number.clone(), 0, vec![])
    }
    pub(super) fn export(document: &Document) -> Result<bool, AppError> {
        let Some(path) = rfd::FileDialog::new()
            .add_filter("PDF", &["pdf"])
            .set_file_name(document.filename())
            .save_file()
        else {
            return Ok(false);
        };
        if !path
            .extension()
            .is_some_and(|s| s.eq_ignore_ascii_case("pdf"))
        {
            return Err(AppError::new("pdf", "Wybierz nazwę z rozszerzeniem .pdf."));
        }
        let mut tmp = tempfile::NamedTempFile::new_in(
            path.parent()
                .ok_or_else(|| AppError::new("pdf", "Nieprawidłowa ścieżka."))?,
        )?;
        std::io::Write::write_all(&mut tmp, &document.pdf()?)?;
        tmp.persist(path).map_err(|e| e.error)?;
        Ok(true)
    }
}

impl Workspace {
    fn change_preview_page(&mut self, idx: usize, cx: &mut Context<Self>) {
        let Some(p) = self.history.preview.as_ref() else {
            return;
        };
        if idx == p.index || idx >= p.document.count() {
            return;
        }
        let (doc, number, strip) = (p.document.clone(), p.number.clone(), p.strip.clone());
        self.query(
            cx,
            move |_| Preview::render(doc, number, idx, strip),
            |v, mut next| {
                if let Some(p) = v.history.preview.as_mut()
                    && Arc::ptr_eq(&p.document, &next.document)
                {
                    next.zoom = p.zoom;
                    *p = next;
                    v.history.viewport.set_offset(Point::default());
                }
            },
        );
    }

    fn set_zoom(&mut self, zoom: Zoom, cx: &mut Context<Self>) {
        if let Some(p) = self.history.preview.as_mut() {
            p.zoom = zoom;
            self.history.viewport.set_offset(Point::default());
            cx.notify();
        }
    }

    fn output_preview(
        &mut self,
        print: Option<PrintOptions>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.form.page != Page::History {
            return;
        }
        let Some(doc) = self.history.preview.as_ref().map(|p| p.document.clone()) else {
            return;
        };
        self.operation(
            w,
            cx,
            move |_| match print {
                Some(options) => files::print_document(&doc, options),
                None => Preview::export(&doc),
            },
            move |v, done, _, _| {
                if done {
                    v.error = false;
                    v.notice = if print.is_some() {
                        "Przekazano do druku."
                    } else {
                        "Zapisano PDF."
                    }
                    .into();
                }
            },
        );
    }

    pub(super) fn preview_panel(
        &self,
        p: Stateful<Div>,
        preview: &Preview,
        cx: &Context<Self>,
    ) -> Stateful<Div> {
        let t = Theme::global(cx);
        let count = preview.document.count();
        let scroll = &self.history.viewport;
        let percent = preview.zoom.percent(scroll);
        let draft = self.form.page == Page::Invoice;
        let mut bar = div()
            .flex()
            .flex_none()
            .items_center()
            .gap_2()
            .child(
                button(
                    "back",
                    if draft { "Wróć do edycji" } else { "Faktury" },
                    false,
                )
                .small()
                .on_click(cx.listener(|v, _, _, cx| {
                    v.invalidate_query();
                    v.history.preview = None;
                    v.notice.clear();
                    cx.notify()
                })),
            )
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(preview.number.clone()),
            );
        if !draft {
            let view = cx.weak_entity();
            bar = bar
                .child(
                    button("pdf", "Zapisz PDF", true)
                        .small()
                        .on_click(cx.listener(|v, _, w, cx| v.output_preview(None, w, cx))),
                )
                .child(
                    button("print", "Drukuj", false)
                        .small()
                        .dropdown_caret(true)
                        .dropdown_menu_with_anchor(Anchor::TopRight, move |mut menu, _, _| {
                            for (label, dpi, grayscale) in [
                                ("Kolor • 300 dpi", 300, false),
                                ("Skala szarości • 300 dpi", 300, true),
                                ("Kolor • 150 dpi", 150, false),
                                ("Skala szarości • 150 dpi", 150, true),
                            ] {
                                let view = view.clone();
                                menu = menu.item(PopupMenuItem::new(label).on_click(
                                    move |_, w, cx| {
                                        let _ = view.update(cx, |v, cx| {
                                            v.output_preview(
                                                Some(PrintOptions { dpi, grayscale }),
                                                w,
                                                cx,
                                            )
                                        });
                                    },
                                ));
                            }
                            menu
                        }),
                );
        }

        let mut tools = div().flex().flex_none().flex_wrap().gap_2().items_center();
        let mut nav = div().flex().gap_1().items_center();
        for (glyph, hint, next) in [
            (
                Glyph::ChevronLeft,
                "Poprzednia strona",
                preview.index.checked_sub(1),
            ),
            (
                Glyph::ChevronRight,
                "Następna strona",
                (preview.index + 1 < count).then_some(preview.index + 1),
            ),
        ] {
            nav = nav.child(
                tool(hint, glyph, hint)
                    .small()
                    .disabled(next.is_none() || self.loading)
                    .on_click(cx.listener(move |v, _, _, cx| {
                        if let Some(idx) = next {
                            v.change_preview_page(idx, cx)
                        }
                    })),
            );
        }
        nav = nav.child(caption(t).child(format!("{} / {}", preview.index + 1, count)));
        if count > STRIP {
            for (label, idx) in [("Pierwsza", 0), ("Ostatnia", count - 1)] {
                nav = nav.child(
                    button(label, label, false)
                        .small()
                        .ghost()
                        .disabled(preview.index == idx || self.loading)
                        .on_click(cx.listener(move |v, _, _, cx| v.change_preview_page(idx, cx))),
                );
            }
        }
        tools = tools.child(nav);
        for (label, zoom) in [("Cała strona", Zoom::Page), ("Szerokość", Zoom::Width)] {
            tools = tools.child(
                tab(label, label, preview.zoom == zoom, t)
                    .on_click(cx.listener(move |v, _, _, cx| v.set_zoom(zoom, cx))),
            );
        }
        let mut scale = div().flex().items_center().gap_1();
        for (label, hint, more) in [("−", "Pomniejsz", false), ("+", "Powiększ", true)] {
            if more {
                scale = scale.child(
                    Button::new("actual")
                        .small()
                        .ghost()
                        .tab_stop(true)
                        .label(if let Zoom::Percent(z) = preview.zoom {
                            format!("{z}%")
                        } else {
                            "1:1".to_string()
                        })
                        .tooltip("Ustaw 100%")
                        .on_click(cx.listener(|v, _, _, cx| v.set_zoom(Zoom::Percent(100), cx))),
                );
            }
            scale = scale.child(
                button(hint, label, false)
                    .small()
                    .tooltip(hint)
                    .accessibility_label(hint)
                    .disabled(
                        matches!(preview.zoom, Zoom::Percent(_))
                            && if more {
                                percent >= MAX_ZOOM
                            } else {
                                percent <= MIN_ZOOM
                            },
                    )
                    .on_click(cx.listener(move |v, _, _, cx| {
                        let Some(p) = &v.history.preview else { return };
                        let old = p.zoom.percent(&v.history.viewport);
                        let next = if more {
                            old.saturating_add(10)
                        } else {
                            old.saturating_sub(10)
                        };
                        v.set_zoom(Zoom::Percent(next.clamp(MIN_ZOOM, MAX_ZOOM)), cx)
                    })),
            );
        }
        tools = tools.child(scale);
        if self.loading {
            tools = tools.child(caption(t).child("Wczytywanie…"));
        }
        let mut content = div().flex().flex_1().min_h_0().min_w_0().gap_3();
        if count > 1 {
            let mut strip = div()
                .id(("thumbnails", preview.index / STRIP))
                .w(px(92.))
                .flex_none()
                .flex()
                .flex_col()
                .gap_2()
                .items_center();
            for (idx, image) in &preview.strip {
                let idx = *idx;
                let active = idx == preview.index;
                strip = strip.child(
                    Button::new(("thumb", idx))
                        .tab_stop(true)
                        .ghost()
                        .aria_selected(active)
                        .accessibility_label(format!("Strona {}", idx + 1))
                        .w(px(84.))
                        .h(px(124.))
                        .flex_none()
                        .p_1()
                        .border_1()
                        .border_color(if active { t.ring } else { t.border })
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap_1()
                                .child(
                                    img(image.clone())
                                        .w(px(66.))
                                        .h(px(93.))
                                        .object_fit(ObjectFit::Contain),
                                )
                                .child(caption(t).child(format!("{}", idx + 1))),
                        )
                        .on_click(cx.listener(move |v, _, _, cx| v.change_preview_page(idx, cx))),
                );
            }
            content = content.child(
                strip
                    .overflow_y_scrollbar()
                    .id(("thumb-scroll", preview.index / STRIP)),
            );
        }
        // A percentage height inside a scrolling container resolves against
        // the intrinsic image in GPUI. Size the page from the visible viewport.
        let visible = scroll.bounds().size;
        let handle = scroll.clone();
        let factor = preview.zoom.scale(scroll);
        let width = px((800. * factor).floor().max(1.));
        let height = px((1132. * factor).floor().max(1.));
        let page = img(preview.image.clone())
            .object_fit(ObjectFit::Contain)
            .flex_none()
            .w(width)
            .h(height);
        let content = content.on_children_prepainted(move |_, w, _| {
            if handle.bounds().size != visible {
                w.request_animation_frame();
            }
        });
        let canvas = div()
            .id("preview-canvas")
            .flex_1()
            .min_w_0()
            .min_h_0()
            .h_full()
            .flex()
            .flex_col()
            .when(width <= visible.width, |canvas| canvas.items_center())
            .when(height <= visible.height, |canvas| canvas.justify_center())
            .overflow_scroll()
            .track_scroll(scroll)
            .child(page)
            .scrollbar(scroll, ScrollbarAxis::Both);
        p.gap_2()
            .child(bar)
            .child(tools)
            .child(content.child(canvas))
    }
}

#[cfg(test)]
pub(super) fn exercise(v: &mut Workspace, cx: &mut Context<Workspace>, step: usize) {
    let p = v.history.preview.as_ref().unwrap();
    let last = p.document.count() - 1;
    assert!(last >= STRIP);
    assert!(p.strip.iter().any(|(i, _)| *i == p.index));
    let bounds = v.history.viewport.bounds().size;
    assert!(
        bounds.width > px(0.) && bounds.height > px(0.),
        "{bounds:?}"
    );
    match step {
        5 => {
            assert_eq!(p.zoom, Zoom::Page);
            assert_eq!(p.index, 0);
            v.set_zoom(Zoom::Width, cx);
        }
        6 => {
            assert_eq!(p.zoom, Zoom::Width);
            let page = v.history.viewport.bounds_for_item(0).unwrap();
            assert!(
                (page.size.width - bounds.width).abs() <= px(1.),
                "{page:?} {bounds:?}"
            );
            v.change_preview_page(last, cx);
        }
        7 => {
            assert_eq!(p.zoom, Zoom::Width);
            assert_eq!(p.index, last);
            v.set_zoom(Zoom::Percent(150), cx);
        }
        8 => {
            assert_eq!(p.zoom, Zoom::Percent(150));
            v.change_preview_page(0, cx);
        }
        9 => {
            assert_eq!(p.zoom, Zoom::Percent(150));
            assert_eq!(p.index, 0);
            v.set_zoom(Zoom::Page, cx);
        }
        10 => {
            let visible = v.history.viewport.bounds();
            let page = v.history.viewport.bounds_for_item(0).unwrap();
            assert!(page.size.width > px(50.) && page.size.height > px(70.));
            assert!(
                page.left() >= visible.left() - px(1.)
                    && page.right() <= visible.right() + px(1.)
                    && page.top() >= visible.top() - px(1.)
                    && page.bottom() <= visible.bottom() + px(1.),
                "{page:?} {visible:?}"
            );
        }
        _ => unreachable!(),
    }
}

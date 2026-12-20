use super::*;
impl Workspace {
    fn shortcut(&self, label: &'static str, page: Page, cx: &Context<Self>) -> Stateful<Div> {
        button(("jump", page as usize), label, page == Page::Invoice).on_click(cx.listener(
            move |v, _, w, cx| {
                v.navigate(page, w, cx);
                cx.notify()
            },
        ))
    }
    pub(super) fn dashboard(&self, panel: Stateful<Div>, cx: &Context<Self>) -> Stateful<Div> {
        let name = self
            .saved
            .company
            .name
            .clone()
            .unwrap_or_else(|| "Uzupełnij dane firmy przed wystawieniem faktury".into());
        panel
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(name),
            )
            .child(self.preview.clone())
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(self.shortcut("Nowa faktura", Page::Invoice, cx))
                    .child(self.shortcut("Historia i szkice", Page::History, cx))
                    .child(self.shortcut("Dane firmy", Page::Company, cx)),
            )
            .child(div().mt_4().text_lg().child("Ostatnie dokumenty"))
    }
}

use super::*;
use gpui_kit::component::input::{InputEvent, InputState};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shortcut {
    New,
    Save,
    Print,
    Find,
    Commands,
    Settings,
    Cancel,
}

fn shortcut(key: &Keystroke) -> Option<Shortcut> {
    let m = &key.modifiers;
    if m.alt || m.shift || m.platform || m.function {
        return None;
    }
    match (m.control, key.key.as_str()) {
        (true, "n") => Some(Shortcut::New),
        (true, "s") => Some(Shortcut::Save),
        (true, "p") => Some(Shortcut::Print),
        (true, "f") => Some(Shortcut::Find),
        (true, "k") => Some(Shortcut::Commands),
        (true, "," | "comma") => Some(Shortcut::Settings),
        (false, "escape") => Some(Shortcut::Cancel),
        _ => None,
    }
}

fn destinations(text: &str) -> impl Iterator<Item = (Page, &'static str)> {
    let text = text.trim().to_lowercase();
    MENU.into_iter()
        .chain(crate::form::SETTINGS)
        .chain([
            (Page::CustomerEditor, "Dodaj kontrahenta"),
            (Page::ItemEditor, "Dodaj pozycję do katalogu"),
        ])
        .filter(move |(_, label)| label.to_lowercase().contains(&text))
}

impl Workspace {
    pub(super) fn install_shortcuts(w: &Window, cx: &mut Context<Self>) {
        let id = w.window_handle().window_id();
        let view = cx.weak_entity();
        cx.intercept_keystrokes(move |event, w, cx| {
            if w.window_handle().window_id() != id
                || matches!(event.input_preference, InputPreference::CharacterInput)
                || event
                    .context_stack
                    .iter()
                    .any(|context| context.contains("PopupMenu") || context.contains("Calendar"))
            {
                return;
            }
            let Some(action) = shortcut(&event.keystroke) else {
                return;
            };
            cx.stop_propagation();
            if w.has_active_dialog(cx) {
                if action == Shortcut::Cancel {
                    w.close_dialog(cx);
                }
                return;
            }
            let view = view.clone();
            w.defer(cx, move |w, cx| {
                let _ = view.update(cx, |v, cx| {
                    if v.dialog_open || w.has_active_dialog(cx) {
                        return;
                    }
                    v.handle_shortcut(action, w, cx);
                    cx.notify();
                });
            });
        })
        .detach();
    }

    fn handle_shortcut(&mut self, action: Shortcut, w: &mut Window, cx: &mut Context<Self>) {
        let page = self.form.page;
        if let Some(step) = self.preferences.setup {
            match action {
                Shortcut::Cancel if !self.notice.is_empty() => self.changed(cx),
                Shortcut::Cancel => self.setup_back(step, w, cx),
                Shortcut::Save if !page.fields().is_empty() => self.setup_next(step, w, cx),
                _ => (),
            }
            return;
        }
        match action {
            Shortcut::New => self.jump(Page::Invoice, w, cx),
            Shortcut::Settings => self.jump(Page::Company, w, cx),
            Shortcut::Commands => self.commands(w, cx),
            Shortcut::Save if page == Page::Invoice => self.submit_invoice(false, w, cx),
            Shortcut::Save if !page.fields().is_empty() => self.save_form(w, cx),
            Shortcut::Save => {}
            Shortcut::Print if page == Page::History && self.history.previewing() => {
                self.output_preview(Some(Default::default()), w, cx);
            }
            Shortcut::Print => {
                self.notice =
                    "Aby wydrukować fakturę, otwórz podgląd wystawionego dokumentu.".into();
                self.error = false;
            }
            Shortcut::Find
                if page.directory().is_some() || matches!(page, Page::History | Page::Drafts) =>
            {
                self.focus_search(w, cx)
            }
            Shortcut::Find => self.confirm_discard(w, cx, |v, w, cx| {
                v.navigate(Page::History, w, cx);
                v.focus_search(w, cx);
            }),
            Shortcut::Cancel if self.history.previewing() => self.close_preview(),
            Shortcut::Cancel if page.directory().is_some() && self.close_details() => {}
            Shortcut::Cancel if !self.notice.is_empty() => {
                self.notice.clear();
                self.error = false;
            }
            Shortcut::Cancel if page == Page::Invoice => self.jump(Page::Home, w, cx),
            Shortcut::Cancel if !page.fields().is_empty() => {
                self.confirm_discard(w, cx, move |v, w, cx| v.navigate(page.parent(), w, cx))
            }
            Shortcut::Cancel => w.blur(cx),
        }
    }

    fn focus_search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let field = if self.form.page.directory().is_some() {
            self.close_details();
            &self.list.query
        } else {
            self.close_preview();
            &self.history.filters[0]
        };
        self.page_scroll.set_offset(Point::default());
        field.update(cx, |s, cx| {
            s.focus(w, cx);
            s.select_all(w, cx);
        });
    }

    pub(super) fn commands(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.dialog_open || w.has_active_dialog(cx) {
            return;
        }
        let search = cx.new(|cx| InputState::new(w, cx).placeholder("Wpisz nazwę funkcji…"));
        cx.subscribe_in(&search, w, |v, field, event, w, cx| {
            if !w.has_active_dialog(cx) {
                return;
            }
            match event {
                InputEvent::Change => w.refresh(),
                InputEvent::PressEnter { .. } => {
                    let query = field.read(cx).value();
                    if let Some((dest, _)) = destinations(&query).next() {
                        w.close_dialog(cx);
                        v.jump(dest, w, cx);
                    }
                }
                _ => (),
            }
        })
        .detach();
        let view = cx.weak_entity();
        let focus = search.clone();
        w.open_dialog(cx, move |dialog, w, cx| {
            let t = Theme::global(cx);
            let mut list = div()
                .id("function-list")
                .overflow_y_scroll()
                .max_h(w.viewport_size().height * 0.42)
                .flex()
                .flex_col()
                .gap_1();
            let query = search.read(cx).value();
            let mut empty = true;
            for (i, (dest, label)) in destinations(&query).enumerate() {
                empty = false;
                let view = view.clone();
                list = list.child(
                    button(("command", i), label, false)
                        .ghost()
                        .justify_start()
                        .flex_none()
                        .when(i == 0, |b| b.bg(t.secondary))
                        .on_click(move |_, w, cx| {
                            if !w.has_active_dialog(cx) {
                                return;
                            }
                            w.close_dialog(cx);
                            let _ = view.update(cx, |v, cx| v.jump(dest, w, cx));
                        }),
                );
            }
            if empty {
                list = list.child(caption(t).child("Brak pasujących funkcji."));
            }
            dialog
                // The input handles Enter after GPUI dispatches the dialog's Confirm action.
                .on_ok(|_, _, _| false)
                .title(heading().child("Szukaj funkcji"))
                .w(px(480.))
                .child(search_input(&search, "Szukaj funkcji", t))
                .child(list)
                .child(
                    caption(t)
                        .child("Enter otwiera pierwszy wynik. Tab zmienia wybór. Esc zamyka okno."),
                )
        });
        w.on_next_frame(move |w, cx| {
            if w.has_active_dialog(cx) {
                focus.update(cx, |s, cx| s.focus(w, cx));
            }
        });
    }
}

#[cfg(test)]
pub(super) fn exercise(view: &Entity<Workspace>, w: &mut Window, cx: &mut App, step: usize) {
    let v = view.read(cx);
    let press = |key: &'static str, w: &mut Window, cx: &mut App| {
        w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
    };
    match step {
        15 => press("ctrl-f", w, cx),
        16 => {
            assert_eq!(v.form.page, Page::History);
            let search = v.history.filters[0].clone();
            assert!(search.read(cx).focus_handle(cx).is_focused(w));
            press("a", w, cx);
            assert_eq!(search.read(cx).value().as_ref(), "a");
            press("ctrl-z", w, cx);
            assert!(search.read(cx).value().is_empty());
            press("ctrl-y", w, cx);
            assert_eq!(search.read(cx).value().as_ref(), "a");
            search.update(cx, |field, cx| field.set_value("ŁÓDŹ", w, cx));
            if std::env::var_os("DZ_TEST_CLIPBOARD").is_some() {
                let previous = cx
                    .read_from_clipboard()
                    .unwrap_or_else(|| ClipboardItem::new_string(String::new()));
                press("ctrl-a", w, cx);
                press("ctrl-c", w, cx);
                let copied = cx
                    .read_from_clipboard()
                    .and_then(|item| item.text())
                    .is_some_and(|s| s == "ŁÓDŹ");
                press("ctrl-x", w, cx);
                let cut = search.read(cx).value().is_empty();
                press("ctrl-v", w, cx);
                cx.write_to_clipboard(previous);
                assert!(copied && cut);
                assert_eq!(search.read(cx).value().as_ref(), "ŁÓDŹ");
                eprintln!("Clipboard: copy, cut and paste passed");
            }
            press("enter", w, cx);
        }
        17 => {
            assert_eq!(v.preferences.invoices.query, "ŁÓDŹ");
            press("ctrl-k", w, cx);
        }
        18 => {
            assert!(w.has_active_dialog(cx));
            press("ctrl-n", w, cx);
        }
        19 => {
            assert_eq!(v.form.page, Page::History);
            assert!(w.has_active_dialog(cx));
            press("escape", w, cx);
        }
        20 => {
            assert_eq!(v.history.filters[0].read(cx).value().as_ref(), "ŁÓDŹ");
            assert!(!w.has_active_dialog(cx));
            press("ctrl-k", w, cx);
        }
        21 => assert!(w.has_active_dialog(cx)),
        22 => {
            for key in ["p", "o", "m", "o", "c", "enter"] {
                press(key, w, cx);
            }
        }
        23 => {
            assert_eq!(v.form.page, Page::Help);
            v.page_scroll.set_offset(point(px(0.), px(-35.)));
        }
        24 => {
            assert!(v.page_scroll.offset().y < px(0.));
            press("ctrl-,", w, cx);
        }
        25 => {
            assert_eq!(v.form.page, Page::Company);
            view.update(cx, |v, cx| v.navigate(Page::Help, w, cx));
        }
        26 => {
            assert!(v.page_scroll.offset().y < px(0.));
            press("ctrl-f", w, cx);
        }
        27 => {
            assert_eq!(v.history.filters[0].read(cx).value().as_ref(), "ŁÓDŹ");
            press("ctrl-p", w, cx);
        }
        28 => {
            assert!(v.notice.contains("podgląd"));
            press("ctrl-n", w, cx);
        }
        29 => {
            assert_eq!(v.form.page, Page::Invoice);
            press("ctrl-s", w, cx);
        }
        30 => {
            assert!(v.editor.as_ref().unwrap().id.is_some());
            assert!(v.can_leave(cx));
            assert_eq!(v.notice, "Zapisano szkic.");
            view.update(cx, |v, cx| v.navigate(Page::Drafts, w, cx));
        }
        31 => {
            assert!(v.history.filters[0].read(cx).value().is_empty());
            assert_eq!(v.preferences.invoices.query, "ŁÓDŹ");
        }
        _ => unreachable!(),
    }
}

#[cfg(test)]
mod tests {
    use super::{Keystroke, Page, Shortcut, destinations, shortcut};

    #[test]
    fn application_shortcuts_leave_text_editing_and_altgr_to_the_field() {
        for key in [
            "ctrl-c",
            "ctrl-v",
            "ctrl-z",
            "ctrl-x",
            "ctrl-y",
            "ctrl-alt-n",
            "ctrl-shift-s",
            "shift-tab",
            "tab",
            "n",
        ] {
            assert_eq!(shortcut(&Keystroke::parse(key).unwrap()), None, "{key}");
        }
        assert_eq!(
            shortcut(&Keystroke::parse("ctrl-,").unwrap()),
            Some(Shortcut::Settings)
        );
        assert_eq!(
            destinations("  WYGLĄD  ").next().unwrap().0,
            Page::Appearance
        );
        assert!(destinations("xyzq").next().is_none());
    }
}

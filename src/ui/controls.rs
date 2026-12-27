use super::*;
use gpui_kit::component::{
    Disableable, Sizable,
    input::{IndentInline, Input, InputState, OutdentInline, Textarea, TextareaState},
    menu::{DropdownMenu, PopupMenuItem},
    popover::Popover,
};
use jiff::civil::Date;

pub(super) fn button(id: impl Into<ElementId>, label: &'static str, primary: bool) -> Button {
    Button::new(id)
        .label(label)
        .tab_stop(true)
        .when(primary, |b| b.primary())
}
pub(super) fn destructive(id: impl Into<ElementId>, label: &'static str) -> Button {
    button(id, label, false).danger()
}
pub(super) fn tool(id: impl Into<ElementId>, glyph: Glyph, hint: &'static str) -> Button {
    Button::new(id)
        .ghost()
        .icon(glyph)
        .tooltip(hint)
        .accessibility_label(hint)
        .tab_stop(true)
}
/// Method presets are optional. Terms update either the setting in days or
/// the actual deadline for the current issue date.
pub(crate) fn payment_menu(
    target: &Entity<InputState>,
    terms: bool,
    issued: Option<&Entity<InputState>>,
    cx: &Context<Workspace>,
) -> AnyElement {
    let field = target.clone();
    let issue_date = issued.cloned();
    let view = cx.weak_entity();
    let (id, label) = if terms {
        ("terms", "Termin")
    } else {
        ("methods", "Metoda")
    };
    button(id, label, false)
        .small()
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _, _| {
            let options = if terms {
                [
                    ("W dniu wystawienia", "0"),
                    ("7 dni", "7"),
                    ("14 dni", "14"),
                    ("30 dni", "30"),
                ]
            } else {
                [
                    ("Przelew", "Przelew"),
                    ("Gotówka", "Gotówka"),
                    ("Karta", "Karta"),
                    ("BLIK", "BLIK"),
                ]
            };
            for (caption, value) in options {
                let field = field.clone();
                let issue_date = issue_date.clone();
                let view = view.clone();
                menu = menu.item(PopupMenuItem::new(caption).on_click(move |_, w, cx| {
                    let _ = view.update(cx, |v, cx| {
                        if v.dialog_open {
                            return;
                        }
                        let new_value = if let Some(date) = &issue_date {
                            let due = value.parse().ok().and_then(|days| {
                                dualzone_garage_lib::models::invoice::payment_due(
                                    &date.read(cx).value(),
                                    days,
                                )
                            });
                            let Some(due) = due else {
                                return v.fail(
                                    AppError::new(
                                        "invoice",
                                        "Sprawdź datę wystawienia i zakres terminu płatności.",
                                    ),
                                    cx,
                                );
                            };
                            due
                        } else {
                            value.to_string()
                        };
                        field.update(cx, |state, cx| state.set_value(new_value, w, cx));
                        v.changed(cx);
                    });
                }));
            }
            menu
        })
        .into_any_element()
}
pub(crate) fn notes_field(field: &Entity<TextareaState>, label: &'static str) -> Div {
    // In a form Tab and Shift+Tab move focus instead of indenting the document.
    div()
        .w_full()
        .capture_action(|_: &IndentInline, w, cx| {
            cx.stop_propagation();
            w.focus_next(cx);
        })
        .capture_action(|_: &OutdentInline, w, cx| {
            cx.stop_propagation();
            w.focus_prev(cx);
        })
        .child(Textarea::new(field).aria_label(label))
}
pub(super) fn search_input(field: &Entity<InputState>, label: &'static str, t: &Theme) -> Input {
    Input::new(field)
        .aria_label(label)
        .prefix(icon(Glyph::Search, 16., t.muted_foreground))
        .cleanable(true)
}

#[derive(Clone, Copy)]
pub(crate) enum Numeric {
    Price,
    Quantity,
    Days,
    Counter,
}
impl Numeric {
    fn valid(self, value: &str) -> bool {
        use dualzone_garage_lib::services::{calculation, directories};
        match self {
            Self::Price => directories::price(value).is_ok(),
            Self::Quantity => calculation::quantity(value).is_ok(),
            Self::Days => value.parse::<u32>().is_ok_and(|v| v <= 3650),
            Self::Counter => value.parse::<u64>().is_ok_and(|v| v > 0),
        }
    }
    fn hint(self) -> &'static str {
        match self {
            Self::Price => "Podaj cenę z najwyżej dwoma miejscami po przecinku.",
            Self::Quantity => "Podaj dodatnią ilość z najwyżej trzema miejscami po przecinku.",
            Self::Days => "Podaj liczbę dni od 0 do 3650.",
            Self::Counter => "Podaj dodatnią liczbę całkowitą.",
        }
    }
}
// Keep the exact decimal string even during editing, including trailing zeros.
pub(crate) fn text_input(
    field: &Entity<InputState>,
    label: &'static str,
    kind: Option<Numeric>,
    cx: &App,
) -> Input {
    let raw = field.read(cx).value();
    let error = kind
        .filter(|k| !raw.is_empty() && !k.valid(&raw))
        .map(Numeric::hint);
    checked_input(field, label, error, cx)
}
fn checked_input(
    field: &Entity<InputState>,
    label: &'static str,
    error: Option<&'static str>,
    cx: &App,
) -> Input {
    let mut input = Input::new(field).aria_label(label);
    if let Some(message) = error {
        let color = Theme::global(cx).danger_foreground;
        input = input.border_1().border_color(color).suffix(
            div()
                .id(("invalid", field.entity_id()))
                .child(icon(Glyph::CircleAlert, 16., color))
                .tooltip(move |w, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(message).build(w, cx)
                }),
        );
    }
    input
}

pub(super) fn select(
    page: Page,
    index: usize,
    key: &'static str,
    current: String,
    cx: &Context<Workspace>,
) -> AnyElement {
    let options = choices(key);
    let label = options
        .iter()
        .find(|(value, _)| *value == current)
        .map(|(_, label)| *label)
        .unwrap_or(if key == "template" && current.is_empty() {
            "Classic"
        } else {
            "Wybierz…"
        });
    let view = cx.weak_entity();
    button(("option", index), label, false)
        .dropdown_caret(true)
        .dropdown_menu(move |mut menu, _, _| {
            for &(value, caption) in options {
                let view = view.clone();
                menu = menu.item(
                    PopupMenuItem::new(caption)
                        .checked(current == value)
                        .on_click(move |_, _, cx| {
                            let _ = view.update(cx, |v, cx| {
                                if v.form.page == page && !v.dialog_open {
                                    v.form.choose(index, value);
                                    v.changed(cx);
                                }
                            });
                        }),
                );
            }
            menu
        })
        .into_any_element()
}
pub(super) fn tab(
    id: impl Into<ElementId>,
    label: &'static str,
    selected: bool,
    t: &Theme,
) -> Button {
    button(id, label, false)
        .small()
        .ghost()
        .aria_selected(selected)
        .when(selected, |b| {
            b.bg(t.table)
                .text_color(t.ring)
                .border_1()
                .border_color(t.border)
        })
}
pub(super) fn tabs(t: &Theme) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .p_1()
        .gap_1()
        .bg(t.muted)
        .rounded(px(RADIUS + 2.))
}

const MONTHS: [&str; 12] = [
    "Styczeń",
    "Luty",
    "Marzec",
    "Kwiecień",
    "Maj",
    "Czerwiec",
    "Lipiec",
    "Sierpień",
    "Wrzesień",
    "Październik",
    "Listopad",
    "Grudzień",
];
fn calendar_day(first: Date, cell: i8) -> Option<Date> {
    let day = cell - first.weekday().to_monday_zero_offset() + 1;
    Date::new(first.year(), first.month(), day).ok()
}
pub(super) fn date_picker(field: &Entity<InputState>, label: &'static str, cx: &App) -> Div {
    let raw = field.read(cx).value();
    let selected = raw.parse::<Date>().ok();
    let invalid =
        (!raw.is_empty() && selected.is_none()).then_some("Wpisz datę w formacie RRRR-MM-DD.");
    let input = checked_input(field, label, invalid, cx);
    let field = field.clone();
    let picker = Popover::new(("date", field.entity_id()))
        .anchor(Anchor::TopRight)
        .trigger(tool(
            ("pick-date", field.entity_id()),
            Glyph::CalendarDays,
            "Wybierz datę",
        ))
        .content(move |_, w, cx| {
            let today = jiff::Zoned::now().date();
            let month = w.use_keyed_state(("month", field.entity_id()), cx, |_, _| {
                selected.unwrap_or(today).first_of_month()
            });
            let first = *month.read(cx);
            let arrow = |delta: i64, glyph, hint| {
                let month = month.clone();
                let next = first.checked_add(jiff::Span::new().months(delta)).ok();
                tool(hint, glyph, hint)
                    .small()
                    .disabled(next.is_none())
                    .on_click(cx.listener(move |_, _, w, cx| {
                        if let Some(next) = next {
                            month.update(cx, |m, _| *m = next);
                            w.refresh();
                        }
                    }))
            };
            let t = Theme::global(cx);
            let mut grid = div()
                .key_context("Calendar")
                .flex()
                .flex_col()
                .gap_1()
                .w(px(252.))
                .text_color(t.foreground)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(arrow(-1, Glyph::ChevronLeft, "Poprzedni miesiąc"))
                        .child(div().font_weight(FontWeight::SEMIBOLD).child(format!(
                            "{} {}",
                            MONTHS[(first.month() - 1) as usize],
                            first.year()
                        )))
                        .child(arrow(1, Glyph::ChevronRight, "Następny miesiąc")),
                )
                .child(
                    caption(t).flex().children(
                        ["Pn", "Wt", "Śr", "Cz", "Pt", "So", "Nd"]
                            .map(|day| div().w(px(36.)).text_center().child(day)),
                    ),
                );
            for week in 0..6 {
                let mut row = div().flex();
                for i in 0..7 {
                    let mut cell = div().w(px(36.)).flex().justify_center();
                    if let Some(date) = calendar_day(first, week * 7 + i) {
                        let input = field.clone();
                        let day = Button::new(("day", date.day() as usize))
                            .small()
                            .w(px(34.))
                            .px_0()
                            .label(date.day().to_string())
                            .accessibility_label(date.to_string())
                            .tab_stop(true);
                        let day = if Some(date) == selected {
                            day.primary()
                        } else if date == today {
                            day.outline()
                        } else {
                            day.ghost()
                        };
                        cell = cell.child(day.on_click(cx.listener(move |popover, _, w, cx| {
                            input.update(cx, |s, cx| s.set_value(date.to_string(), w, cx));
                            popover.dismiss(w, cx);
                            w.refresh();
                        })));
                    }
                    row = row.child(cell);
                }
                grid = grid.child(row);
            }
            grid
        });
    div()
        .flex()
        .items_center()
        .gap_1()
        .child(div().flex_1().min_w_0().child(input))
        .child(picker)
}

pub(super) const PAGE_SIZE: usize = 10;
pub(super) fn page_rows<T>(
    rows: impl Iterator<Item = T>,
    page: usize,
) -> impl Iterator<Item = (usize, T)> {
    rows.enumerate()
        .skip(page.saturating_mul(PAGE_SIZE))
        .take(PAGE_SIZE)
}

pub(super) fn pagination(
    count: usize,
    page: usize,
    change: impl Fn(&mut Workspace, usize, &mut Context<Workspace>) + Copy + 'static,
    cx: &Context<Workspace>,
) -> Div {
    let pages = count.div_ceil(PAGE_SIZE);
    let mut bar = div()
        .flex()
        .flex_none()
        .items_center()
        .justify_end()
        .gap_2();
    if pages <= 1 {
        return bar;
    }
    bar = bar.child(
        caption(Theme::global(cx))
            .child(format!("Strona {} z {pages}  ·  Wyniki: {count}", page + 1)),
    );
    for (glyph, hint, next) in [
        (Glyph::ChevronLeft, "Poprzednia strona", page.checked_sub(1)),
        (
            Glyph::ChevronRight,
            "Następna strona",
            (page + 1 < pages).then_some(page + 1),
        ),
    ] {
        bar = bar.child(
            tool(hint, glyph, hint)
                .disabled(next.is_none())
                .on_click(cx.listener(move |v, _, _, cx| {
                    if let Some(next) = next {
                        change(v, next, cx);
                        cx.notify()
                    }
                })),
        );
    }
    bar
}

#[cfg(test)]
mod tests {
    use super::{Date, Numeric, PAGE_SIZE, calendar_day, page_rows};
    #[test]
    fn page_boundaries_preserve_indices_after_filtering() {
        let filtered = || (0..43).filter(|n| n % 2 == 0);
        let first = page_rows(filtered(), 0).collect::<Vec<_>>();
        assert_eq!(first.len(), PAGE_SIZE);
        assert_eq!(first.last(), Some(&(9, 18)));
        assert_eq!(page_rows(filtered(), 1).next(), Some((10, 20)));
        assert_eq!(
            page_rows(filtered(), 2).collect::<Vec<_>>(),
            [(20, 40), (21, 42)]
        );
        assert_eq!(page_rows(filtered(), 3).next(), None);
        assert_eq!(page_rows(0..PAGE_SIZE, 1).next(), None);
    }
    #[test]
    fn calendar_starts_on_monday_and_handles_leap_days() {
        let feb = Date::new(2028, 2, 1).unwrap();
        assert_eq!(calendar_day(feb, 0), None);
        assert_eq!(calendar_day(feb, 1), Some(feb));
        assert_eq!(calendar_day(feb, 29), Some(feb.last_of_month()));
        assert_eq!(calendar_day(feb, 30), None);
        for month in 1..=12 {
            let d = Date::new(2027, month, 1).unwrap();
            assert_eq!(
                (0..42).filter_map(|i| calendar_day(d, i)).count(),
                d.days_in_month() as usize
            );
        }
    }
    #[test]
    fn decimal_inputs_follow_invoice_rules() {
        assert!(Numeric::Price.valid("1,20"));
        assert!(!Numeric::Price.valid("1,201"));
        assert!(Numeric::Quantity.valid("0.001"));
        assert!(!Numeric::Quantity.valid("0"));
        assert!(!Numeric::Counter.valid("0"));
        assert!(!Numeric::Days.valid("3651"));
    }
}

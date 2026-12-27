use dualzone_garage_lib::{
    db::DatabaseState,
    errors::AppError,
    models::settings::*,
    services::{numbering, settings},
};
use gpui_kit::{
    component::input::{InputState, TextareaState},
    *,
};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Page {
    Home,
    Invoice,
    History,
    Drafts,
    Help,
    About,
    Customers,
    Catalog,
    CustomerEditor,
    ItemEditor,
    Company,
    Defaults,
    Series,
    Appearance,
    Preferences,
    Backup,
}
use Page::*;
use dualzone_garage_lib::services::directories::{self, Directory, Entry};
pub const MENU: [(Page, &str); 10] = [
    (Home, "Pulpit"),
    (Invoice, "Nowa faktura"),
    (History, "Faktury"),
    (Drafts, "Wersje robocze"),
    (Customers, "Kontrahenci"),
    (Catalog, "Usługi i produkty"),
    (Backup, "Kopie zapasowe"),
    (Company, "Ustawienia"),
    (Help, "Pomoc"),
    (About, "O aplikacji"),
];
pub const SETTINGS: [(Page, &str); 5] = [
    (Company, "Dane firmy"),
    (Defaults, "Domyślne wartości"),
    (Series, "Numeracja"),
    (Appearance, "Wygląd dokumentów"),
    (Preferences, "Personalizacja"),
];
impl Page {
    pub fn settings(self) -> bool {
        SETTINGS.iter().any(|(page, _)| *page == self)
    }
    pub fn parent(self) -> Page {
        match self {
            CustomerEditor => Customers,
            ItemEditor => Catalog,
            p => p,
        }
    }
    pub fn directory(self) -> Option<Directory> {
        match self {
            Customers => Some(Directory::Customers),
            Catalog => Some(Directory::Catalog),
            _ => None,
        }
    }
    pub fn fields(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Customers | Catalog => &[],
            CustomerEditor => &[
                ("name", "Nazwa lub imię i nazwisko"),
                ("address", "Adres"),
                ("tax_id", "NIP"),
                ("email", "E-mail"),
                ("phone", "Telefon"),
            ],
            ItemEditor => &[
                ("name", "Nazwa"),
                ("kind", "Rodzaj"),
                ("unit", "Jednostka"),
                ("price", "Cena netto za jednostkę"),
                ("tax_label", "Oznaczenie podatku"),
            ],
            Company => &[
                ("name", "Nazwa firmy"),
                ("address", "Adres"),
                ("postal_code", "Kod pocztowy"),
                ("city", "Miejscowość"),
                ("country", "Kraj"),
                ("tax_id", "NIP"),
                ("registration_id", "Numer rejestrowy"),
                ("email", "E-mail"),
                ("phone", "Telefon"),
                ("bank_account", "Rachunek bankowy"),
                ("website", "Strona internetowa"),
            ],
            Defaults => &[
                ("currency", "Waluta"),
                ("payment_term_days", "Termin płatności (dni)"),
                ("payment_method", "Metoda płatności"),
                ("issue_place", "Miejsce wystawienia"),
                ("notes", "Uwagi"),
            ],
            Series => &[
                ("prefix", "Prefiks"),
                ("format", "Wzór numeru"),
                ("next_counter", "Następny licznik"),
                ("reset_policy", "Reset licznika"),
            ],
            Appearance => &[
                ("template", "Szablon"),
                ("show_logo", "Logo"),
                ("show_address", "Adres"),
                ("show_email", "E-mail"),
                ("show_phone", "Telefon"),
                ("show_website", "Strona internetowa"),
                ("show_bank_account", "Rachunek bankowy"),
                ("footer", "Stopka"),
            ],
            Preferences => &[("theme", "Motyw"), ("density", "Odstępy")],
            Home | Invoice | History | Drafts | Help | About | Backup => &[],
        }
    }
}

pub fn choices(key: &str) -> &'static [(&'static str, &'static str)] {
    match key {
        "kind" => &[("service", "Usługa"), ("product", "Produkt")],
        "reset_policy" => &[
            ("yearly", "Co rok"),
            ("monthly", "Co miesiąc"),
            ("never", "Nigdy"),
        ],
        "template" => &[
            ("classic", "Classic"),
            ("modern", "Modern"),
            ("dzg", "Dual Zone Garage"),
        ],
        "theme" => &[
            ("dark", "Ciemny"),
            ("light", "Jasny"),
            ("system", "Systemowy"),
        ],
        "density" => &[("comfortable", "Komfortowe"), ("compact", "Kompaktowe")],
        k if k.starts_with("show_") => &[("true", "Pokaż"), ("false", "Ukryj")],
        _ => &[],
    }
}

use serde_json::Value;
fn initial(page: Page, s: &AppSettings) -> Value {
    match page {
        Company => serde_json::to_value(&s.company),
        Defaults => serde_json::to_value(&s.document_defaults),
        Appearance => serde_json::to_value(&s.appearance),
        Series => serde_json::to_value(
            s.numbering
                .iter()
                .find(|n| n.document_type == DocumentTypeKey::invoice())
                .cloned()
                .unwrap_or_else(numbering::default_series),
        ),
        Preferences => serde_json::to_value(&s.preferences),
        Home | Invoice | History | Drafts | Help | About | Backup | Customers | Catalog => {
            Ok(Value::Null)
        }
        CustomerEditor | ItemEditor => Ok(Value::Object(
            page.fields()
                .iter()
                .map(|&(key, _)| (key.to_owned(), Value::from("")))
                .collect(),
        )),
    }
    .unwrap_or_default()
}

fn parse(key: &str, raw: &str) -> Result<Value, AppError> {
    let invalid = || {
        AppError::new(
            "validation_error",
            if key == "next_counter" {
                "Podaj dodatni licznik."
            } else {
                "Podaj termin płatności od 0 do 3650 dni."
            },
        )
    };
    Ok(match key {
        "prefix" | "format" => raw.into(),
        "next_counter" => raw.parse::<u64>().map_err(|_| invalid())?.into(),
        _ if raw.is_empty() => Value::Null,
        "payment_term_days" => raw.parse::<u32>().map_err(|_| invalid())?.into(),
        "currency" => raw.to_ascii_uppercase().into(),
        k if k.starts_with("show_") => Value::Bool(raw == "true"),
        _ => raw.into(),
    })
}

enum Control {
    Line(Entity<InputState>),
    Multi(Entity<TextareaState>),
    Choice(String),
}
pub struct Form {
    pub page: Page,
    id: Option<i64>,
    original: Value,
    controls: Vec<Control>,
}
impl Form {
    pub fn id(&self) -> Option<i64> {
        self.id
    }
    pub fn new(
        page: Page,
        s: &AppSettings,
        w: &mut Window,
        cx: &mut Context<crate::ui::Workspace>,
    ) -> Self {
        Self::from_values(page, None, initial(page, s), w, cx)
    }
    pub fn reset(&mut self, w: &mut Window, cx: &mut Context<crate::ui::Workspace>) {
        let original = self.original.clone();
        *self = Self::new(self.page, &AppSettings::default(), w, cx);
        self.original = original;
    }
    pub fn duplicate(
        id: i64,
        entry: &Entry,
        w: &mut Window,
        cx: &mut Context<crate::ui::Workspace>,
    ) -> Self {
        let mut form = Self::edit(id, entry, w, cx);
        form.id = None;
        form.original = initial(form.page, &AppSettings::default());
        form
    }
    pub fn edit(
        id: i64,
        entry: &Entry,
        w: &mut Window,
        cx: &mut Context<crate::ui::Workspace>,
    ) -> Self {
        let (page, original) = match entry {
            Entry::Customer(v) => (CustomerEditor, serde_json::json!(v)),
            Entry::Item(v) => (
                ItemEditor,
                serde_json::json!({"name":v.name,"kind":v.kind,"unit":v.unit,"price":directories::display_price(v.price_grosz),"tax_label":v.tax_label}),
            ),
        };
        Self::from_values(page, Some(id), original, w, cx)
    }
    fn from_values(
        page: Page,
        id: Option<i64>,
        original: Value,
        w: &mut Window,
        cx: &mut Context<crate::ui::Workspace>,
    ) -> Self {
        let controls: Vec<_> = page
            .fields()
            .iter()
            .map(|&(key, _)| {
                let value = match &original[key] {
                    Value::Null => String::new(),
                    Value::String(v) => v.clone(),
                    other => other.to_string(),
                };
                if !choices(key).is_empty() {
                    Control::Choice(value)
                } else if matches!(key, "notes" | "footer") {
                    Control::Multi(
                        cx.new(|cx| TextareaState::new(w, cx).rows(3).default_value(value)),
                    )
                } else {
                    Control::Line(cx.new(|cx| InputState::new(w, cx).default_value(value)))
                }
            })
            .collect();
        for control in &controls {
            use gpui_kit::component::input::InputEvent;
            match control {
                Control::Line(e) => cx
                    .subscribe(e, |view, _, evt, cx| {
                        if matches!(evt, InputEvent::Change) {
                            view.changed(cx)
                        }
                    })
                    .detach(),
                Control::Multi(e) => cx
                    .subscribe(e, |view, _, evt, cx| {
                        if matches!(evt, InputEvent::Change) {
                            view.changed(cx)
                        }
                    })
                    .detach(),
                Control::Choice(_) => (),
            }
        }
        Self {
            page,
            id,
            original,
            controls,
        }
    }
    #[cfg(test)]
    pub(crate) fn set_test_field(&self, key: &str, value: &str, w: &mut Window, cx: &mut App) {
        let index = self
            .page
            .fields()
            .iter()
            .position(|(name, _)| *name == key)
            .unwrap();
        let Control::Line(field) = &self.controls[index] else {
            panic!("Expected line input")
        };
        field.update(cx, |state, cx| state.set_value(value.to_owned(), w, cx));
    }

    #[cfg(test)]
    pub(crate) fn exercise_fields(&self, w: &mut Window, cx: &mut App) {
        for control in &self.controls {
            match control {
                Control::Line(field) => exercise_input!(field, w, cx),
                Control::Multi(field) => exercise_input!(field, w, cx),
                Control::Choice(_) => (),
            }
        }
        assert!(!self.dirty(cx));
    }

    pub fn payment_field(&self, i: usize) -> Option<&Entity<InputState>> {
        if self.page == Page::Defaults
            && let Some(Control::Line(field)) = self.controls.get(i)
        {
            return Some(field);
        }
        None
    }
    pub fn input(&self, i: usize, cx: &App) -> Option<AnyElement> {
        match self.controls.get(i)? {
            Control::Line(e) => {
                use crate::ui::controls::{Numeric, text_input};
                let &(key, label) = self.page.fields().get(i)?;
                let kind = match key {
                    "price" => Some(Numeric::Price),
                    "next_counter" => Some(Numeric::Counter),
                    "payment_term_days" => Some(Numeric::Days),
                    _ => None,
                };
                Some(text_input(e, label, kind, cx).into_any_element())
            }
            Control::Multi(e) => Some(
                crate::ui::controls::notes_field(e, self.page.fields().get(i)?.1)
                    .into_any_element(),
            ),
            _ => None,
        }
    }
    pub fn choose(&mut self, i: usize, value: &str) {
        if let Some(Control::Choice(current)) = self.controls.get_mut(i) {
            *current = value.into();
        }
    }
    pub fn raw(&self, i: usize, cx: &App) -> String {
        match &self.controls[i] {
            Control::Line(e) => e.read(cx).value().to_string(),
            Control::Multi(e) => e.read(cx).value().to_string(),
            Control::Choice(v) => v.clone(),
        }
    }
    pub fn draft(&self, cx: &App) -> Result<Value, AppError> {
        if !self.page.fields().is_empty() && !self.original.is_object() {
            return Err(AppError::new(
                "serialization_error",
                "Nie udało się odczytać danych formularza.",
            ));
        }
        let mut draft = self.original.clone();
        for (i, &(key, _)) in self.page.fields().iter().enumerate() {
            let value = self.raw(i, cx);
            draft[key] = if matches!(self.page, CustomerEditor | ItemEditor) {
                Value::from(value)
            } else {
                parse(key, &value)?
            };
        }
        Ok(draft)
    }
    pub fn dirty(&self, cx: &App) -> bool {
        !self.draft(cx).is_ok_and(|v| v == self.original)
    }
    pub fn prepare_save(
        &self,
        cx: &App,
    ) -> Result<
        impl FnOnce(&DatabaseState) -> Result<(), AppError> + Send + 'static + use<>,
        AppError,
    > {
        let data = self.draft(cx)?;
        let page = self.page;
        let id = self.id;
        Ok(move |db: &DatabaseState| Self::save(db, page, id, data))
    }
    fn save(db: &DatabaseState, page: Page, id: Option<i64>, data: Value) -> Result<(), AppError> {
        fn decode<T: serde::de::DeserializeOwned>(data: Value) -> Result<T, AppError> {
            serde_json::from_value(data)
                .map_err(|_| AppError::new("validation_error", "Sprawdź dane formularza."))
        }
        match page {
            Company => {
                settings::save_company_settings(db, decode(data)?)?;
            }
            Defaults => {
                settings::save_document_defaults(db, decode(data)?)?;
            }
            Series => {
                numbering::save_numbering_settings(db, decode(data)?)?;
            }
            Preferences => {
                settings::save_preferences(db, decode(data)?)?;
            }
            Appearance => {
                settings::save_appearance_settings(db, decode(data)?)?;
            }
            CustomerEditor => directories::save(db, id, Entry::Customer(decode(data)?))?,
            ItemEditor => {
                let mut data = data;
                dualzone_garage_lib::services::calculation::tax_rate(
                    data["tax_label"].as_str().unwrap_or_default(),
                )?;
                data["price_grosz"] =
                    directories::price(data["price"].as_str().unwrap_or_default())?.into();
                directories::save(db, id, Entry::Item(decode(data)?))?;
            }
            Home | Invoice | History | Drafts | Help | About | Customers | Catalog | Backup => {
                return Err(AppError::new(
                    "validation_error",
                    "Ten widok nie zawiera formularza do zapisania.",
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{AppSettings, NumberingSeriesSettings, Page, initial, parse};
    #[test]
    fn blanks_and_numbers() {
        assert!(parse("currency", "").unwrap().is_null());
        assert_eq!(parse("currency", "pln").unwrap(), "PLN");
        assert_eq!(parse("prefix", "").unwrap(), "");
        assert!(parse("payment_term_days", "-1").is_err());
        assert_eq!(
            parse("next_counter", "9007199254740993").unwrap(),
            9007199254740993u64
        );
    }
    #[test]
    fn new_database_uses_valid_series() {
        let s: NumberingSeriesSettings =
            serde_json::from_value(initial(Page::Series, &AppSettings::default())).unwrap();
        dualzone_garage_lib::services::numbering::validate_series(&s).unwrap();
    }
}

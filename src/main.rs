#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(test)]
macro_rules! exercise_input {
    ($field:expr, $window:expr, $cx:expr) => {{
        $field.update($cx, |state, cx| {
            let previous = state.value().to_string();
            state.focus($window, cx);
            state.set_value("Łódź 123", $window, cx);
            assert!(state.focus_handle(cx).is_focused($window));
            assert_eq!(state.value().as_ref(), "Łódź 123");
            $window.blur(cx);
            assert!(!state.focus_handle(cx).is_focused($window));
            state.set_value(previous, $window, cx);
        });
    }};
}

mod diagnostics;
mod files;
mod form;
mod ui;

use dualzone_garage_lib::{db::DatabaseState, services::settings};
use gpui_kit::*;
use std::path::PathBuf;

fn main() {
    if let Err(error) = launch() {
        rfd::MessageDialog::new()
            .set_title("Dual Zone Garage")
            .set_level(rfd::MessageLevel::Error)
            .set_description(error.to_string())
            .show();
    }
}

fn launch() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::var_os("APPDATA").ok_or("Brak katalogu APPDATA")?)
        .join("pl.dualzonegarage.invoices");
    if !root.is_absolute() {
        return Err("Nieprawidłowa ścieżka APPDATA".into());
    }
    let profile = root.clone();
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        diagnostics::record(&profile, "panic");
        previous(info);
    }));
    run_profile(root.clone()).map_err(|error| {
        diagnostics::record(&root, diagnostics::category(&error));
        error.user_message().to_owned().into()
    })
}
fn run_profile(root: PathBuf) -> Result<(), dualzone_garage_lib::errors::AppError> {
    let db = DatabaseState::open_single_instance(root)?;
    let settings = settings::get_settings(&db)?;
    let assets = ui::Assets::load(&db);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            gpui_kit::init(cx);

            ui::apply_theme(&settings.preferences, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1180.), px(800.)), cx);
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(840.), px(560.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Dual Zone Garage".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                cx,
                move |window, cx| {
                    let view = cx.new(|cx| ui::Workspace::new(db, settings, assets, window, cx));
                    #[cfg(test)]
                    ui::smoke_test(view.clone(), window, cx);
                    view
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
    Ok(())
}
#[cfg(test)]
mod desktop_tests {
    #[test]
    #[ignore = "requires a Windows desktop"]
    fn renders_all_pages() {
        let temp = tempfile::tempdir().unwrap();
        super::run_profile(temp.path().to_owned()).unwrap();
        assert!(super::ui::RENDERED.load(std::sync::atomic::Ordering::SeqCst));
    }
}

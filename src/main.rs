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
    let recovered = dualzone_garage_lib::services::recovery::recover(&db)?;
    let settings = settings::get_settings(&db)?;
    let assets = ui::Assets::load(&db);
    let view = dualzone_garage_lib::services::view::startup(&db);
    gpui_kit::application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);

            ui::apply_theme(&settings.preferences, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let available = cx
                .primary_display()
                .map(|d| d.bounds().size)
                .unwrap_or(size(px(1280.), px(900.)));
            // Exercise the logical viewport of a Full HD display without changing Windows settings.
            #[cfg(test)]
            let available = match std::env::var("DZ_TEST_SCALE").as_deref() {
                Ok("minimum") => size(px(712.), px(516.)),
                Ok(value) => match value.parse::<u16>() {
                    Ok(percent @ 100..=200) => size(
                        px(192000. / f32::from(percent)),
                        px(108000. / f32::from(percent)),
                    ),
                    _ => available,
                },
                _ => available,
            };
            let bounds = Bounds::centered(
                None,
                size(
                    (available.width - px(32.)).clamp(px(680.), px(1200.)),
                    (available.height - px(76.)).clamp(px(440.), px(820.)),
                ),
                cx,
            );
            gpui_kit::open_window(
                WindowOptions {
                    window_bounds: Some(ui::window_bounds(view.window, bounds, cx)),
                    window_min_size: Some(size(px(680.), px(440.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Dual Zone Garage".into()),
                        ..component::TitleBar::title_bar_options()
                    }),
                    ..component::TitleBar::window_options()
                },
                cx,
                move |window, cx| {
                    let view = cx.new(|cx| {
                        ui::Workspace::new(db, settings, assets, recovered, view, window, cx)
                    });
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
        use dualzone_garage_lib::services::{invoices, recovery};
        let db = super::DatabaseState::open(temp.path().to_owned()).unwrap();
        let recovered = recovery::recover(&db).unwrap().unwrap();
        let restored = invoices::draft(&db, recovered).unwrap();
        assert_eq!(restored.lines.last().unwrap().name, "Niezapisany tekst");
        assert_eq!(recovery::recover(&db).unwrap(), None);
    }
}

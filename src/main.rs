#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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
    run_profile(root)
}
fn run_profile(root: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let db = DatabaseState::open_single_instance(root)?;
    let settings = settings::get_settings(&db)?;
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
                    let view = cx.new(|cx| ui::Workspace::new(db, settings, window, cx));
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

use super::*;
use dualzone_garage_lib::services::view::{self, Placement};

fn fit_window(
    saved: Placement,
    screens: impl Iterator<Item = Bounds<Pixels>>,
) -> Option<WindowBounds> {
    let (x, y) = (px(saved.x), px(saved.y));
    let rect = bounds(point(x, y), size(px(saved.width), px(saved.height)));
    let screen = screens
        .filter_map(|screen| {
            let area = rect.intersect(&screen).size;
            if area.width < px(32.)
                || area.height < px(32.)
                || screen.size.width < px(680.)
                || screen.size.height < px(440.)
            {
                return None;
            }
            Some((f32::from(area.width) * f32::from(area.height), screen))
        })
        .max_by(|a, b| a.0.total_cmp(&b.0))?
        .1;
    let width = rect.size.width.clamp(px(680.), screen.size.width);
    let height = rect.size.height.clamp(px(440.), screen.size.height);
    let origin = point(
        x.clamp(screen.origin.x, screen.right() - width),
        y.clamp(screen.origin.y, screen.bottom() - height),
    );
    let visible = bounds(origin, size(width, height));
    Some(if saved.maximized {
        WindowBounds::Maximized(visible)
    } else {
        WindowBounds::Windowed(visible)
    })
}

pub(crate) fn window_bounds(
    saved: Option<Placement>,
    fallback: Bounds<Pixels>,
    cx: &App,
) -> WindowBounds {
    saved
        .and_then(|p| fit_window(p, cx.displays().iter().map(|d| d.bounds())))
        .unwrap_or(WindowBounds::Windowed(fallback))
}

impl Workspace {
    pub(super) fn save_and_close(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let state = w.window_bounds();
        let rect = state.get_bounds();
        let mut preferences = std::mem::take(&mut self.preferences);
        preferences.collapsed = self.collapsed;
        preferences.window = Some(Placement {
            x: rect.origin.x.into(),
            y: rect.origin.y.into(),
            width: rect.size.width.into(),
            height: rect.size.height.into(),
            maximized: matches!(state, WindowBounds::Maximized(_)),
        });
        let db = self.db.clone();
        // Do not refocus a text field while destroying its HWND. AccessKit can
        // still be resolving bounds for queued focus events after the last draw.
        self.dialog_open = true;
        self.progress = "Zamykanie programu…";
        w.blur(cx);
        cx.notify();
        let settle = w.is_a11y_active().then(|| {
            cx.background_executor()
                .timer(std::time::Duration::from_millis(650))
        });
        let write = cx.background_spawn(async move {
            if view::save(&db, &preferences).is_err() {
                diagnostics::record(db.profile_dir(), "view_save");
            }
        });
        cx.spawn_in(w, async move |_, cx| {
            write.await;
            if let Some(settle) = settle {
                settle.await;
            }
            let _ = cx.update(|w, _| w.remove_window());
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{Placement, WindowBounds, bounds, fit_window, point, px, size};
    #[test]
    fn window_recovers_after_a_monitor_change() {
        let screen = bounds(point(px(-1400.), px(0.)), size(px(1400.), px(900.)));
        let mut saved = Placement {
            x: 1500.,
            y: 100.,
            width: 900.,
            height: 600.,
            maximized: false,
        };
        assert!(fit_window(saved, [screen].into_iter()).is_none());
        saved.x = -1100.;
        saved.y = -10.;
        saved.maximized = true;
        saved.height = 1600.;
        let result = fit_window(saved, [screen].into_iter()).unwrap();
        assert!(matches!(result, WindowBounds::Maximized(_)));
        assert_eq!(
            result.get_bounds(),
            bounds(point(px(-1100.), px(0.)), size(px(900.), px(900.)))
        );
    }
}

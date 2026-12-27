//! Opt-in desktop measurements on the same disposable profile as renders_all_pages.
use super::*;
use std::time::Instant;

const FRAMES: usize = 300;
const PAGES: [Page; 6] = [
    Page::Company,
    Page::History,
    Page::Customers,
    Page::Catalog,
    Page::Home,
    Page::Help,
];

pub(super) fn measure(view: Entity<Workspace>, w: &Window, rounds: usize) {
    w.on_next_frame(move |w, cx| {
        view.update(cx, |v, cx| {
            v.navigate(Page::Help, w, cx);
            cx.notify();
        });
        w.on_next_frame(move |w, _| scroll(view, w, rounds, 0, Instant::now()));
    });
}

fn scroll(view: Entity<Workspace>, w: &Window, rounds: usize, frame: usize, start: Instant) {
    w.on_next_frame(move |w, cx| {
        let handle = &view.read(cx).page_scroll;
        if frame == FRAMES {
            eprintln!(
                "Scroll: {FRAMES} frames, {:.1} FPS",
                FRAMES as f64 / start.elapsed().as_secs_f64()
            );
            switch(
                view,
                w,
                cx,
                rounds * PAGES.len(),
                Vec::with_capacity(rounds * PAGES.len()),
            );
            return;
        }
        let max = handle.max_offset().y;
        assert!(max > px(0.));
        let phase = (frame % 100) as f32 / 50.;
        handle.set_offset(point(px(0.), -max * phase.min(2. - phase)));
        w.refresh();
        scroll(view, w, rounds, frame + 1, start);
    });
}

fn switch(
    view: Entity<Workspace>,
    w: &mut Window,
    cx: &mut App,
    total: usize,
    mut times: Vec<f64>,
) {
    if times.len() == total {
        times.sort_by(f64::total_cmp);
        eprintln!(
            "Navigation: {total} transitions, median {:.2} ms, p95 {:.2} ms, max {:.2} ms",
            times[total / 2],
            times[total * 95 / 100],
            times[total - 1]
        );
        scenarios(view, w, cx);
        return;
    }
    let page = PAGES[times.len() % PAGES.len()];
    let start = Instant::now();
    view.update(cx, |v, cx| {
        v.navigate(page, w, cx);
        cx.notify();
    });
    ready(view, w, total, times, start);
}

fn ready(view: Entity<Workspace>, w: &Window, total: usize, mut times: Vec<f64>, start: Instant) {
    w.on_next_frame(move |w, cx| {
        let v = view.read(cx);
        assert!(start.elapsed().as_secs() < 10 && !v.error, "{}", v.notice);
        if v.loading {
            ready(view, w, total, times, start);
        } else {
            // Include the first complete layout with any database results.
            w.refresh();
            w.draw(cx).clear(cx);
            times.push(start.elapsed().as_secs_f64() * 1000.);
            switch(view, w, cx, total, times);
        }
    });
}

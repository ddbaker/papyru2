//! Opt-in measurements for the desktop integration test. Never request a paint
//! from a probe, since doing so could conceal a missing frame after an edit.
use std::{
    cell::Cell,
    rc::Rc,
    sync::OnceLock,
    time::{Duration, Instant},
};

use gpui_kit::component::input::{EditorState, MoveLeft, MoveRight, Position};
use gpui_kit::{
    App, Context, Div, Entity, InteractiveElement, ParentElement, Styled, Window, canvas,
};

use crate::log::{req_runtime_profile_enabled, runtime_profile_mark_detail};

pub(crate) const WINDOW_CLOSE: &str = "window.close";

pub(crate) fn enabled() -> bool {
    static ENABLED: OnceLock<bool> = OnceLock::new();
    *ENABLED.get_or_init(|| {
        req_runtime_profile_enabled() && std::env::var("PAPYRU2_GUI_PROFILE").as_deref() == Ok("1")
    })
}

pub(crate) fn window_geometry(stage: &str, window: &Window) {
    if !enabled() {
        return;
    }
    let bounds = window.window_bounds().get_bounds();
    runtime_profile_mark_detail(
        stage,
        format!(
            "x={} y={} width={} height={}",
            f32::from(bounds.origin.x),
            f32::from(bounds.origin.y),
            f32::from(bounds.size.width),
            f32::from(bounds.size.height)
        ),
    );
}

#[derive(Default)]
pub(crate) struct EditorProbe {
    first_paint: Cell<bool>,
    sampling: Cell<bool>,
    edit: Cell<Option<Instant>>,
    arrow: Cell<Option<(Instant, Position)>>,
}

impl EditorProbe {
    pub(crate) fn new() -> Option<Rc<Self>> {
        enabled().then(Rc::default)
    }

    // Bound arrow keys dispatch actions before a raw key listener can see them.
    fn start_arrow(&self, input: &Entity<EditorState>, cx: &mut App) {
        if self.arrow.get().is_none() {
            let before = input.read(cx).cursor_position();
            self.arrow.set(Some((Instant::now(), before)));
        }
        cx.propagate();
    }

    pub(crate) fn edit(&self, cx: &Context<crate::editor::Papyru2Editor>) {
        // A later edit can move the cursor itself. Never credit it to an arrow.
        self.arrow.set(None);
        if self.edit.get().is_none() {
            self.edit.set(Some(Instant::now()));
        }
        if self.sampling.replace(true) {
            return;
        }

        // Paint latency starts at dispatch. Separately catch a blocked event loop
        // even when no input can reach the editor during a watcher refresh.
        cx.spawn(async move |this, cx| {
            let period = Duration::from_millis(50);
            let mut worst = Duration::ZERO;
            let mut report = Instant::now();
            while this.upgrade().is_some() {
                let start = Instant::now();
                cx.background_executor().timer(period).await;
                worst = worst.max(start.elapsed().saturating_sub(period));
                if report.elapsed() >= Duration::from_secs(1) {
                    runtime_profile_mark_detail(
                        "editor.ui_delay",
                        format!("max_us={}", worst.as_micros()),
                    );
                    report = Instant::now();
                    worst = Duration::ZERO;
                }
            }
        })
        .detach();
    }

    pub(crate) fn observe(self: &Rc<Self>, row: Div, input: Entity<EditorState>) -> Div {
        let (left, right, probe) = (self.clone(), self.clone(), self.clone());
        let (left_input, right_input) = (input.clone(), input.clone());
        row.capture_action(move |_: &MoveLeft, _, cx| left.start_arrow(&left_input, cx))
            .capture_action(move |_: &MoveRight, _, cx| right.start_arrow(&right_input, cx))
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, _, window, cx| {
                        if !bounds.intersects(&window.content_mask().bounds) {
                            return;
                        }
                        if !probe.first_paint.replace(true) {
                            window_geometry("editor.first_paint", window);
                        }
                        let now = Instant::now();
                        if let Some(start) = probe.edit.take() {
                            record_latency("editor.edit_painted", now.duration_since(start));
                        }
                        if let Some((start, previous)) = probe.arrow.get()
                            && previous != input.read(cx).cursor_position()
                        {
                            probe.arrow.set(None);
                            record_latency("editor.cursor_painted", now.duration_since(start));
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
    }
}

fn record_latency(stage: &str, latency: Duration) {
    runtime_profile_mark_detail(stage, format!("elapsed_us={}", latency.as_micros()));
}

use std::path::{Path, PathBuf};

use chrono::Local;
use gpui_kit::component::input::InputEvent;
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gpui_kit::component::ActiveTheme as _;
#[derive(Clone, Debug)]
pub enum SingleLineEvent {
    PressEnter,
    PressDown,
    ValueChanged { value: String, cursor_char: usize },
}

#[derive(Clone, Debug)]
pub struct SingleLineSnapshot {
    pub value: String,
    pub cursor_char: usize,
}

fn should_arm_programmatic_change_suppression(current_value: &str, next_value: &str) -> bool {
    current_value != next_value
}

fn should_suppress_pending_programmatic_change(last_value: &str, observed_value: &str) -> bool {
    observed_value == last_value
}

pub struct SingleLineInput {
    sl_input_state: Entity<InputState>,
    last_value: String,
    last_cursor: gpui_kit::component::input::Position,
    pending_programmatic_change_events: usize,
    current_editing_file_path: Option<PathBuf>,
    _subscriptions: Vec<Subscription>,
    font_size_logged_once: bool,
    ui_color_config: crate::app::UiColorConfig,
}

impl EventEmitter<SingleLineEvent> for SingleLineInput {}

pub(crate) fn req_editor_singleline_font_size_policy() -> &'static str {
    crate::app::req_editor_shared_text_size_policy()
}

impl SingleLineInput {
    pub fn new(
        window: &mut Window,
        ui_color_config: crate::app::UiColorConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        let sl_input_state =
            cx.new(|cx| InputState::new(window, cx).placeholder("Subject <Enter>"));
        let (last_value, last_cursor) = {
            let initial = sl_input_state.read(cx);
            (initial.value().to_string(), initial.cursor_position())
        };

        let _subscriptions = vec![cx.subscribe_in(&sl_input_state, window, {
            move |this, state, event: &InputEvent, _window, cx| {
                if let InputEvent::Change = event {
                    let state = state.read(cx);
                    let value = state.value().to_string();
                    let cursor = state.cursor_position();
                    if this.pending_programmatic_change_events > 0 {
                        if should_suppress_pending_programmatic_change(&this.last_value, &value) {
                            this.pending_programmatic_change_events -= 1;
                            this.last_cursor = cursor;
                            return;
                        }

                        crate::log::trace_debug(format!(
                            "req-newf-jun4 stale singleline suppression cleared pending={} last='{}' observed='{}'",
                            this.pending_programmatic_change_events,
                            crate::app::compact_text(&this.last_value),
                            crate::app::compact_text(&value)
                        ));
                        this.pending_programmatic_change_events = 0;
                    }

                    if crate::log::req_runtime_profile_enabled() && !value.is_empty() {
                        static CHANGED: std::sync::Once = std::sync::Once::new();
                        CHANGED.call_once(|| {
                            crate::log::runtime_profile_mark_detail("subject.first_edit", String::new());
                        });
                    }
                    this.last_value = value.clone();
                    this.last_cursor = cursor;
                    cx.emit(SingleLineEvent::ValueChanged {
                        value,
                        cursor_char: cursor.character as usize,
                    });
                }
            }
        })];

        crate::log::trace_debug(format!(
            "req-editor7 singleline_input font_size_policy={}",
            req_editor_singleline_font_size_policy()
        ));

        Self {
            sl_input_state,
            last_value,
            last_cursor,
            pending_programmatic_change_events: 0,
            current_editing_file_path: None,
            _subscriptions,
            font_size_logged_once: false,
            ui_color_config,
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.is_held {
            cx.propagate();
            return;
        }

        let key_raw = event.keystroke.key.as_str();
        let key = key_raw.to_ascii_lowercase();
        crate::log::trace_debug(format!("singleline keydown key={key}"));

        if key == "enter" || key == "return" {
            crate::log::trace_debug("singleline emit PressEnter");
            cx.emit(SingleLineEvent::PressEnter);
            cx.stop_propagation();
            return;
        }

        if key == "down" || key == "arrowdown" {
            let snapshot = self.snapshot(cx);
            crate::log::trace_debug(format!(
                "singleline down candidate cursor={} value='{}'",
                snapshot.cursor_char,
                crate::app::compact_text(&snapshot.value)
            ));
            crate::log::trace_debug("singleline emit PressDown");
            cx.emit(SingleLineEvent::PressDown);
            cx.stop_propagation();
            return;
        }

        cx.propagate();
    }

    pub(crate) fn cursor_at_tail(&self, cx: &App) -> bool {
        let state = self.sl_input_state.read(cx);
        state.cursor() == state.text().len()
    }

    pub fn snapshot(&self, cx: &App) -> SingleLineSnapshot {
        let state = self.sl_input_state.read(cx);
        let cursor = state.cursor_position();

        SingleLineSnapshot {
            value: state.value().to_string(),
            cursor_char: cursor.character as usize,
        }
    }

    pub fn apply_text_and_cursor(
        &mut self,
        text: impl Into<SharedString>,
        cursor_char: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: SharedString = text.into();
        let text_owned = text.to_string();
        let cursor_char_u32 = cursor_char.min(u32::MAX as usize) as u32;
        let next_cursor = gpui_kit::component::input::Position {
            line: 0,
            character: cursor_char_u32,
        };
        let should_arm_suppression = {
            let current_value = self.sl_input_state.read(cx).value().to_string();
            should_arm_programmatic_change_suppression(&current_value, &text_owned)
        };

        if should_arm_suppression {
            self.pending_programmatic_change_events += 1;
        } else {
            crate::log::trace_debug(format!(
                "req-newf-jun4 singleline programmatic same-value sync suppression_not_armed value='{}'",
                crate::app::compact_text(&text_owned)
            ));
        }

        self.last_value = text_owned;
        self.last_cursor = next_cursor;

        self.sl_input_state.update(cx, move |state, cx| {
            state.set_value(text.clone(), window, cx);
            state.set_cursor_position(next_cursor, window, cx);
        });
    }

    pub fn apply_text_value_only(
        &mut self,
        text: impl Into<SharedString>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: SharedString = text.into();
        let text_owned = text.to_string();
        let should_arm_suppression = {
            let current_value = self.sl_input_state.read(cx).value().to_string();
            should_arm_programmatic_change_suppression(&current_value, &text_owned)
        };

        if should_arm_suppression {
            self.pending_programmatic_change_events += 1;
        } else {
            crate::log::trace_debug(format!(
                "req-newf-jun4 singleline programmatic same-value sync suppression_not_armed value='{}'",
                crate::app::compact_text(&text_owned)
            ));
        }

        self.last_value = text_owned;

        self.sl_input_state.update(cx, move |state, cx| {
            state.set_value(text.clone(), window, cx);
        });
    }

    pub fn apply_cursor(
        &mut self,
        cursor_char: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sl_input_state.update(cx, move |state, cx| {
            state.set_cursor_position(
                gpui_kit::component::input::Position {
                    line: 0,
                    character: cursor_char.min(u32::MAX as usize) as u32,
                },
                window,
                cx,
            );
        });

        self.last_cursor = gpui_kit::component::input::Position {
            line: 0,
            character: cursor_char.min(u32::MAX as usize) as u32,
        };
    }

    pub(crate) fn focus_at_tail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tail = self.sl_input_state.read(cx).text().len_chars();
        self.apply_cursor(tail, window, cx);
        self.focus(window, cx);
        crate::log::trace_debug(format!("transfer_left singleline cursor={tail}"));
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sl_input_state
            .update(cx, |state, cx| state.focus(window, cx));
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.sl_input_state
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }

    pub fn set_current_editing_file_path(&mut self, path: Option<PathBuf>) {
        self.current_editing_file_path = path;
    }

    pub fn current_editing_file_path(&self) -> Option<PathBuf> {
        self.current_editing_file_path.clone()
    }
}

impl Render for SingleLineInput {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let experimental_text_size_px = px(f32::from(cx.theme().font_size) + 0.5);
        let background_rgb_hex = self.ui_color_config.background_rgb_hex;
        let foreground_rgb_hex = self.ui_color_config.foreground_rgb_hex;

        if !self.font_size_logged_once {
            crate::log::trace_debug(format!(
                "req-editor-font-size snapshot component=singleline_input policy={} input_size_variant=medium_default wrapper_text_size=text_sm experimental_text_size_plus_0p5px={:?} theme.font_size={:?} theme.mono_font_size={:?} req_colr_background=#{:06x} req_colr_foreground=#{:06x}",
                req_editor_singleline_font_size_policy(),
                experimental_text_size_px,
                cx.theme().font_size,
                cx.theme().mono_font_size,
                background_rgb_hex,
                foreground_rgb_hex,
            ));
            self.font_size_logged_once = true;
        }

        div()
            .w_full()
            .bg(crate::app::req_colr_rgb_hex_to_hsla(background_rgb_hex))
            .text_color(crate::app::req_colr_rgb_hex_to_hsla(foreground_rgb_hex))
            .on_key_down(cx.listener(Self::on_key_down))
            .when(crate::log::req_runtime_profile_enabled(), |row| {
                // Observe the next paint without asking for one. A forced frame can
                // hide a lost wakeup in the Windows display scheduler.
                let input = self.sl_input_state.clone();
                row.child(
                    canvas(
                        |_, _, _| (),
                        move |bounds, _, window, cx| {
                            static PAINTED: std::sync::Once = std::sync::Once::new();
                            if !PAINTED.is_completed()
                                && bounds.intersects(&window.content_mask().bounds)
                                && input.read(cx).text().len_chars() > 0
                            {
                                PAINTED.call_once(|| {
                                    crate::log::runtime_profile_mark_detail(
                                        "subject.first_edit_painted",
                                        String::new(),
                                    );
                                });
                            }
                        },
                    )
                    .absolute()
                    .size_full(),
                )
            })
            .child(
                crate::app::apply_req_editor_shared_text_size(
                    Input::new(&self.sl_input_state)
                        .appearance(false)
                        .w_full()
                        .text_color(crate::app::req_colr_rgb_hex_to_hsla(foreground_rgb_hex)),
                )
                .text_size(experimental_text_size_px),
            )
    }
}

pub(crate) fn singleline_stem_from_file_tree_selection(path: &Path) -> Option<String> {
    let file_name = path.file_name()?.to_string_lossy().to_string();
    if let Some(stem) = file_name.strip_suffix(".txt") {
        return Some(stem.to_string());
    }
    Some(file_name)
}

impl crate::app::Papyru2App {
    pub(crate) fn sync_singleline_from_file_tree_selection(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(stem) = singleline_stem_from_file_tree_selection(path) else {
            crate::log::trace_debug(format!(
                "file_tree selection sync skipped path={} (no filename)",
                path.display()
            ));
            return;
        };

        crate::log::trace_debug(format!(
            "file_tree selection sync path={} stem='{}'",
            path.display(),
            crate::app::compact_text(&stem)
        ));
        self.singleline.update(cx, |singleline, cx| {
            singleline.apply_text_value_only(stem.clone(), window, cx);
        });
    }

    pub(crate) fn on_singleline_value_changed(
        &mut self,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.file_workflow.state() {
            crate::file_update_handler::SinglelineFileState::Neutral => {
                self.ensure_new_file_flow("singleline_value_changed", window, cx);
            }
            crate::file_update_handler::SinglelineFileState::Edit => {
                if !self
                    .flush_editor_content_before_context_switch("req-aus9-singleline-rename", cx)
                {
                    crate::log::trace_debug(format!(
                        "rename_flow aborted value='{}' reason=pre-rename-autosave-failed",
                        crate::app::compact_text(value)
                    ));
                    return;
                }

                let now_local = Local::now();
                let previous_path = self.file_workflow.current_edit_path();
                if value.is_empty() {
                    crate::log::trace_debug(format!(
                        "req-newf-jun4 empty singleline rename dispatch previous_path={}",
                        previous_path
                            .as_ref()
                            .map(|path| path.display().to_string())
                            .unwrap_or_else(|| "<none>".to_string())
                    ));
                }
                match self.file_workflow.try_rename_in_edit(
                    value,
                    self.app_paths.user_document_dir.as_path(),
                    now_local,
                ) {
                    Ok(Some(path)) => {
                        crate::log::trace_debug(format!(
                            "rename_flow success new_path={} value='{}'",
                            path.display(),
                            crate::app::compact_text(value)
                        ));
                        if value.is_empty() {
                            crate::log::trace_debug(format!(
                                "req-newf-jun4 empty singleline rename success notitle_path={} singleline_kept_blank=true",
                                path.display()
                            ));
                        }
                        self.sync_current_editing_path_to_components(Some(path.clone()), cx);
                        if crate::app::req_ftr14_rename_flow_uses_watcher_refresh_only() {
                            crate::log::trace_debug(format!(
                                "rename_flow watcher_refresh_only=true previous_path={} direct_tree_patch_skipped",
                                previous_path
                                    .as_ref()
                                    .map(|path| path.display().to_string())
                                    .unwrap_or_else(|| "<none>".to_string())
                            ));
                        }
                        self.apply_forced_singleline_stem(
                            crate::file_update_handler::forced_singleline_stem_after_rename(
                                value,
                                path.as_path(),
                                now_local,
                            ),
                            "rename_flow",
                            window,
                            cx,
                        );
                    }
                    Ok(None) => {}
                    Err(error) => {
                        crate::log::trace_debug(format!(
                            "rename_flow failed value='{}' error={error}",
                            crate::app::compact_text(value)
                        ));
                    }
                }
            }
            crate::file_update_handler::SinglelineFileState::New => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        should_arm_programmatic_change_suppression, should_suppress_pending_programmatic_change,
        singleline_stem_from_file_tree_selection,
    };
    use std::path::Path;

    #[test]
    fn ftr_test10_req_ftr5_ascii_txt_selection_maps_to_singleline_stem() {
        let actual = singleline_stem_from_file_tree_selection(Path::new("C:/tmp/fileA.txt"));
        assert_eq!(actual.as_deref(), Some("fileA"));
    }

    #[test]
    fn ftr_test11_req_ftr5_multibyte_txt_selection_maps_to_singleline_stem() {
        let actual =
            singleline_stem_from_file_tree_selection(Path::new("C:/tmp/こんにちは 世界.txt"));
        assert_eq!(actual.as_deref(), Some("こんにちは 世界"));
    }

    #[test]
    fn newf_jun4_same_value_programmatic_sync_does_not_arm_suppression() {
        assert!(!should_arm_programmatic_change_suppression(
            "fileA", "fileA"
        ));
        assert!(should_arm_programmatic_change_suppression("fileA", "fileB"));
    }

    #[test]
    fn newf_jun4_stale_suppression_does_not_hide_delete_to_empty() {
        assert!(should_suppress_pending_programmatic_change(
            "fileA", "fileA"
        ));
        assert!(!should_suppress_pending_programmatic_change("fileA", ""));
    }
}

#[cfg(test)]
mod association_dispatch_tests {
    use super::{SingleLineEvent, SingleLineInput};
    use gpui_kit::{AppContext, TestAppContext};
    use std::{cell::Cell, rc::Rc};

    fn assert_key_routes_once(cx: &mut TestAppContext, key: &str, expected: (usize, usize, usize)) {
        cx.update(gpui_kit::init);
        let opening = cx.update(|cx| {
            gpui_kit::open_window(Default::default(), cx, |window, cx| {
                cx.new(|cx| SingleLineInput::new(window, Default::default(), cx))
            })
        });
        let (window, input) = cx
            .foreground_executor()
            .block_test(opening)
            .expect("test window");
        let events = Rc::new(Cell::new((0, 0, 0)));
        cx.update(|cx| {
            let events = events.clone();
            cx.subscribe(&input, move |_, event, _| {
                let (mut enter, mut down, mut change) = events.get();
                match event {
                    SingleLineEvent::PressEnter => enter += 1,
                    SingleLineEvent::PressDown => down += 1,
                    SingleLineEvent::ValueChanged { .. } => change += 1,
                }
                events.set((enter, down, change));
            })
            .detach();
        });
        for (value, cursor) in [("abcdef", 3), ("は世界", 2), ("", 0)] {
            cx.update_window(window, |_, window, cx| {
                input.update(cx, |input, cx| {
                    input.apply_text_and_cursor(value, cursor, window, cx);
                    input.focus(window, cx);
                });
            })
            .unwrap();
            cx.run_until_parked();
            events.set((0, 0, 0));
            cx.simulate_keystrokes(window, key);
            cx.run_until_parked();
            assert_eq!(events.get(), expected, "{key} at {value:?}:{cursor}");
            cx.update_window(window, |_, window, cx| {
                input.update(cx, |input, cx| {
                    let snapshot = input.snapshot(cx);
                    assert_eq!(snapshot.value, value);
                    assert_eq!(snapshot.cursor_char, cursor);
                    assert!(input.is_focused(window, cx));
                });
            })
            .unwrap();
        }
    }

    #[gpui_kit::test]
    fn assoc_dispatch_enter_preserves_buffer_and_emits_once(cx: &mut TestAppContext) {
        assert_key_routes_once(cx, "enter", (1, 0, 0));
    }

    #[gpui_kit::test]
    fn assoc_dispatch_down_preserves_buffer_and_emits_once(cx: &mut TestAppContext) {
        assert_key_routes_once(cx, "down", (0, 1, 0));
    }
}

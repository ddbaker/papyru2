use std::{
    ops::Range,
    path::{Path, PathBuf},
};

use gpui_kit::component::{
    ActiveTheme,
    input::{
        Backspace, Copy, Cut, Editor, EditorState, GoToDefinition, Paste, Position, SelectAll,
        ToggleCodeActions,
    },
    menu::PopupMenu,
};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use gpui_kit::component::input::InputEvent;
#[derive(Clone, Debug)]
pub enum EditorEvent {
    BackspaceAtLineHead,
    PressUpAtFirstLine,
    FocusGained,
    UserInteraction,
    UserBufferChanged { value: String },
}

#[derive(Clone, Debug)]
pub struct EditorSnapshot {
    pub value: String,
    pub cursor_line: u32,
    pub cursor_char: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct NarrowBoxBackspaceGuard {
    byte_range: Range<usize>,
    utf16_range: Range<usize>,
    new_cursor: Position,
}

#[cfg(test)]
pub(crate) fn req_editor_context_menu_labels(
    config: &crate::app::EditorContextMenuConfig,
) -> Vec<&'static str> {
    let mut labels = Vec::new();
    if config.go_to_definition {
        labels.push("Go to Definition");
    }
    if config.show_code_actions {
        labels.push("Show Code Actions");
    }
    labels.extend(["Cut", "Copy", "Paste", "Select All"]);
    labels
}

fn build_editor_context_menu(
    menu: PopupMenu,
    action_context: FocusHandle,
    config: crate::app::EditorContextMenuConfig,
    has_paste: bool,
) -> PopupMenu {
    let has_optional_items = config.go_to_definition || config.show_code_actions;
    let menu = menu.action_context(action_context);
    let menu = if config.go_to_definition {
        menu.menu("Go to Definition", Box::new(GoToDefinition))
    } else {
        menu
    };
    let menu = if config.show_code_actions {
        menu.menu("Show Code Actions", Box::new(ToggleCodeActions))
    } else {
        menu
    };
    let menu = if has_optional_items {
        menu.separator()
    } else {
        menu
    };

    menu.menu("Cut", Box::new(Cut))
        .menu("Copy", Box::new(Copy))
        .menu_with_enable("Paste", Box::new(Paste), has_paste)
        .separator()
        .menu("Select All", Box::new(SelectAll))
}

pub struct Papyru2Editor {
    pub(crate) input_state: Entity<EditorState>,
    last_value: String,
    probe: Option<std::rc::Rc<crate::gui_profile::EditorProbe>>,
    pending_programmatic_change_value: Option<String>,
    current_editing_file_path: Option<PathBuf>,
    _subscriptions: Vec<Subscription>,
    font_size_logged_once: bool,
    ui_color_config: crate::app::UiColorConfig,
    context_menu_config: crate::app::EditorContextMenuConfig,
    context_menu: Option<Entity<PopupMenu>>,
    context_menu_position: Point<Pixels>,
    context_menu_subscription: Option<Subscription>,
    pub(crate) req_assoc18_editor_input_guard_active: bool,
    pub(crate) spellchecker_store: crate::spellcheker::EditorStore,
    compensate_empty_code_gutter: bool,
}

impl EventEmitter<EditorEvent> for Papyru2Editor {}

pub(crate) fn req_editor_editor_font_size_policy() -> &'static str {
    crate::app::req_editor_shared_text_size_policy()
}

pub(crate) fn read_editor_text_from_disk(path: &Path) -> std::io::Result<String> {
    std::fs::read_to_string(path)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProgrammaticChangeMarkerUpdate {
    Armed,
    ClearedNoValueChange,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProgrammaticChangeEventMatch {
    NoMarker,
    Matched,
    Mismatched { expected_len: usize },
}

fn set_programmatic_change_marker(
    pending_programmatic_change_value: &mut Option<String>,
    current_value: &str,
    next_value: &str,
) -> ProgrammaticChangeMarkerUpdate {
    if current_value == next_value {
        *pending_programmatic_change_value = None;
        ProgrammaticChangeMarkerUpdate::ClearedNoValueChange
    } else {
        *pending_programmatic_change_value = Some(next_value.to_string());
        ProgrammaticChangeMarkerUpdate::Armed
    }
}

fn take_programmatic_change_event_match(
    pending_programmatic_change_value: &mut Option<String>,
    value: &str,
) -> ProgrammaticChangeEventMatch {
    let Some(expected_value) = pending_programmatic_change_value.take() else {
        return ProgrammaticChangeEventMatch::NoMarker;
    };

    if expected_value == value {
        ProgrammaticChangeEventMatch::Matched
    } else {
        ProgrammaticChangeEventMatch::Mismatched {
            expected_len: expected_value.len(),
        }
    }
}

fn byte_index_from_position(value: &str, position: &Position) -> usize {
    let target_line = position.line as usize;
    let target_character = position.character as usize;
    let mut line = 0usize;
    let mut character = 0usize;
    let mut chars = value.char_indices().peekable();

    while let Some((byte_index, ch)) = chars.next() {
        if line == target_line && character >= target_character {
            return byte_index;
        }

        match ch {
            '\r' => {
                if line == target_line {
                    return byte_index;
                }
                if chars.peek().is_some_and(|(_, next)| *next == '\n') {
                    chars.next();
                }
                line += 1;
                character = 0;
            }
            '\n' => {
                if line == target_line {
                    return byte_index;
                }
                line += 1;
                character = 0;
            }
            _ => {
                character += 1;
            }
        }
    }

    value.len()
}

fn position_from_byte_index(value: &str, byte_index: usize) -> Position {
    let mut line = 0u32;
    let mut character = 0u32;
    let mut chars = value.char_indices().peekable();

    while let Some((current_byte_index, ch)) = chars.next() {
        if current_byte_index >= byte_index {
            break;
        }

        match ch {
            '\r' => {
                line += 1;
                character = 0;
                if chars.peek().is_some_and(|(next_byte_index, next)| {
                    *next_byte_index < byte_index && *next == '\n'
                }) {
                    chars.next();
                }
            }
            '\n' => {
                line += 1;
                character = 0;
            }
            _ => {
                character += 1;
            }
        }
    }

    Position { line, character }
}

fn utf16_offset_from_byte_index(value: &str, byte_index: usize) -> Option<usize> {
    if !value.is_char_boundary(byte_index) {
        return None;
    }

    Some(value[..byte_index].encode_utf16().count())
}

fn narrow_box_backspace_guard(
    key: &str,
    has_modifiers: bool,
    value: &str,
    cursor: &Position,
    has_selection: bool,
) -> Option<NarrowBoxBackspaceGuard> {
    if !key.eq_ignore_ascii_case("backspace") || has_modifiers || has_selection {
        return None;
    }
    if cursor.line == 0 && cursor.character == 0 {
        return None;
    }

    let cursor_byte_index = byte_index_from_position(value, cursor);
    if cursor_byte_index == 0 || !value.is_char_boundary(cursor_byte_index) {
        return None;
    }

    let (previous_start, previous_char) = value[..cursor_byte_index].char_indices().last()?;
    if previous_char != '□' {
        return None;
    }

    let previous_end = cursor_byte_index;
    if !value.is_char_boundary(previous_start) || !value.is_char_boundary(previous_end) {
        return None;
    }

    let utf16_start = utf16_offset_from_byte_index(value, previous_start)?;
    let utf16_end = utf16_start + previous_char.len_utf16();

    Some(NarrowBoxBackspaceGuard {
        byte_range: previous_start..previous_end,
        utf16_range: utf16_start..utf16_end,
        new_cursor: position_from_byte_index(value, previous_start),
    })
}

const RPC_SCROLL_CENTERING_HALF_LINES_ESTIMATE: u32 = 9;

fn rpc_centering_anchor_line(target_line_0_based: u32, total_lines: usize) -> u32 {
    let bounded_total_lines = total_lines.max(1).min(u32::MAX as usize) as u32;
    let target_line = target_line_0_based.min(bounded_total_lines.saturating_sub(1));

    if bounded_total_lines <= RPC_SCROLL_CENTERING_HALF_LINES_ESTIMATE {
        return target_line;
    }

    target_line
        .saturating_add(RPC_SCROLL_CENTERING_HALF_LINES_ESTIMATE)
        .min(bounded_total_lines.saturating_sub(1))
}

impl Papyru2Editor {
    pub fn new(
        window: &mut Window,
        ui_color_config: crate::app::UiColorConfig,
        editor_config: crate::app::EditorConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        let spellchecker_store = crate::spellcheker::new_editor_store();
        let spellchecker_provider =
            crate::spellcheker::editor_code_action_provider(&spellchecker_store);
        let input_state = cx.new(|cx| {
            let input_state = if editor_config.code_editor {
                EditorState::new(window, cx)
                    .language(editor_config.code_editor_lang.clone())
                    .folding(editor_config.folding)
                    .line_number(editor_config.line_number)
                    .indent_guides(crate::app::req_editor_effective_indent_guides(
                        &editor_config,
                    ))
            } else {
                EditorState::new(window, cx)
                    .language("plain")
                    .line_number(false)
                    .folding(false)
                    .indent_guides(false)
            };

            let input_state = input_state
                .soft_wrap(editor_config.soft_wrap)
                .searchable(true)
                .placeholder("File is auto saved");
            crate::spellcheker::attach_editor_code_action_provider(
                input_state,
                spellchecker_provider,
            )
        });

        let last_value = input_state.read(cx).value().to_string();

        let context_menu_config = editor_config.context_menu;
        let compensate_empty_code_gutter =
            crate::app::req_editor_compensate_empty_code_gutter(&editor_config);
        let _subscriptions = vec![cx.subscribe_in(&input_state, window, {
            move |this, state, event: &InputEvent, _window, cx| match event {
                InputEvent::Change => {
                    let state = state.read(cx);
                    let cursor = state.cursor_position();
                    let value = state.value().to_string();
                    crate::log::trace_debug_lazy(|| {
                        format!(
                            "editor InputEvent::Change cursor=({}, {}) value_len={}",
                            cursor.line,
                            cursor.character,
                            value.len()
                        )
                    });

                    match take_programmatic_change_event_match(
                        &mut this.pending_programmatic_change_value,
                        &value,
                    ) {
                        ProgrammaticChangeEventMatch::Matched => {
                            crate::log::trace_debug(format!(
                                "editor InputEvent::Change ignored as programmatic expected_len={}",
                                value.len()
                            ));
                            this.last_value = value;
                            return;
                        }
                        ProgrammaticChangeEventMatch::Mismatched { expected_len } => {
                            crate::log::trace_debug(format!(
                                "editor InputEvent::Change programmatic marker mismatch expected_len={} actual_len={} treating_as_user_change=true",
                                expected_len,
                                value.len()
                            ));
                        }
                        ProgrammaticChangeEventMatch::NoMarker => {}
                    }

                    if value != this.last_value {
                        if let Some(probe) = &this.probe {
                            probe.edit(cx);
                        }
                        crate::log::trace_debug(format!(
                            "editor emit UserBufferChanged len={} cursor=({}, {})",
                            value.len(),
                            cursor.line,
                            cursor.character
                        ));
                        cx.emit(EditorEvent::UserBufferChanged {
                            value: value.clone(),
                        });
                    }

                    this.last_value = value;
                }
                InputEvent::PressEnter { secondary, .. } => {
                    crate::log::trace_debug(format!(
                        "editor InputEvent::PressEnter secondary={secondary}"
                    ));
                }
                InputEvent::Focus => {
                    crate::log::trace_debug("editor InputEvent::Focus");
                    cx.emit(EditorEvent::FocusGained);
                }
                InputEvent::Blur => {
                    crate::log::trace_debug("editor InputEvent::Blur");
                }
            }
        })];

        crate::log::trace_debug(format!(
            "req-editor8 editor font_size_policy={}",
            req_editor_editor_font_size_policy()
        ));
        crate::log::trace_debug(format!(
            "req-editor startup editor_config code_editor={} code_editor_lang={} soft_wrap={} line_number={} show_whitespaces={} indent_guides={} effective_indent_guides={} folding={} compensate_empty_code_gutter={} searchable=true context_menu_go_to_definition={} context_menu_show_code_actions={}",
            editor_config.code_editor,
            editor_config.code_editor_lang,
            editor_config.soft_wrap,
            editor_config.line_number,
            editor_config.show_whitespaces,
            editor_config.indent_guides,
            crate::app::req_editor_effective_indent_guides(&editor_config),
            editor_config.folding,
            compensate_empty_code_gutter,
            context_menu_config.go_to_definition,
            context_menu_config.show_code_actions
        ));
        if editor_config.show_whitespaces {
            crate::log::trace_debug(
                "req-editor10 show_whitespaces=true requested but current gpui-component API has no show_whitespaces toggle; preserving config for future API support",
            );
        }

        Self {
            input_state,
            last_value,
            probe: crate::gui_profile::EditorProbe::new(),
            pending_programmatic_change_value: None,
            current_editing_file_path: None,
            _subscriptions,
            font_size_logged_once: false,
            ui_color_config,
            context_menu_config,
            context_menu: None,
            context_menu_position: Point::default(),
            context_menu_subscription: None,
            req_assoc18_editor_input_guard_active: true,
            spellchecker_store,
            compensate_empty_code_gutter,
        }
    }

    fn mark_programmatic_value_change(
        &mut self,
        reason: &str,
        next_value: &str,
        cx: &mut Context<Self>,
    ) {
        let current_value = self.input_state.read(cx).value().to_string();
        match set_programmatic_change_marker(
            &mut self.pending_programmatic_change_value,
            &current_value,
            next_value,
        ) {
            ProgrammaticChangeMarkerUpdate::Armed => {
                crate::log::trace_debug(format!(
                    "editor mark programmatic change ({reason}, current_len={}, expected_len={})",
                    current_value.len(),
                    next_value.len()
                ));
            }
            ProgrammaticChangeMarkerUpdate::ClearedNoValueChange => {
                crate::log::trace_debug(format!(
                    "editor programmatic change marker cleared ({reason}, reason=no-value-change, value_len={})",
                    next_value.len()
                ));
            }
        }
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _window: &mut Window, cx: &mut Context<Self>) {
        if !event.is_held {
            cx.emit(EditorEvent::UserInteraction);
        }
        let key_raw = event.keystroke.key.as_str();
        let key = key_raw.to_ascii_lowercase();
        let has_modifiers = event.keystroke.modifiers.modified();
        crate::log::trace_debug(format!(
            "editor keydown raw='{}' key='{}' held={} modified={} key_char={}",
            key_raw,
            key,
            event.is_held,
            has_modifiers,
            event.keystroke.key_char.as_deref().unwrap_or("<none>")
        ));

        cx.propagate();
    }

    fn on_backspace_action(&mut self, _: &Backspace, window: &mut Window, cx: &mut Context<Self>) {
        if self.handle_narrow_box_backspace_guard("backspace", false, window, cx) {
            cx.stop_propagation();
            return;
        }

        cx.propagate();
    }

    fn on_backspace_at_line_head(
        &mut self,
        _: &Backspace,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Kit propagates Backspace only when its lone collapsed cursor has
        // nothing to delete at offset zero. Selections and other cursors stay
        // in the native editor, so association must run in the bubble phase.
        let state = self.input_state.read(cx);
        let cursor = state.cursor_position();
        let document_focused = state.focus_handle(cx).is_focused(window);
        let enabled = !self.req_assoc18_editor_input_guard_active && state.is_editable();
        let transfer = enabled
            && document_focused
            && crate::sl_editor_association::should_transfer_backspace(
                cursor.line,
                cursor.character,
            );
        crate::log::trace_debug(format!(
            "editor Backspace action bubbled cursor=({}, {}) value_len={} document_focused={} enabled={} transfer={}",
            cursor.line,
            cursor.character,
            state.value().len(),
            document_focused,
            enabled,
            transfer,
        ));

        if transfer {
            cx.emit(EditorEvent::BackspaceAtLineHead);
            cx.stop_propagation();
        } else {
            cx.propagate();
        }
    }

    fn handle_narrow_box_backspace_guard(
        &mut self,
        key: &str,
        has_modifiers: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let (cursor, value, has_selection) = self.input_state.update(cx, |state, cx| {
            let has_selection = state
                .selected_text_range(false, window, cx)
                .map(|selection| !selection.range.is_empty())
                .unwrap_or(false);

            (
                state.cursor_position(),
                state.value().to_string(),
                has_selection,
            )
        });

        let Some(guard) =
            narrow_box_backspace_guard(key, has_modifiers, &value, &cursor, has_selection)
        else {
            let cursor_byte_index = byte_index_from_position(&value, &cursor);
            let previous_char =
                if cursor_byte_index > 0 && value.is_char_boundary(cursor_byte_index) {
                    value[..cursor_byte_index].chars().next_back()
                } else {
                    None
                };
            crate::log::trace_debug(format!(
                "req-editor16 narrow_backspace_box_guard_skipped cursor=({}, {}) has_selection={} previous_char={:?} value_len={}",
                cursor.line,
                cursor.character,
                has_selection,
                previous_char,
                value.len()
            ));
            return false;
        };

        crate::log::trace_debug(format!(
            "req-editor16 narrow_backspace_box_guard_applied cursor=({}, {}) byte_range={:?} utf16_range={:?} value_len={}",
            cursor.line,
            cursor.character,
            guard.byte_range,
            guard.utf16_range,
            value.len()
        ));

        self.input_state.update(cx, |state, cx| {
            gpui_kit::EntityInputHandler::replace_text_in_range(
                state,
                Some(guard.utf16_range.clone()),
                "",
                window,
                cx,
            );
            state.set_cursor_position(guard.new_cursor, window, cx);
        });

        true
    }

    fn on_move_up_action(
        &mut self,
        _: &gpui_kit::component::input::MoveUp,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let state = self.input_state.read(cx);
        let cursor = state.cursor_position();
        crate::log::trace_debug(format!(
            "editor action MoveUp captured cursor=({}, {}) value_len={}",
            cursor.line,
            cursor.character,
            state.value().len()
        ));

        if cursor.line == 0 {
            crate::log::trace_debug("editor action MoveUp emit PressUpAtFirstLine");
            cx.emit(EditorEvent::PressUpAtFirstLine);
            cx.stop_propagation();
        } else {
            cx.propagate();
        }
    }

    pub fn snapshot(&self, cx: &App) -> EditorSnapshot {
        let state = self.input_state.read(cx);
        let cursor = state.cursor_position();

        EditorSnapshot {
            value: state.value().to_string(),
            cursor_line: cursor.line,
            cursor_char: cursor.character,
        }
    }

    pub fn apply_text_and_cursor(
        &mut self,
        text: impl Into<SharedString>,
        cursor_line: u32,
        cursor_char: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text: SharedString = text.into();
        let text_owned = text.to_string();

        self.mark_programmatic_value_change("apply_text_and_cursor", &text_owned, cx);

        self.input_state.update(cx, move |state, cx| {
            state.set_value(text.clone(), window, cx);
            state.set_cursor_position(
                gpui_kit::component::input::Position {
                    line: cursor_line,
                    character: cursor_char,
                },
                window,
                cx,
            );
        });

        self.last_value = text_owned;
    }

    pub fn apply_cursor(
        &mut self,
        cursor_line: u32,
        cursor_char: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.input_state.update(cx, move |state, cx| {
            state.set_cursor_position(
                gpui_kit::component::input::Position {
                    line: cursor_line,
                    character: cursor_char,
                },
                window,
                cx,
            );
        });
    }

    pub fn open_content_from_rpc(
        &mut self,
        path: PathBuf,
        content: String,
        cursor_line: u32,
        cursor_char: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let language = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("txt")
            .to_string();
        let total_lines = crate::quic_rpc_protocol::content_line_count(&content);
        let anchor_line = rpc_centering_anchor_line(cursor_line, total_lines);

        self.mark_programmatic_value_change("open_content_from_rpc", &content, cx);
        crate::log::trace_debug(format!(
            "editor open_content_from_rpc target_line={} anchor_line={} total_lines={}",
            cursor_line, anchor_line, total_lines
        ));

        self.input_state.update(cx, |state, cx| {
            state.set_highlighter(language, cx);
            state.set_value(content.clone(), window, cx);
            state.set_cursor_position(
                gpui_kit::component::input::Position {
                    line: cursor_line,
                    character: cursor_char,
                },
                window,
                cx,
            );
        });

        if anchor_line != cursor_line {
            let target_line = cursor_line;
            let target_char = cursor_char;
            cx.on_next_frame(window, move |this, window, cx| {
                this.apply_cursor(anchor_line, target_char, window, cx);
                crate::log::trace_debug(format!(
                    "editor rpc centering frame1 anchor_line={} target_line={}",
                    anchor_line, target_line
                ));

                cx.on_next_frame(window, move |this, window, cx| {
                    this.apply_cursor(target_line, target_char, window, cx);
                    crate::log::trace_debug(format!(
                        "editor rpc centering frame2 restore_target_line={target_line}"
                    ));
                });
            });
        }

        self.last_value = content;
        self.current_editing_file_path = Some(path);
    }

    pub fn focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.input_state
            .update(cx, |state, cx| state.focus(window, cx));
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.input_state
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }

    fn on_context_menu_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.button != MouseButton::Right {
            cx.propagate();
            return;
        }

        if self.req_assoc18_editor_input_guard_active {
            cx.propagate();
            return;
        }

        let action_context = self.input_state.read(cx).focus_handle(cx);
        let context_menu_config = self.context_menu_config;
        let has_paste = cx.read_from_clipboard().is_some();
        let menu = PopupMenu::build(window, cx, move |menu, _window, _cx| {
            build_editor_context_menu(menu, action_context, context_menu_config, has_paste)
        });
        let subscription = cx.subscribe_in(&menu, window, {
            move |this, _, _: &DismissEvent, window, cx| {
                this.close_context_menu(window, cx);
            }
        });

        // GPUI Kit 0.7.3 retains an input's selection while its popup has focus.
        // Install the association and focus before the popup's first frame.
        let menu_focus = menu.focus_handle(cx);
        self.input_state.update(cx, |state, cx| {
            state.set_selection_focus(Some(menu_focus.clone()), cx);
        });
        menu_focus.focus(window, cx);
        self.context_menu = Some(menu);
        self.context_menu_position = event.position;
        self.context_menu_subscription = Some(subscription);
        crate::log::trace_debug(format!(
            "req-editor21 custom editor context menu opened go_to_definition={} show_code_actions={}",
            self.context_menu_config.go_to_definition, self.context_menu_config.show_code_actions
        ));
        cx.stop_propagation();
        cx.notify();
    }

    fn close_context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let restore_input_focus = self.context_menu.as_ref().is_some_and(|menu| {
            let focus = menu.focus_handle(cx);
            focus.is_focused(window) || focus.contains_focused(window, cx)
        });
        self.context_menu = None;
        self.context_menu_subscription = None;
        self.input_state.update(cx, |state, cx| {
            state.set_selection_focus(None, cx);
            if restore_input_focus {
                state.focus(window, cx);
            }
        });
        cx.notify();
    }

    pub fn open_file(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let content = match read_editor_text_from_disk(path.as_path()) {
            Ok(content) => content,
            Err(error) => {
                crate::log::trace_debug(format!(
                    "editor open_file read_failed path={} error={error}",
                    path.display()
                ));
                return false;
            }
        };
        crate::log::trace_debug(format!(
            "editor open_file content_loaded path={} bytes={}",
            path.display(),
            content.len()
        ));

        self.install_file_content(&path, content, window, cx);
        true
    }

    pub(crate) fn install_file_content(
        &mut self,
        path: &std::path::Path,
        content: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let language = path
            .extension()
            .and_then(|ext| ext.to_str())
            .unwrap_or("txt")
            .to_string();

        self.mark_programmatic_value_change("open_file", &content, cx);

        self.input_state.update(cx, |state, cx| {
            state.set_highlighter(language, cx);
            state.set_value(content.clone(), window, cx);
            state.set_cursor_position(
                gpui_kit::component::input::Position {
                    line: 0,
                    character: 0,
                },
                window,
                cx,
            );
        });

        self.last_value = content;
    }

    pub fn set_current_editing_file_path(&mut self, path: Option<PathBuf>) {
        self.current_editing_file_path = path;
    }

    pub fn set_req_assoc18_editor_input_guard_active(
        &mut self,
        active: bool,
        cx: &mut Context<Self>,
    ) {
        if self.req_assoc18_editor_input_guard_active == active {
            return;
        }

        self.req_assoc18_editor_input_guard_active = active;
        crate::log::trace_debug(format!(
            "assoc req-assoc18 editor_input_guard active={active}"
        ));
        cx.notify();
    }

    pub fn current_editing_file_path(&self) -> Option<PathBuf> {
        self.current_editing_file_path.clone()
    }
}

impl Render for Papyru2Editor {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let experimental_text_size_px = px(f32::from(cx.theme().font_size) + 0.5);
        let background_rgb_hex = self.ui_color_config.background_rgb_hex;
        let foreground_rgb_hex = self.ui_color_config.foreground_rgb_hex;
        let context_menu_element = self.context_menu.clone().map(|menu| {
            deferred(
                anchored()
                    .snap_to_window_with_margin(px(8.))
                    .anchor(Anchor::TopLeft)
                    .position(self.context_menu_position)
                    .child(
                        div()
                            .font_family(cx.theme().font_family.clone())
                            .cursor_default()
                            .child(menu),
                    ),
            )
            .into_any_element()
        });

        if !self.font_size_logged_once {
            crate::log::trace_debug(format!(
                "req-editor-font-size snapshot component=editor policy={} input_size_variant=medium_default wrapper_text_size=text_sm experimental_text_size_plus_0p5px={:?} mono_font_family={} theme.font_size={:?} theme.mono_font_size={:?} req_colr_background=#{:06x} req_colr_foreground=#{:06x}",
                req_editor_editor_font_size_policy(),
                experimental_text_size_px,
                cx.theme().mono_font_family,
                cx.theme().font_size,
                cx.theme().mono_font_size,
                background_rgb_hex,
                foreground_rgb_hex,
            ));
            self.font_size_logged_once = true;
        }

        div()
            .size_full()
            .bg(crate::app::req_colr_rgb_hex_to_hsla(background_rgb_hex))
            .text_color(crate::app::req_colr_rgb_hex_to_hsla(foreground_rgb_hex))
            .capture_key_down(cx.listener(Self::on_key_down))
            .capture_any_mouse_down(cx.listener(Self::on_context_menu_mouse_down))
            .capture_action(cx.listener(Self::on_backspace_action))
            .on_action(cx.listener(Self::on_backspace_at_line_head))
            .capture_action(cx.listener(Self::on_move_up_action))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(Self::on_spellchecker_editor_mouse_down),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(Self::on_spellchecker_editor_mouse_up),
            )
            .child(
                crate::app::apply_req_editor_shared_text_size(
                    Editor::new(&self.input_state)
                        .disabled(self.req_assoc18_editor_input_guard_active)
                        .appearance(false)
                        .size_full()
                        .font_family(cx.theme().mono_font_family.clone())
                        .text_color(crate::app::req_colr_rgb_hex_to_hsla(foreground_rgb_hex))
                        .when(self.compensate_empty_code_gutter, |this| {
                            this.ml(px(-10.)).mr(px(-10.))
                        }),
                )
                .text_size(experimental_text_size_px),
            )
            .when_some(self.probe.as_ref(), |row, probe| {
                probe.observe(row, self.input_state.clone())
            })
            .children(context_menu_element)
    }
}

#[cfg(test)]
mod association_dispatch_tests {
    use super::{EditorEvent, Papyru2Editor};
    use gpui_kit::{
        AnyWindowHandle, AppContext, Context, Entity, Focusable, Modifiers, MouseButton,
        TestAppContext, VisualTestContext, Window, point, px,
    };
    use std::{cell::Cell, rc::Rc};

    // Exercise the production render tree and dependency keymap. Calling an action
    // handler or manufacturing InputEvent::Change would miss migration regressions.
    struct Fixture {
        window: AnyWindowHandle,
        editor: Entity<Papyru2Editor>,
        transfers: Rc<Cell<usize>>,
        ups: Rc<Cell<usize>>,
        changes: Rc<Cell<usize>>,
        input_changes: Rc<Cell<usize>>,
    }

    impl Fixture {
        fn new(cx: &mut TestAppContext, text: &str, line: u32, character: u32) -> Self {
            cx.update(gpui_kit::init);
            let opening = cx.update(|cx| {
                gpui_kit::open_window(Default::default(), cx, |window, cx| {
                    cx.new(|cx| {
                        Papyru2Editor::new(window, Default::default(), Default::default(), cx)
                    })
                })
            });
            let (window, editor) = cx
                .foreground_executor()
                .block_test(opening)
                .expect("test window");
            let transfers = Rc::new(Cell::new(0));
            let ups = Rc::new(Cell::new(0));
            let changes = Rc::new(Cell::new(0));
            let input_changes = Rc::new(Cell::new(0));
            cx.update(|cx| {
                let input_changes = input_changes.clone();
                let input = editor.read(cx).input_state.clone();
                cx.subscribe(&input, move |_, event, _| {
                    if matches!(event, gpui_kit::component::input::InputEvent::Change) {
                        input_changes.set(input_changes.get() + 1);
                    }
                })
                .detach();
                let transfers = transfers.clone();
                let ups = ups.clone();
                let changes = changes.clone();
                cx.subscribe(&editor, move |_, event, _| match event {
                    EditorEvent::BackspaceAtLineHead => transfers.set(transfers.get() + 1),
                    EditorEvent::PressUpAtFirstLine => ups.set(ups.get() + 1),
                    EditorEvent::UserBufferChanged { .. } => changes.set(changes.get() + 1),
                    _ => {}
                })
                .detach();
            });
            let fixture = Self {
                window,
                editor,
                transfers,
                ups,
                changes,
                input_changes,
            };
            fixture.reset(cx, text, line, character);
            fixture
        }

        fn reset(&self, cx: &mut TestAppContext, text: &str, line: u32, character: u32) {
            self.transfers.set(0);
            self.ups.set(0);
            self.update(cx, |editor, window, cx| {
                editor.set_req_assoc18_editor_input_guard_active(false, cx);
                editor.apply_text_and_cursor(text.to_owned(), line, character, window, cx);
                editor.focus(window, cx);
            });
            cx.run_until_parked();
            assert_eq!(self.transfers.get(), 0, "setup must not transfer");
            self.changes.set(0);
            self.input_changes.set(0);
        }

        fn update<R>(
            &self,
            cx: &mut TestAppContext,
            f: impl FnOnce(&mut Papyru2Editor, &mut Window, &mut Context<Papyru2Editor>) -> R,
        ) -> R {
            cx.update_window(self.window, |_, window, cx| {
                self.editor.update(cx, |editor, cx| f(editor, window, cx))
            })
            .unwrap()
        }

        fn press(&self, cx: &mut TestAppContext, keys: &str) {
            cx.simulate_keystrokes(self.window, keys);
            cx.run_until_parked();
        }

        fn assert_state(&self, cx: &mut TestAppContext, value: &str, line: u32, character: u32) {
            self.update(cx, |editor, window, cx| {
                let snapshot = editor.snapshot(cx);
                assert_eq!(snapshot.value, value);
                assert_eq!(
                    (snapshot.cursor_line, snapshot.cursor_char),
                    (line, character)
                );
                assert!(editor.is_focused(window, cx));
            });
        }
    }

    #[gpui_kit::test]
    fn editor_context_menu_retains_selection_and_restores_focus(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "hello world", 0, 0);
        fixture.update(cx, |editor, _window, cx| {
            editor.input_state.update(cx, |state, cx| {
                state.set_selected_range(0..5, cx);
            });
        });
        let mut visual = VisualTestContext::from_window(fixture.window, cx);
        visual.simulate_mouse_down(
            point(px(20.), px(20.)),
            MouseButton::Right,
            Modifiers::none(),
        );
        fixture.update(cx, |editor, window, cx| {
            let menu = editor
                .context_menu
                .as_ref()
                .expect("rendered right-click menu");
            assert!(menu.focus_handle(cx).is_focused(window));
            let state = editor.input_state.read(cx);
            assert_eq!(state.selected_range(), 0..5);
            assert!(state.has_selection_focus(window, cx));
        });
        fixture.press(cx, "escape");
        fixture.update(cx, |editor, window, cx| {
            assert!(editor.context_menu.is_none());
            assert!(editor.is_focused(window, cx));
            assert_eq!(editor.input_state.read(cx).selected_range(), 0..5);
        });
    }

    #[gpui_kit::test]
    fn editor_context_menu_respects_focus_moved_elsewhere(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "hello world", 0, 0);
        let mut visual = VisualTestContext::from_window(fixture.window, cx);
        visual.simulate_mouse_down(
            point(px(20.), px(20.)),
            MouseButton::Right,
            Modifiers::none(),
        );
        let other_focus = fixture.update(cx, |editor, window, cx| {
            assert!(editor.context_menu.is_some());
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            focus
        });
        cx.update_window(fixture.window, |_, window, cx| window.draw(cx).clear(cx))
            .unwrap();
        fixture.update(cx, |editor, window, cx| {
            assert!(
                other_focus.is_focused(window),
                "render must not steal focus"
            );
            editor.close_context_menu(window, cx);
            assert!(
                other_focus.is_focused(window),
                "dismiss must not steal focus"
            );
            assert!(!editor.input_state.read(cx).has_selection_focus(window, cx));
        });
    }

    #[gpui_kit::test]
    fn editor_context_menu_disabled_editor_does_not_open(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "hello world", 0, 0);
        fixture.update(cx, |editor, _window, cx| {
            editor.set_req_assoc18_editor_input_guard_active(true, cx);
        });
        cx.run_until_parked();
        let mut visual = VisualTestContext::from_window(fixture.window, cx);
        visual.simulate_mouse_down(
            point(px(20.), px(20.)),
            MouseButton::Right,
            Modifiers::none(),
        );
        fixture.update(cx, |editor, _window, _cx| {
            assert!(editor.context_menu.is_none())
        });
    }

    #[gpui_kit::test]
    fn assoc_dispatch_req2_first_backspace_emits_once_with_unchanged_buffer(
        cx: &mut TestAppContext,
    ) {
        let fixture = Fixture::new(cx, "ghijkl\nxyz", 0, 0);
        fixture.press(cx, "backspace");
        assert_eq!(
            fixture.transfers.get(),
            1,
            "first Backspace must transfer once; native Change notifications={}",
            fixture.input_changes.get(),
        );
        assert_eq!(fixture.changes.get(), 0);
        fixture.assert_state(cx, "ghijkl\nxyz", 0, 0);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_req14_empty_editor_first_backspace_emits_once(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "", 0, 0);
        fixture.press(cx, "backspace");
        assert_eq!(
            fixture.transfers.get(),
            1,
            "first Backspace must transfer once; native Change notifications={}",
            fixture.input_changes.get(),
        );
        assert_eq!(fixture.changes.get(), 0);
        fixture.assert_state(cx, "", 0, 0);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_req4_req12_req17_head_cases(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "", 0, 0);
        for value in [
            "は世界\n大好き",
            "한글\n中文",
            "🙂文\n尾",
            "\nxyz",
            "\n\n",
            "abc",
        ] {
            fixture.reset(cx, value, 0, 0);
            fixture.press(cx, "backspace");
            assert_eq!(fixture.transfers.get(), 1, "first Backspace: {value:?}");
            assert_eq!(fixture.changes.get(), 0);
            fixture.assert_state(cx, value, 0, 0);
            fixture.press(cx, "backspace");
            assert_eq!(fixture.transfers.get(), 2, "one event per press");
        }
    }

    #[gpui_kit::test]
    fn assoc_dispatch_native_delete_then_head_then_undo(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "は世界", 0, 1);
        fixture.press(cx, "backspace");
        assert_eq!(
            fixture.transfers.get(),
            0,
            "deletion landing at origin must not transfer"
        );
        assert_eq!(fixture.changes.get(), 1);
        fixture.assert_state(cx, "世界", 0, 0);
        fixture.press(cx, "backspace");
        assert_eq!(
            fixture.transfers.get(),
            1,
            "next press at origin must transfer"
        );
        #[cfg(target_os = "macos")]
        fixture.press(cx, "cmd-z");
        #[cfg(not(target_os = "macos"))]
        fixture.press(cx, "ctrl-z");
        fixture.assert_state(cx, "は世界", 0, 1);
        assert_eq!(fixture.transfers.get(), 1, "undo is not Backspace");
    }

    #[gpui_kit::test]
    fn assoc_dispatch_reverse_selection_at_origin_deletes_natively(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "abc\nxyz", 0, 3);
        fixture.press(cx, "shift-left shift-left shift-left");
        fixture.press(cx, "backspace");
        assert_eq!(fixture.transfers.get(), 0);
        assert_eq!(fixture.changes.get(), 1);
        fixture.assert_state(cx, "\nxyz", 0, 0);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_second_line_backspace_joins_natively(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "abc\nxyz", 1, 0);
        fixture.press(cx, "backspace");
        assert_eq!(fixture.transfers.get(), 0);
        assert_eq!(fixture.changes.get(), 1);
        fixture.assert_state(cx, "abcxyz", 0, 3);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_unrelated_noop_change_never_transfers(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "abc\nxyz", 0, 0);
        fixture.update(cx, |editor, _, cx| {
            // A Change notification carries no evidence of which key caused it.
            editor.input_state.update(cx, |_, cx| {
                cx.emit(gpui_kit::component::input::InputEvent::Change);
            });
        });
        cx.run_until_parked();
        assert_eq!(fixture.transfers.get(), 0);
        assert_eq!(fixture.changes.get(), 0);
        fixture.assert_state(cx, "abc\nxyz", 0, 0);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_disabled_editor_never_transfers(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "", 0, 0);
        fixture.update(cx, |editor, _, cx| {
            editor.set_req_assoc18_editor_input_guard_active(true, cx);
        });
        fixture.press(cx, "backspace");
        assert_eq!(fixture.transfers.get(), 0);
        assert_eq!(fixture.changes.get(), 0);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_search_input_backspace_never_transfers(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "abc\nxyz", 0, 0);
        #[cfg(target_os = "macos")]
        fixture.press(cx, "cmd-f");
        #[cfg(not(target_os = "macos"))]
        fixture.press(cx, "ctrl-f");
        fixture.update(cx, |editor, window, cx| {
            assert!(
                !editor.is_focused(window, cx),
                "search must own keyboard focus"
            );
        });
        fixture.press(cx, "backspace");
        assert_eq!(fixture.transfers.get(), 0);
        assert_eq!(fixture.changes.get(), 0);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_programmatic_noop_then_first_backspace(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "", 0, 0);
        fixture.update(cx, |editor, window, cx| {
            editor.apply_text_and_cursor("", 0, 0, window, cx);
        });
        cx.run_until_parked();
        assert_eq!(fixture.transfers.get(), 0);
        fixture.press(cx, "backspace");
        assert_eq!(fixture.transfers.get(), 1);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_emoji_and_checkbox_deletion_remain_local(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "", 0, 0);
        for (before, column, after, after_column) in [("a🙂", 2, "a", 1), ("- □", 3, "- ", 2)] {
            fixture.reset(cx, before, 0, column);
            fixture.press(cx, "backspace");
            assert_eq!(fixture.transfers.get(), 0);
            assert_eq!(fixture.changes.get(), 1);
            fixture.assert_state(cx, after, 0, after_column);
        }
    }

    #[gpui_kit::test]
    fn assoc_dispatch_other_delete_actions_at_origin_do_not_transfer(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "", 0, 0);
        fixture.press(cx, "delete");
        #[cfg(target_os = "macos")]
        fixture.press(cx, "alt-backspace");
        #[cfg(not(target_os = "macos"))]
        fixture.press(cx, "ctrl-backspace");
        assert_eq!(fixture.transfers.get(), 0);
        fixture.assert_state(cx, "", 0, 0);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_up_at_first_line_emits_once(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "は世界\n大好き", 0, 2);
        fixture.press(cx, "up");
        assert_eq!(fixture.ups.get(), 1);
        assert_eq!(fixture.transfers.get(), 0);
        assert_eq!(fixture.changes.get(), 0);
        fixture.assert_state(cx, "は世界\n大好き", 0, 2);
    }

    #[gpui_kit::test]
    fn assoc_dispatch_up_from_second_line_is_native_until_boundary(cx: &mut TestAppContext) {
        let fixture = Fixture::new(cx, "abcdef\nuvwxyz", 1, 2);
        fixture.press(cx, "up");
        assert_eq!(fixture.ups.get(), 0);
        fixture.assert_state(cx, "abcdef\nuvwxyz", 0, 2);
        fixture.press(cx, "up");
        assert_eq!(fixture.ups.get(), 1);
        assert_eq!(fixture.changes.get(), 0);
    }
}

#[cfg(test)]
mod tests {
    use super::read_editor_text_from_disk;
    use crate::file_update_handler::{
        EditorAutoSavePayload, FileWorkflowEventDispatcher, SinglelineCreateFileWorkflow,
    };
    use std::{
        fs,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    fn new_temp_root(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        path.push(format!(
            "gpui_papyru2_editor_{name}_{}_{}",
            std::process::id(),
            stamp
        ));
        fs::create_dir_all(&path).expect("create temp root");
        path
    }

    fn remove_temp_root(path: &Path) {
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn qsrv_editor_test1_rpc_anchor_moves_target_toward_viewport_center() {
        // target line 30 (0-based 29) in a large file should apply centering anchor offset.
        let anchor = super::rpc_centering_anchor_line(29, 100);
        assert_eq!(anchor, 38);
    }

    #[test]
    fn qsrv_editor_test2_rpc_anchor_keeps_target_for_short_files() {
        // Requirement: when file has fewer lines than half viewport estimate, no offset adjustment.
        let anchor = super::rpc_centering_anchor_line(3, 5);
        assert_eq!(anchor, 3);
    }

    #[test]
    fn qsrv_editor_test3_rpc_anchor_clamps_to_last_line() {
        let anchor = super::rpc_centering_anchor_line(98, 100);
        assert_eq!(anchor, 99);
    }

    #[test]
    fn editor_may28_test1_programmatic_noop_open_does_not_suppress_next_user_paste() {
        let mut pending_marker = Some("stale-marker".to_string());

        let update = super::set_programmatic_change_marker(&mut pending_marker, "", "");

        assert_eq!(
            update,
            super::ProgrammaticChangeMarkerUpdate::ClearedNoValueChange
        );
        assert_eq!(pending_marker, None);

        let pasted_text = "fileB\nfileB\n\nfileB\nfileB";
        assert_eq!(
            super::take_programmatic_change_event_match(&mut pending_marker, pasted_text),
            super::ProgrammaticChangeEventMatch::NoMarker
        );
    }

    #[test]
    fn editor_may28_test2_programmatic_value_change_is_still_suppressed() {
        let mut pending_marker = None;

        let update = super::set_programmatic_change_marker(&mut pending_marker, "fileA", "fileB");

        assert_eq!(update, super::ProgrammaticChangeMarkerUpdate::Armed);
        assert_eq!(pending_marker.as_deref(), Some("fileB"));
        assert_eq!(
            super::take_programmatic_change_event_match(&mut pending_marker, "fileB"),
            super::ProgrammaticChangeEventMatch::Matched
        );
        assert_eq!(pending_marker, None);
    }

    #[test]
    fn editor_may28_test3_marker_mismatch_is_treated_as_user_change() {
        let mut pending_marker = Some(String::new());
        let pasted_text = "fileB\nfileB\n\nfileB\nfileB";

        assert_eq!(
            super::take_programmatic_change_event_match(&mut pending_marker, pasted_text),
            super::ProgrammaticChangeEventMatch::Mismatched { expected_len: 0 }
        );
        assert_eq!(pending_marker, None);
    }

    #[test]
    fn ftr_test37_req_ftr16_selection_reads_file_content_for_editor_sync() {
        let root = new_temp_root("ftr_test37");
        let selected_path = root.join("fileA.txt");
        fs::write(&selected_path, "alpha\nbeta").expect("seed selected file");

        let loaded = read_editor_text_from_disk(selected_path.as_path())
            .expect("read selected file for editor sync");
        assert_eq!(loaded, "alpha\nbeta");

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test38_req_ftr16_selection_reads_utf8_file_content_losslessly() {
        let root = new_temp_root("ftr_test38");
        let selected_path = root.join("multibyte.txt");
        let expected = "テスト🙂\n二行目";
        fs::write(&selected_path, expected).expect("seed utf8 selected file");

        let loaded = read_editor_text_from_disk(selected_path.as_path())
            .expect("read utf8 selected file for editor sync");
        assert_eq!(loaded, expected);

        remove_temp_root(root.as_path());
    }

    #[test]
    fn editor16_test1_narrow_box_guard_matches_box_after_cursor() {
        let cursor = gpui_kit::component::input::Position {
            line: 0,
            character: 3,
        };

        let guard = super::narrow_box_backspace_guard("backspace", false, "- □", &cursor, false)
            .expect("box guard");

        assert_eq!(guard.byte_range, 2..5);
        assert_eq!(guard.utf16_range, 2..3);
        assert_eq!(guard.new_cursor.line, 0);
        assert_eq!(guard.new_cursor.character, 2);
    }

    #[test]
    fn editor16_test2_narrow_box_guard_rejects_normal_ascii() {
        let cursor = gpui_kit::component::input::Position {
            line: 0,
            character: 3,
        };

        assert!(
            super::narrow_box_backspace_guard("backspace", false, "- a", &cursor, false).is_none()
        );
    }

    #[test]
    fn editor16_test3_narrow_box_guard_rejects_emoji_and_cjk_text() {
        let emoji_cursor = gpui_kit::component::input::Position {
            line: 0,
            character: 2,
        };
        let cjk_cursor = gpui_kit::component::input::Position {
            line: 0,
            character: 3,
        };

        assert!(
            super::narrow_box_backspace_guard("backspace", false, "a🙂", &emoji_cursor, false,)
                .is_none()
        );
        assert!(
            super::narrow_box_backspace_guard("backspace", false, "日本語", &cjk_cursor, false,)
                .is_none()
        );
    }

    #[test]
    fn editor16_test4_narrow_box_guard_rejects_selection_modified_key_and_delete() {
        let cursor = gpui_kit::component::input::Position {
            line: 0,
            character: 3,
        };

        assert!(
            super::narrow_box_backspace_guard("backspace", false, "- □", &cursor, true).is_none()
        );
        assert!(
            super::narrow_box_backspace_guard("backspace", true, "- □", &cursor, false).is_none()
        );
        assert!(
            super::narrow_box_backspace_guard("delete", false, "- □", &cursor, false).is_none()
        );
    }

    #[test]
    fn editor16_test5_narrow_box_guard_rejects_line_head_association_and_trailing_space() {
        let origin_cursor = gpui_kit::component::input::Position {
            line: 0,
            character: 0,
        };
        let trailing_space_cursor = gpui_kit::component::input::Position {
            line: 0,
            character: 4,
        };

        assert!(
            super::narrow_box_backspace_guard("backspace", false, "abc", &origin_cursor, false,)
                .is_none()
        );
        assert!(
            super::narrow_box_backspace_guard(
                "backspace",
                false,
                "- □ ",
                &trailing_space_cursor,
                false,
            )
            .is_none()
        );
    }

    #[test]
    fn editor16_test6_narrow_box_guard_matches_crlf_and_cr_second_line() {
        for value in ["head\r\n- □\r\ntail", "head\r- □\rtail"] {
            for character in [3, 4] {
                let cursor = gpui_kit::component::input::Position { line: 1, character };
                let box_start = value.find('□').expect("box char");
                let guard =
                    super::narrow_box_backspace_guard("backspace", false, value, &cursor, false)
                        .expect("box guard with CR line endings");

                assert_eq!(guard.byte_range, box_start..box_start + '□'.len_utf8());
                assert_eq!(
                    guard.utf16_range,
                    value[..box_start].encode_utf16().count()
                        ..value[..box_start].encode_utf16().count() + 1
                );
                assert_eq!(guard.new_cursor.line, 1);
                assert_eq!(guard.new_cursor.character, 2);
            }
        }
    }

    #[test]
    fn ftr_test39_req_ftr16_selected_file_edit_save_updates_selected_path_not_stale_buffer() {
        let root = new_temp_root("ftr_test39");
        let path_a = root.join("fileA.txt");
        let path_b = root.join("fileB.txt");
        fs::write(&path_a, "A-old").expect("seed fileA");
        fs::write(&path_b, "B-old").expect("seed fileB");

        // Simulate editor currently having stale text from previously edited file A.
        let stale_text_from_previous_file = "A-stale";
        let dispatcher = FileWorkflowEventDispatcher::new();
        let workflow = SinglelineCreateFileWorkflow::with_dispatcher(dispatcher.clone());
        workflow.set_edit_from_open_file(path_a.clone());
        let flushed = workflow
            .flush_editor_content_in_edit(stale_text_from_previous_file, root.as_path())
            .expect("flush stale fileA content before selection switch");
        assert!(flushed);
        let path_a_after_flush = workflow
            .current_edit_path()
            .expect("current fileA path after pre-switch flush");

        // File-tree selection must load fileB content into editor and move edit context to fileB.
        let loaded_selected_text =
            read_editor_text_from_disk(path_b.as_path()).expect("load selected fileB content");
        assert_eq!(loaded_selected_text, "B-old");
        workflow.set_edit_from_open_file(path_b.clone());

        let saved = workflow
            .try_autosave_in_edit(EditorAutoSavePayload {
                user_document_dir: root.clone(),
                current_path: path_b.clone(),
                editor_text: format!("{loaded_selected_text}\nB-new"),
            })
            .expect("autosave edited selected file");
        assert!(saved);
        let path_b_after_save = workflow
            .current_edit_path()
            .expect("current fileB path after autosave");

        assert_eq!(
            fs::read_to_string(&path_a_after_flush).expect("read fileA after switch"),
            "A-stale"
        );
        assert_eq!(
            fs::read_to_string(&path_b_after_save).expect("read fileB after selected-file save"),
            "B-old\nB-new"
        );

        dispatcher.shutdown();
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test43_req_ftr16_regression_content_sync_path_remains_available() {
        let root = new_temp_root("ftr_test43");
        let selected_path = root.join("selected.txt");
        fs::write(&selected_path, "line-a\nline-b\n").expect("seed selected file");

        let loaded =
            read_editor_text_from_disk(selected_path.as_path()).expect("read selected file text");
        assert_eq!(loaded, "line-a\nline-b\n");

        remove_temp_root(root.as_path());
    }

    #[test]
    fn editor21_test6_context_menu_labels_default_to_base_items_only() {
        let labels =
            super::req_editor_context_menu_labels(&crate::app::EditorContextMenuConfig::default());

        assert_eq!(labels, vec!["Cut", "Copy", "Paste", "Select All"]);
    }

    #[test]
    fn editor21_test7_context_menu_labels_follow_optional_switches() {
        let labels = super::req_editor_context_menu_labels(&crate::app::EditorContextMenuConfig {
            go_to_definition: true,
            show_code_actions: false,
        });
        assert_eq!(
            labels,
            vec!["Go to Definition", "Cut", "Copy", "Paste", "Select All"]
        );

        let labels = super::req_editor_context_menu_labels(&crate::app::EditorContextMenuConfig {
            go_to_definition: false,
            show_code_actions: true,
        });
        assert_eq!(
            labels,
            vec!["Show Code Actions", "Cut", "Copy", "Paste", "Select All"]
        );

        let labels = super::req_editor_context_menu_labels(&crate::app::EditorContextMenuConfig {
            go_to_definition: true,
            show_code_actions: true,
        });
        assert_eq!(
            labels,
            vec![
                "Go to Definition",
                "Show Code Actions",
                "Cut",
                "Copy",
                "Paste",
                "Select All"
            ]
        );
    }
}

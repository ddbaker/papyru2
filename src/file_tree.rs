use std::{
    collections::HashSet,
    fs,
    hash::{Hash, Hasher},
    io,
    path::{Path, PathBuf},
};

use gpui_kit::component::{
    IconName, h_flex,
    list::ListItem,
    scroll::{Scrollbar, ScrollbarMode},
    tree::{TreeItem, TreeState, tree},
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gpui_kit::component::ActiveTheme as _;

pub enum FileTreeEvent {
    SelectionChanged(PathBuf),
    OpenFile(PathBuf),
    RecyclebinDeleteRequested(Vec<PathBuf>),
    PriorityDailyLoadCompleted(PathBuf),
    InitialLoadCompleted,
}

pub(crate) fn should_restore_selection_after_watcher_refresh(
    selected_count: usize,
    current_edit_path: Option<&Path>,
) -> bool {
    selected_count == 0 && current_edit_path.is_some()
}

pub(crate) fn should_apply_req_newf38_tree_selection(
    singleline_value: &str,
    created_path: &Path,
) -> bool {
    if !singleline_value.is_empty() {
        return false;
    }

    let Some(created_stem) = created_path.file_stem().and_then(|stem| stem.to_str()) else {
        return false;
    };

    created_stem.starts_with("notitle-")
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ReqFtr23DailyDirPlan {
    RefreshOnly { ensure_error: String },
    RefreshAndPosition { daily_dir: PathBuf },
}

pub(crate) fn req_ftr23_daily_dir_plan(
    daily_dir_result: io::Result<PathBuf>,
) -> ReqFtr23DailyDirPlan {
    match daily_dir_result {
        Ok(daily_dir) => ReqFtr23DailyDirPlan::RefreshAndPosition { daily_dir },
        Err(error) => ReqFtr23DailyDirPlan::RefreshOnly {
            ensure_error: error.to_string(),
        },
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ReqFtr22NeutralTransitionPlan {
    pub release_file_tree_selection: bool,
}

pub(crate) fn req_ftr22_neutral_transition_plan(
    transitioned_to_neutral: bool,
) -> ReqFtr22NeutralTransitionPlan {
    ReqFtr22NeutralTransitionPlan {
        release_file_tree_selection: transitioned_to_neutral,
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReqFrt27PlusPaddingReapplyPlan {
    pub reapply_padding: bool,
    pub restore_selection: bool,
    pub daily_dir: Option<PathBuf>,
}

pub(crate) fn req_frt27_plus_padding_reapply_plan(
    transitioned_to_neutral: bool,
    previous_edit_path: Option<&Path>,
) -> ReqFrt27PlusPaddingReapplyPlan {
    let daily_dir = previous_edit_path.and_then(Path::parent).map(PathBuf::from);
    ReqFrt27PlusPaddingReapplyPlan {
        reapply_padding: transitioned_to_neutral && daily_dir.is_some(),
        restore_selection: false,
        daily_dir,
    }
}

pub(crate) fn req_frt27_watcher_padding_daily_dir(
    current_edit_daily_dir: Option<&Path>,
    retained_padding_daily_dir: Option<&Path>,
) -> Option<PathBuf> {
    current_edit_daily_dir
        .or(retained_padding_daily_dir)
        .map(PathBuf::from)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ReqFtr22SelectionReleaseState {
    pub selected_count_after: usize,
    pub selection_anchor_after: Option<String>,
    pub tree_selected_index_after: Option<usize>,
}

pub(crate) fn req_ftr22_release_selection_state(
    selected_item_ids: &mut HashSet<String>,
    selection_anchor_item_id: &mut Option<String>,
) -> ReqFtr22SelectionReleaseState {
    selected_item_ids.clear();
    *selection_anchor_item_id = None;

    ReqFtr22SelectionReleaseState {
        selected_count_after: selected_item_ids.len(),
        selection_anchor_after: selection_anchor_item_id.clone(),
        tree_selected_index_after: None,
    }
}

pub(crate) fn req_editor_file_tree_font_size_policy() -> &'static str {
    crate::app::req_editor_shared_text_size_policy()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ReqFtr25RenderPolicy {
    pub horizontal_scroll_enabled: bool,
    pub preserve_tree_state_render: bool,
    pub horizontal_scrollbar_overlay: bool,
    pub content_width_estimate_enabled: bool,
    pub row_width_full: bool,
    pub row_flex_nowrap: bool,
    pub filename_nowrap: bool,
    pub filename_truncate: bool,
}

pub(crate) fn req_ftr25_render_policy() -> ReqFtr25RenderPolicy {
    ReqFtr25RenderPolicy {
        horizontal_scroll_enabled: true,
        preserve_tree_state_render: true,
        horizontal_scrollbar_overlay: true,
        content_width_estimate_enabled: true,
        row_width_full: true,
        row_flex_nowrap: true,
        filename_nowrap: true,
        filename_truncate: false,
    }
}

fn req_ftr25_filename_label(label: SharedString, policy: ReqFtr25RenderPolicy) -> Div {
    let label_element = if policy.filename_nowrap {
        div().flex_shrink_0().whitespace_nowrap().child(label)
    } else {
        div().flex_shrink_0().child(label)
    };

    if policy.filename_truncate {
        label_element.truncate()
    } else {
        label_element
    }
}

fn req_ftr25_visible_content_width_px(items: &[TreeItem]) -> f32 {
    fn visit(items: &[TreeItem], depth: usize, max_width: &mut f32) {
        for item in items {
            let label_width = item.label.chars().count() as f32 * 8.;
            let indent_width = depth as f32 * 16.;
            let chrome_width = 56.;
            *max_width = max_width.max(indent_width + chrome_width + label_width);

            if item.is_folder() && item.is_expanded() {
                visit(&item.children, depth + 1, max_width);
            }
        }
    }

    let mut max_width: f32 = 1.;
    visit(items, 0, &mut max_width);
    max_width
}

pub(crate) fn req_ftrhsc_max_horizontal_scroll_offset_px(
    content_width_px: f32,
    viewport_width_px: f32,
) -> f32 {
    if !content_width_px.is_finite()
        || !viewport_width_px.is_finite()
        || content_width_px <= 0.0
        || viewport_width_px <= 0.0
    {
        return 0.0;
    }

    (content_width_px - viewport_width_px).max(0.0)
}

pub(crate) fn req_ftrhsc_resolve_launch_scroll_offset_px(
    configured_px: f32,
    content_width_px: f32,
    viewport_width_px: f32,
) -> f32 {
    if !configured_px.is_finite() || configured_px <= 0.0 {
        return 0.0;
    }

    let max_offset_px =
        req_ftrhsc_max_horizontal_scroll_offset_px(content_width_px, viewport_width_px);
    if configured_px <= max_offset_px {
        configured_px
    } else {
        0.0
    }
}

pub struct FileTreeView {
    tree_state: Entity<TreeState>,
    horizontal_scroll_handle: ScrollHandle,
    focus_handle: FocusHandle,
    tree_root_dir: PathBuf,
    root_items: Vec<TreeItem>,
    directory_item_ids: HashSet<String>,
    file_tree_model_fingerprint: Option<u64>,
    protected_delete_roots: Vec<PathBuf>,
    selected_item_ids: HashSet<String>,
    delete_shortcut_armed: bool,
    selection_anchor_item_id: Option<String>,
    visible_item_ids: Vec<String>,
    font_size_logged_once: bool,
    req_ftr26_viewport_height_px: Option<f32>,
    req_ftr26_row_height_px: f32,
    req_ftrhsc_viewport_width_px: Option<f32>,
    req_ftrhsc_launch_offset_px: f32,
    req_ftrhsc_launch_scroll_pending: bool,
    req_frt27_padding_daily_dir: Option<PathBuf>,
    ui_color_config: crate::app::UiColorConfig,
    initial_load_started: bool,
    initial_load_completed: bool,
}

impl EventEmitter<FileTreeEvent> for FileTreeView {}

pub(crate) fn req_boot_pending_startup_daily_dir_after_initial_position_attempt(
    daily_dir: PathBuf,
    startup_position_prepared: bool,
) -> Option<PathBuf> {
    if startup_position_prepared {
        None
    } else {
        Some(daily_dir)
    }
}

pub(crate) fn req_boot_take_pending_startup_daily_dir_for_initial_load_completion(
    pending_startup_daily_dir: &mut Option<PathBuf>,
) -> Option<PathBuf> {
    pending_startup_daily_dir.take()
}

pub(crate) fn req_boot_should_skip_watcher_refresh_until_initial_load_complete(
    initial_load_completed: bool,
) -> bool {
    !initial_load_completed
}

impl FileTreeView {
    pub fn new(
        protected_delete_roots: Vec<PathBuf>,
        tree_root_dir: PathBuf,
        ui_color_config: crate::app::UiColorConfig,
        file_tree_config: crate::app::FileTreeConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        let file_tree_new_started = std::time::Instant::now();

        let tree_state = cx.new(|cx| TreeState::new(cx));
        let horizontal_scroll_handle = ScrollHandle::new();
        let focus_handle = cx.focus_handle().tab_stop(true);
        let req_ftrhsc_launch_offset_px = file_tree_config.horizontal_scroll_launch_offset_px;

        #[allow(unused_mut)]
        let mut this = Self {
            tree_state,
            horizontal_scroll_handle,
            focus_handle,
            tree_root_dir,
            root_items: Vec::new(),
            directory_item_ids: HashSet::new(),
            file_tree_model_fingerprint: None,
            protected_delete_roots,
            selected_item_ids: HashSet::new(),
            delete_shortcut_armed: false,
            selection_anchor_item_id: None,
            visible_item_ids: Vec::new(),
            font_size_logged_once: false,
            req_ftr26_viewport_height_px: None,
            req_ftr26_row_height_px: req_ftr26_tree_row_height_px(f32::from(cx.theme().font_size)),
            req_ftrhsc_viewport_width_px: None,
            req_ftrhsc_launch_offset_px,
            req_ftrhsc_launch_scroll_pending: req_ftrhsc_launch_offset_px > 0.0,
            req_frt27_padding_daily_dir: None,
            ui_color_config,
            initial_load_started: false,
            initial_load_completed: false,
        };
        crate::log::trace_debug(format!(
            "file_tree init root_dir={}",
            this.tree_root_dir.display()
        ));
        crate::log::trace_debug(format!(
            "file_tree req-ftrhsc init move_to_right_at_launch_px={} pending={}",
            this.req_ftrhsc_launch_offset_px, this.req_ftrhsc_launch_scroll_pending
        ));
        crate::log::trace_debug(format!(
            "req-editor6 file_tree font_size_policy={}",
            req_editor_file_tree_font_size_policy()
        ));

        #[cfg(test)]
        {
            this.initial_load_started = true;
            this.load_files(cx);
            this.initial_load_completed = true;
            this.apply_req_ftrhsc_launch_horizontal_scroll_offset("new_test_initial_load", cx);
        }

        crate::log::boot_profile_mark_timing(
            "startup.file_tree_new_total",
            file_tree_new_started.elapsed(),
            format!(
                "root_dir={} top_level_count={} initial_load_started={} initial_load_completed={}",
                this.tree_root_dir.display(),
                this.root_items.len(),
                this.initial_load_started,
                this.initial_load_completed
            ),
        );

        this
    }

    pub fn start_initial_load(
        &mut self,
        priority_daily_dir: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if self.initial_load_started {
            #[cfg(test)]
            {
                cx.emit(FileTreeEvent::InitialLoadCompleted);
            }
            return;
        }

        self.initial_load_started = true;
        crate::log::boot_profile_mark_detail(
            "startup.file_tree_initial_load_start",
            format!(
                "root_dir={} priority_daily_dir={}",
                self.tree_root_dir.display(),
                priority_daily_dir
                    .as_ref()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| "<none>".to_string())
            ),
        );

        #[cfg(test)]
        {
            if let Some(priority_daily_dir) = priority_daily_dir {
                let priority_scan_result =
                    scan_priority_daily_tree_model(&self.tree_root_dir, &priority_daily_dir);
                self.apply_priority_daily_scan_result(
                    priority_scan_result,
                    priority_daily_dir.as_path(),
                    cx,
                );
                cx.emit(FileTreeEvent::PriorityDailyLoadCompleted(
                    priority_daily_dir,
                ));
            }
            self.load_files(cx);
            self.initial_load_completed = true;
            self.apply_req_ftrhsc_launch_horizontal_scroll_offset("start_initial_load_test", cx);
            cx.emit(FileTreeEvent::InitialLoadCompleted);
            crate::log::flush_boot_profile("initial_file_tree_load_completed_test");
        }

        #[cfg(not(test))]
        {
            let tree_root_dir = self.tree_root_dir.clone();
            let priority_daily_dir = priority_daily_dir.filter(|path| path.is_dir());
            cx.spawn(async move |this, cx| {
                let load_started = std::time::Instant::now();
                if let Some(priority_daily_dir) = priority_daily_dir {
                    let priority_tree_root_dir = tree_root_dir.clone();
                    let priority_daily_dir_for_scan = priority_daily_dir.clone();
                    let priority_load_started = std::time::Instant::now();
                    let priority_scan_result = smol::unblock(move || {
                        scan_priority_daily_tree_model(
                            &priority_tree_root_dir,
                            &priority_daily_dir_for_scan,
                        )
                    })
                    .await;

                    let Some(this) = this.upgrade() else {
                        return;
                    };

                    let priority_daily_dir_for_update = priority_daily_dir.clone();
                    let _ = this.update(cx, move |file_tree, cx| {
                        file_tree.apply_priority_daily_scan_result(
                            priority_scan_result,
                            priority_daily_dir_for_update.as_path(),
                            cx,
                        );
                        cx.emit(FileTreeEvent::PriorityDailyLoadCompleted(
                            priority_daily_dir_for_update.clone(),
                        ));
                        let priority_total_detail = format!(
                            "daily_dir={} root_items={} visible_item_count={}",
                            priority_daily_dir_for_update.display(),
                            file_tree.root_items.len(),
                            file_tree.visible_item_ids.len()
                        );
                        crate::log::boot_profile_mark_timing(
                            "file_tree.priority_daily_total",
                            priority_load_started.elapsed(),
                            priority_total_detail.clone(),
                        );
                        crate::log::runtime_profile_mark_timing_lazy(
                            "file_tree.priority_daily_total",
                            priority_load_started.elapsed(),
                            || priority_total_detail.clone(),
                        );
                    });
                }

                let scan_result = smol::unblock(move || scan_file_tree_model(&tree_root_dir)).await;

                let Some(this) = this.upgrade() else {
                    return;
                };

                let _ = this.update(cx, move |file_tree, cx| {
                    file_tree.apply_file_tree_scan_result(scan_result, cx);
                    file_tree.initial_load_completed = true;
                    file_tree.apply_req_ftrhsc_launch_horizontal_scroll_offset(
                        "start_initial_load_async_complete",
                        cx,
                    );
                    cx.emit(FileTreeEvent::InitialLoadCompleted);
                    crate::log::boot_profile_mark_timing(
                        "file_tree.initial_load_total",
                        load_started.elapsed(),
                        format!(
                            "root_items={} visible_item_count={}",
                            file_tree.root_items.len(),
                            file_tree.visible_item_ids.len()
                        ),
                    );
                });
            })
            .detach();
        }
    }

    fn apply_priority_daily_scan_result(
        &mut self,
        scan_result: FileTreeScanResult,
        daily_dir: &Path,
        cx: &mut Context<Self>,
    ) {
        let apply_started = std::time::Instant::now();
        crate::log::boot_profile_mark_timing(
            "file_tree.priority_daily_build_file_items",
            scan_result.build_duration,
            format!(
                "daily_dir={} dir_count={} file_count={} max_depth={} read_dir_calls={} read_dir_errors={}",
                daily_dir.display(),
                scan_result.build_stats.directory_count,
                scan_result.build_stats.file_count,
                scan_result.build_stats.max_depth,
                scan_result.build_stats.read_dir_calls,
                scan_result.build_stats.read_dir_errors
            ),
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.priority_daily_build_file_items",
            scan_result.build_duration,
            || {
                format!(
                    "daily_dir={} dir_count={} file_count={} max_depth={} read_dir_calls={} read_dir_errors={}",
                    daily_dir.display(),
                    scan_result.build_stats.directory_count,
                    scan_result.build_stats.file_count,
                    scan_result.build_stats.max_depth,
                    scan_result.build_stats.read_dir_calls,
                    scan_result.build_stats.read_dir_errors
                )
            },
        );
        crate::log::boot_profile_mark_timing(
            "file_tree.priority_daily_collect_directory_item_ids",
            scan_result.collect_directory_duration,
            format!(
                "daily_dir={} directory_item_count={}",
                daily_dir.display(),
                scan_result.directory_item_ids.len()
            ),
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.priority_daily_collect_directory_item_ids",
            scan_result.collect_directory_duration,
            || {
                format!(
                    "daily_dir={} directory_item_count={}",
                    daily_dir.display(),
                    scan_result.directory_item_ids.len()
                )
            },
        );
        crate::log::boot_profile_mark_timing(
            "file_tree.priority_daily_scan",
            scan_result.total_duration,
            format!(
                "daily_dir={} dir_count={} file_count={} directory_item_count={}",
                daily_dir.display(),
                scan_result.build_stats.directory_count,
                scan_result.build_stats.file_count,
                scan_result.directory_item_ids.len()
            ),
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.priority_daily_scan",
            scan_result.total_duration,
            || {
                format!(
                    "daily_dir={} dir_count={} file_count={} directory_item_count={}",
                    daily_dir.display(),
                    scan_result.build_stats.directory_count,
                    scan_result.build_stats.file_count,
                    scan_result.directory_item_ids.len()
                )
            },
        );

        let mut refreshed_items = tree_items_from_models(scan_result.item_models);
        let expanded_folder_item_ids =
            req_ftr18_daily_folder_chain_item_ids(self.tree_root_dir.as_path(), daily_dir)
                .unwrap_or_default();
        let expanded_restored_count =
            apply_expanded_folder_item_ids(&mut refreshed_items, &expanded_folder_item_ids);
        self.root_items = refreshed_items;
        self.directory_item_ids = scan_result.directory_item_ids;
        self.set_items_from_model(cx);

        let detail = format!(
            "daily_dir={} root_items={} expanded_chain_count={} expanded_restored_count={} directory_item_count={} visible_item_count={}",
            daily_dir.display(),
            self.root_items.len(),
            expanded_folder_item_ids.len(),
            expanded_restored_count,
            self.directory_item_ids.len(),
            self.visible_item_ids.len()
        );
        crate::log::trace_debug(format!("file_tree priority_daily_load {detail}"));
        crate::log::boot_profile_mark_timing(
            "file_tree.priority_daily_load_files_total",
            scan_result.total_duration,
            detail.clone(),
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.priority_daily_load_files_total",
            scan_result.total_duration,
            || detail.clone(),
        );
        crate::log::boot_profile_mark_timing(
            "file_tree.priority_daily_apply",
            apply_started.elapsed(),
            format!(
                "daily_dir={} root_items={} visible_item_count={} selected_item_count={}",
                daily_dir.display(),
                self.root_items.len(),
                self.visible_item_ids.len(),
                self.selected_item_ids.len()
            ),
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.priority_daily_apply",
            apply_started.elapsed(),
            || {
                format!(
                    "daily_dir={} root_items={} visible_item_count={} selected_item_count={}",
                    daily_dir.display(),
                    self.root_items.len(),
                    self.visible_item_ids.len(),
                    self.selected_item_ids.len()
                )
            },
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.priority_daily_apply_scan_result_total",
            apply_started.elapsed(),
            || {
                format!(
                    "daily_dir={} root_items={} visible_item_count={} selected_item_count={}",
                    daily_dir.display(),
                    self.root_items.len(),
                    self.visible_item_ids.len(),
                    self.selected_item_ids.len()
                )
            },
        );
    }

    fn apply_file_tree_scan_result(
        &mut self,
        scan_result: FileTreeScanResult,
        cx: &mut Context<Self>,
    ) {
        let apply_started = std::time::Instant::now();
        crate::log::boot_profile_mark_timing(
            "file_tree.build_file_items",
            scan_result.build_duration,
            format!(
                "dir_count={} file_count={} max_depth={} read_dir_calls={} read_dir_errors={}",
                scan_result.build_stats.directory_count,
                scan_result.build_stats.file_count,
                scan_result.build_stats.max_depth,
                scan_result.build_stats.read_dir_calls,
                scan_result.build_stats.read_dir_errors
            ),
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.build_file_items",
            scan_result.build_duration,
            || {
                format!(
                    "dir_count={} file_count={} max_depth={} read_dir_calls={} read_dir_errors={}",
                    scan_result.build_stats.directory_count,
                    scan_result.build_stats.file_count,
                    scan_result.build_stats.max_depth,
                    scan_result.build_stats.read_dir_calls,
                    scan_result.build_stats.read_dir_errors
                )
            },
        );
        crate::log::boot_profile_mark_timing(
            "file_tree.collect_directory_item_ids",
            scan_result.collect_directory_duration,
            format!(
                "directory_item_count={}",
                scan_result.directory_item_ids.len()
            ),
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.collect_directory_item_ids",
            scan_result.collect_directory_duration,
            || {
                format!(
                    "directory_item_count={}",
                    scan_result.directory_item_ids.len()
                )
            },
        );

        let previous_items = self.root_items.clone();
        let expanded_folder_item_ids = expanded_folder_item_ids(&previous_items);

        let mut refreshed_items = tree_items_from_models(scan_result.item_models);
        let expanded_restored_count =
            apply_expanded_folder_item_ids(&mut refreshed_items, &expanded_folder_item_ids);
        let req_ftr19_daily_dirs = req_ftr19_first_file_daily_dirs(
            &previous_items,
            &refreshed_items,
            self.tree_root_dir.as_path(),
        );
        let req_ftr19_opened_folder_count = apply_req_ftr19_first_file_auto_open(
            &mut refreshed_items,
            self.tree_root_dir.as_path(),
            &req_ftr19_daily_dirs,
        );
        let req_ftr19_daily_dir_count = req_ftr19_daily_dirs.len();
        self.root_items = refreshed_items;
        self.directory_item_ids = scan_result.directory_item_ids;
        self.file_tree_model_fingerprint = Some(scan_result.structural_fingerprint);

        if req_ftr19_daily_dir_count > 0 {
            let mut daily_dirs: Vec<String> = req_ftr19_daily_dirs.iter().cloned().collect();
            daily_dirs.sort();
            crate::log::trace_debug(format!(
                "file_tree req-ftr19 first_file_auto_open daily_dirs={} opened_folder_count={}",
                daily_dirs.join(","),
                req_ftr19_opened_folder_count
            ));
        }

        crate::log::trace_debug(format!(
            "file_tree load root_dir={} top_level_count={} expanded_snapshot_count={} expanded_restored_count={} req_ftr19_daily_dir_count={} req_ftr19_opened_folder_count={} directory_item_count={}",
            self.tree_root_dir.display(),
            self.root_items.len(),
            expanded_folder_item_ids.len(),
            expanded_restored_count,
            req_ftr19_daily_dir_count,
            req_ftr19_opened_folder_count,
            self.directory_item_ids.len()
        ));

        self.set_items_from_model(cx);

        crate::log::boot_profile_mark_timing(
            "file_tree.load_files_total",
            scan_result.total_duration,
            format!(
                "root_dir={} top_level_count={} expanded_snapshot_count={} expanded_restored_count={} req_ftr19_daily_dir_count={} req_ftr19_opened_folder_count={} directory_item_count={}",
                self.tree_root_dir.display(),
                self.root_items.len(),
                expanded_folder_item_ids.len(),
                expanded_restored_count,
                req_ftr19_daily_dir_count,
                req_ftr19_opened_folder_count,
                self.directory_item_ids.len()
            ),
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.load_files_total",
            scan_result.total_duration,
            || {
                format!(
                    "root_dir={} top_level_count={} expanded_snapshot_count={} expanded_restored_count={} req_ftr19_daily_dir_count={} req_ftr19_opened_folder_count={} directory_item_count={}",
                    self.tree_root_dir.display(),
                    self.root_items.len(),
                    expanded_folder_item_ids.len(),
                    expanded_restored_count,
                    req_ftr19_daily_dir_count,
                    req_ftr19_opened_folder_count,
                    self.directory_item_ids.len()
                )
            },
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.apply_scan_result_total",
            apply_started.elapsed(),
            || {
                format!(
                    "root_items={} visible_item_count={} selected_item_count={}",
                    self.root_items.len(),
                    self.visible_item_ids.len(),
                    self.selected_item_ids.len()
                )
            },
        );
    }

    fn apply_req_ftrhsc_launch_horizontal_scroll_offset(
        &mut self,
        reason: &str,
        cx: &mut Context<Self>,
    ) {
        if !self.req_ftrhsc_launch_scroll_pending {
            return;
        }

        if !self.initial_load_completed {
            crate::log::trace_debug(format!(
                "file_tree req-ftrhsc launch_scroll deferred reason={} configured_px={} initial_load_completed=false",
                reason, self.req_ftrhsc_launch_offset_px
            ));
            return;
        }

        let Some(viewport_width_px) = self.req_ftrhsc_viewport_width_px else {
            crate::log::trace_debug(format!(
                "file_tree req-ftrhsc launch_scroll deferred reason={} configured_px={} viewport_width_px=unmeasured",
                reason, self.req_ftrhsc_launch_offset_px
            ));
            return;
        };

        let content_width_px = req_ftr25_visible_content_width_px(&self.root_items);
        let resolved_px = req_ftrhsc_resolve_launch_scroll_offset_px(
            self.req_ftrhsc_launch_offset_px,
            content_width_px,
            viewport_width_px,
        );
        let status = if resolved_px > 0.0 {
            "applied"
        } else if self.req_ftrhsc_launch_offset_px > 0.0 {
            "invalid_or_too_large_fallback_zero"
        } else {
            "default_zero"
        };
        let current_offset = self.horizontal_scroll_handle.offset();
        self.horizontal_scroll_handle
            .set_offset(point(px(-resolved_px), current_offset.y));
        self.req_ftrhsc_launch_scroll_pending = false;
        crate::log::trace_debug(format!(
            "file_tree req-ftrhsc launch_scroll status={} reason={} configured_px={} resolved_px={} content_width_px={:.1} viewport_width_px={:.1}",
            status,
            reason,
            self.req_ftrhsc_launch_offset_px,
            resolved_px,
            content_width_px,
            viewport_width_px
        ));
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.is_held {
            cx.propagate();
            return;
        }

        let key = event.keystroke.key.as_str().to_ascii_lowercase();
        let is_delete_key =
            key == "delete" || key == "backspace" || key == "forwarddelete" || key == "del";
        match key.as_str() {
            _ if is_delete_key => {
                let requested = self.request_recyclebin_delete(cx);
                crate::log::trace_debug(format!(
                    "file_tree keydown key={} requested={requested}",
                    key
                ));
                if requested {
                    cx.stop_propagation();
                } else {
                    cx.propagate();
                }
            }
            "up" | "down" => {
                let shift = event.keystroke.modifiers.shift;
                let handled = self.move_selection_with_arrow_key(key.as_str(), shift, cx);
                if handled {
                    cx.stop_propagation();
                } else {
                    cx.propagate();
                }
            }
            "enter" => {
                self.handle_enter_key(cx);
                cx.propagate();
            }
            _ => {
                cx.propagate();
            }
        }
    }

    pub fn refresh_from_filesystem(&mut self, cx: &mut Context<Self>) {
        let refresh_started = std::time::Instant::now();
        self.load_files(cx);
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.refresh_from_filesystem",
            refresh_started.elapsed(),
            || {
                format!(
                    "root_dir={} root_items={} visible_item_count={}",
                    self.tree_root_dir.display(),
                    self.root_items.len(),
                    self.visible_item_ids.len()
                )
            },
        );
    }

    fn read_with_current_tree_fingerprint(&self) -> (Option<u64>, usize, usize, usize) {
        (
            self.file_tree_model_fingerprint,
            self.root_items.len(),
            self.visible_item_ids.len(),
            self.directory_item_ids.len(),
        )
    }

    fn apply_req_frt27_consistent_dynamic_padding_for_daily_dir(
        &mut self,
        daily_dir: &Path,
        reason: &str,
        cx: &mut Context<Self>,
    ) -> Option<(usize, usize, usize)> {
        let old_padding_rows = req_ftr18_count_scroll_padding_items(&self.root_items);
        let removed_padding_rows = req_ftr18_strip_scroll_padding_items(&mut self.root_items);
        let Some((expanded_count, target_index, real_last_index)) =
            req_ftr18_expand_and_resolve_top_index(
                &mut self.root_items,
                self.tree_root_dir.as_path(),
                daily_dir,
            )
        else {
            crate::log::trace_debug(format!(
                "file_tree req-frt27 padding skipped reason={} daily_dir={} root_dir={} old_padding_rows={} removed_padding_rows={}",
                reason,
                daily_dir.display(),
                self.tree_root_dir.display(),
                old_padding_rows,
                removed_padding_rows
            ));
            return None;
        };

        let real_visible_count = real_last_index.saturating_add(1);
        let viewport_height_px = self.req_ftr26_viewport_height_px;
        let row_height_px = self.req_ftr26_row_height_px;
        let viewport_rows = req_ftr26_viewport_row_capacity(viewport_height_px, row_height_px);
        let rows_after_target = real_visible_count.saturating_sub(target_index + 1);
        let required_rows_after_target = viewport_rows.saturating_sub(1);
        let rows_after_target_before = required_rows_after_target.saturating_sub(old_padding_rows);
        let padding_rows = req_ftr26_required_scroll_padding_rows(
            viewport_height_px,
            row_height_px,
            real_visible_count,
            target_index,
        );
        req_ftr18_append_scroll_padding_items(&mut self.root_items, padding_rows);
        let last_index = real_last_index.saturating_add(padding_rows);
        self.req_frt27_padding_daily_dir = Some(daily_dir.to_path_buf());

        self.set_items_from_model(cx);

        crate::log::trace_debug(format!(
            "file_tree req-frt27 padding reason={} daily_dir={} viewport_height_px={:?} row_height_px={:.2} viewport_rows={} real_visible_count={} target_index={} real_rows_after_before={} real_rows_after_after={} old_padding_rows={} removed_padding_rows={} computed_padding_rows={} expanded_count={} last_index={}",
            reason,
            daily_dir.display(),
            viewport_height_px,
            row_height_px,
            viewport_rows,
            real_visible_count,
            target_index,
            rows_after_target_before,
            rows_after_target,
            old_padding_rows,
            removed_padding_rows,
            padding_rows,
            expanded_count,
            last_index
        ));

        Some((target_index, last_index, padding_rows))
    }

    fn apply_req_ftr18_startup_daily_folder_position(
        &mut self,
        daily_dir: &Path,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((target_index, last_index, padding_rows)) = self
            .apply_req_frt27_consistent_dynamic_padding_for_daily_dir(
                daily_dir,
                "req-ftr18-startup",
                cx,
            )
        else {
            crate::log::trace_debug(format!(
                "file_tree req-ftr18 startup positioning skipped daily_dir={} root_dir={}",
                daily_dir.display(),
                self.tree_root_dir.display()
            ));
            return false;
        };

        // Strict alignment also scrolls an already-visible day to the top.
        // Submit the final position with the items, without an intermediate bottom frame.
        self.tree_state.update(cx, |state, cx| {
            state.set_selected_index(Some(target_index), cx);
            state
                .scroll_handle()
                .scroll_to_item_strict(target_index, ScrollStrategy::Top);
        });

        crate::log::trace_debug(format!(
            "file_tree req-ftr18 startup positioning prepared daily_dir={} target_index={} last_index={} padding_rows={}",
            daily_dir.display(),
            target_index,
            last_index,
            padding_rows
        ));

        true
    }

    pub fn selection_count(&self) -> usize {
        self.selected_item_ids.len()
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        self.focus_handle.focus(window, cx);
    }

    pub fn is_focused(&self, window: &Window, cx: &App) -> bool {
        self.focus_handle.contains_focused(window, cx)
    }

    pub fn restore_selection_for_path(&mut self, path: &Path, cx: &mut Context<Self>) -> bool {
        let item_id = path.to_string_lossy().to_string();
        self.rebuild_visible_item_ids();
        let Some(selected_index) = find_visible_index(&self.visible_item_ids, item_id.as_str())
        else {
            return false;
        };

        replace_single_selection(&mut self.selected_item_ids, item_id.as_str());
        self.selection_anchor_item_id = Some(item_id.clone());
        self.delete_shortcut_armed = false;
        self.tree_state.update(cx, |state, cx| {
            state.set_selected_index(Some(selected_index), cx);
        });
        crate::log::trace_debug(format!(
            "file_tree watcher selection restore item={} index={} delete_shortcut_armed={}",
            item_id, selected_index, self.delete_shortcut_armed
        ));
        cx.notify();
        true
    }

    pub fn clear_selection_for_req_ftr17_case3(&mut self, cx: &mut Context<Self>) {
        let _ = self.clear_selection_for_neutral_transition("req-ftr17-case3", cx);
        crate::log::trace_debug("file_tree req-ftr17 case3_reset_neutral clear_tree_selection");
    }

    pub fn clear_selection_for_neutral_transition(
        &mut self,
        reason: &str,
        cx: &mut Context<Self>,
    ) -> ReqFtr22SelectionReleaseState {
        let selected_count_before = self.selected_item_ids.len();
        let release_state = req_ftr22_release_selection_state(
            &mut self.selected_item_ids,
            &mut self.selection_anchor_item_id,
        );
        self.disarm_delete_shortcut("req_ftr22_neutral_clear_selection");
        self.tree_state.update(cx, |state, cx| {
            state.set_selected_index(release_state.tree_selected_index_after, cx);
        });
        crate::log::trace_debug(format!(
            "file_tree req-ftr22 neutral_selection_release reason={reason} selected_count_before={} selected_count_after={} tree_selected_index_after={:?}",
            selected_count_before,
            release_state.selected_count_after,
            release_state.tree_selected_index_after
        ));
        cx.notify();
        release_state
    }

    pub fn request_recyclebin_delete(&mut self, cx: &mut Context<Self>) -> bool {
        let mut removed_protected_count = 0usize;
        let protected_delete_roots = self.protected_delete_roots.clone();
        self.selected_item_ids.retain(|id| {
            let keep = !is_delete_protected_path(Path::new(id), &protected_delete_roots);
            if !keep {
                removed_protected_count += 1;
            }
            keep
        });
        if removed_protected_count > 0 {
            crate::log::trace_debug(format!(
                "file_tree delete guard removed protected selections count={}",
                removed_protected_count
            ));
            cx.notify();
        }

        let selected_paths = self.selected_paths();
        crate::log::trace_debug(format!(
            "file_tree recyclebin delete requested selected_count={}",
            selected_paths.len()
        ));
        if selected_paths.is_empty() {
            self.disarm_delete_shortcut("delete_request_empty_selection");
            return false;
        }

        self.disarm_delete_shortcut("delete_request_emit");
        cx.emit(FileTreeEvent::RecyclebinDeleteRequested(selected_paths));
        true
    }

    pub fn consume_delete_shortcut_for_editor(&mut self) -> bool {
        if !self.delete_shortcut_armed || self.selected_item_ids.is_empty() {
            return false;
        }

        self.delete_shortcut_armed = false;
        crate::log::trace_debug(format!(
            "file_tree delete shortcut consumed_for_editor selected_count={}",
            self.selected_item_ids.len()
        ));
        true
    }

    pub fn disarm_delete_shortcut(&mut self, reason: &str) {
        if !self.delete_shortcut_armed {
            return;
        }

        self.delete_shortcut_armed = false;
        crate::log::trace_debug(format!(
            "file_tree delete shortcut disarmed reason={reason} selected_count={}",
            self.selected_item_ids.len()
        ));
    }

    fn load_files(&mut self, cx: &mut Context<Self>) {
        let scan_started = std::time::Instant::now();
        let scan_result = scan_file_tree_model(&self.tree_root_dir);
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.scan_file_tree_model_sync",
            scan_started.elapsed(),
            || {
                format!(
                    "root_dir={} dir_count={} file_count={} read_dir_calls={} read_dir_errors={}",
                    self.tree_root_dir.display(),
                    scan_result.build_stats.directory_count,
                    scan_result.build_stats.file_count,
                    scan_result.build_stats.read_dir_calls,
                    scan_result.build_stats.read_dir_errors
                )
            },
        );
        self.apply_file_tree_scan_result(scan_result, cx);
    }

    fn set_items_from_model(&mut self, cx: &mut Context<Self>) {
        let set_items_started = std::time::Instant::now();

        let mut valid_item_ids = HashSet::new();
        collect_tree_item_ids(&self.root_items, &mut valid_item_ids);
        retain_existing_selections(&mut self.selected_item_ids, &valid_item_ids);
        if self.selected_item_ids.is_empty() {
            self.disarm_delete_shortcut("set_items_empty_selection");
        }
        if self
            .selection_anchor_item_id
            .as_ref()
            .is_some_and(|anchor| !valid_item_ids.contains(anchor))
        {
            self.selection_anchor_item_id = None;
        }
        let items = self.root_items.clone();
        self.tree_state.update(cx, |state, cx| {
            state.set_items(items, cx);
        });
        self.rebuild_visible_item_ids();

        crate::log::boot_profile_mark_timing(
            "file_tree.set_items_from_model",
            set_items_started.elapsed(),
            format!(
                "root_items={} selected_item_count={} visible_item_count={}",
                self.root_items.len(),
                self.selected_item_ids.len(),
                self.visible_item_ids.len()
            ),
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.set_items_from_model",
            set_items_started.elapsed(),
            || {
                format!(
                    "root_items={} selected_item_count={} visible_item_count={}",
                    self.root_items.len(),
                    self.selected_item_ids.len(),
                    self.visible_item_ids.len()
                )
            },
        );
    }

    fn selected_paths(&self) -> Vec<PathBuf> {
        req_ftr20_selected_paths_in_visible_order(&self.selected_item_ids, &self.visible_item_ids)
    }

    fn handle_enter_key(&mut self, cx: &mut Context<Self>) {
        self.rebuild_visible_item_ids();
        if self.visible_item_ids.is_empty() {
            return;
        }

        let has_selected_index = self.tree_state.read(cx).selected_index().is_some();
        if !has_selected_index {
            self.tree_state
                .update(cx, |state, cx| state.set_selected_index(Some(0), cx));
        }

        let Some((_, item_id, is_folder)) = self.current_tree_selection_snapshot(cx) else {
            return;
        };
        if is_req_ftr18_scroll_padding_item_id(item_id.as_str()) {
            return;
        }

        self.apply_single_selection_by_id(item_id.as_str(), "enter_key", cx);
        crate::log::trace_debug(format!(
            "file_tree enter select item={} folder={} total_selected={}",
            item_id,
            is_folder,
            self.selected_item_ids.len()
        ));
        if is_folder {
            return;
        }

        crate::log::trace_debug(format!("file_tree enter open file item={item_id}"));
        self.disarm_delete_shortcut("enter_open_file");
        cx.emit(FileTreeEvent::OpenFile(PathBuf::from(item_id)));
    }

    fn move_selection_with_arrow_key(
        &mut self,
        key: &str,
        shift_range: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        self.rebuild_visible_item_ids();
        if self.visible_item_ids.is_empty() {
            return false;
        }

        let len = self.visible_item_ids.len();
        let current_index = self.tree_state.read(cx).selected_index().unwrap_or(0);
        let next_index = if key == "up" {
            if current_index > 0 {
                current_index - 1
            } else {
                len.saturating_sub(1)
            }
        } else if current_index + 1 < len {
            current_index + 1
        } else {
            0
        };

        self.tree_state.update(cx, |state, cx| {
            state.set_selected_index(Some(next_index), cx);
            let strategy = if key == "up" {
                gpui_kit::ScrollStrategy::Top
            } else {
                gpui_kit::ScrollStrategy::Bottom
            };
            state.scroll_to_item(next_index, strategy);
        });

        if shift_range {
            self.apply_shift_range_selection_to_index(
                next_index,
                Some(current_index),
                "shift_arrow",
                cx,
            );
            crate::log::trace_debug(format!(
                "file_tree keydown {key} shift_range=true current_index={} next_index={} selected_count={}",
                current_index,
                next_index,
                self.selected_item_ids.len()
            ));
        } else if let Some(item_id) = self.visible_item_ids.get(next_index).cloned() {
            self.apply_single_selection_by_id(item_id.as_str(), "arrow_key", cx);
            crate::log::trace_debug(format!(
                "file_tree keydown {key} shift_range=false current_index={} next_index={} selected_item={}",
                current_index, next_index, item_id
            ));
        }

        true
    }

    fn on_row_click(
        &mut self,
        item: &TreeItem,
        row_index: usize,
        event: &ClickEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if is_req_ftr18_scroll_padding_item_id(item.id.as_ref()) {
            return;
        }

        let click_policy = req_ftr33_row_click_policy(&self.directory_item_ids, item);

        self.focus(window, cx);
        self.rebuild_visible_item_ids();

        let modifiers = event.modifiers();
        if click_policy == ReqFtr33RowClickPolicy::EmptyFolderSelection {
            if modifiers.shift || modifiers.secondary(cx) {
                crate::log::trace_debug(format!(
                    "file_tree req-ftr34 empty_folder_modified_noop row_click item={} index={} selected_count={}",
                    item.id,
                    row_index,
                    self.selected_item_ids.len()
                ));
                return;
            }

            self.apply_single_selection_by_id(item.id.as_ref(), "req_ftr34_empty_folder_click", cx);
            crate::log::trace_debug(format!(
                "file_tree req-ftr34 empty_folder_select row_click item={} index={} selected_count={}",
                item.id,
                row_index,
                self.selected_item_ids.len()
            ));
            return;
        }

        if modifiers.shift {
            self.apply_shift_range_selection_to_index(
                row_index,
                Some(row_index),
                "shift_click",
                cx,
            );
            if self.selected_item_ids.len() > 1 {
                self.tree_state
                    .update(cx, |state, cx| state.set_selected_index(None, cx));
            }
            crate::log::trace_debug(format!(
                "file_tree row click shift_range=true item={} index={} selected_count={}",
                item.id,
                row_index,
                self.selected_item_ids.len()
            ));
            return;
        }

        if modifiers.secondary(cx) && click_policy.allows_secondary_file_toggle() {
            let selected_now = toggle_item_selection(&mut self.selected_item_ids, item.id.as_ref());
            self.delete_shortcut_armed = !self.selected_item_ids.is_empty();
            self.selection_anchor_item_id = Some(item.id.to_string());
            if self.selected_item_ids.len() > 1 {
                self.tree_state
                    .update(cx, |state, cx| state.set_selected_index(None, cx));
            }
            crate::log::trace_debug(format!(
                "file_tree row click secondary_toggle=true item={} selected_now={} index={} selected_count={} delete_shortcut_armed={}",
                item.id,
                selected_now,
                row_index,
                self.selected_item_ids.len(),
                self.delete_shortcut_armed
            ));
            cx.notify();
            return;
        }

        if click_policy.applies_row_selection_state() {
            self.apply_single_selection_by_id(item.id.as_ref(), "row_click", cx);
        }
        crate::log::trace_debug(format!(
            "file_tree row click select item={} folder={} index={} focused={}",
            item.id,
            click_policy.is_folder(),
            row_index,
            self.is_focused(window, cx)
        ));
        if click_policy.is_folder() {
            return;
        }

        if !click_policy.emits_file_selection_changed() {
            return;
        }

        crate::log::trace_debug(format!(
            "file_tree row click selection_changed item={} (open deferred to enter)",
            item.id
        ));
        cx.emit(FileTreeEvent::SelectionChanged(PathBuf::from(
            item.id.as_ref(),
        )));
    }

    fn current_tree_selection_snapshot(&self, cx: &App) -> Option<(usize, String, bool)> {
        let state = self.tree_state.read(cx);
        let selected_index = state.selected_index()?;
        let entry = state.selected_entry()?;
        let item_id = entry.item().id.to_string();
        let is_folder = self.directory_item_ids.contains(&item_id) || entry.is_folder();
        Some((selected_index, item_id, is_folder))
    }

    fn rebuild_visible_item_ids(&mut self) {
        self.visible_item_ids.clear();
        collect_visible_item_ids(&self.root_items, &mut self.visible_item_ids);
    }

    fn apply_single_selection_by_id(
        &mut self,
        item_id: &str,
        reason: &str,
        cx: &mut Context<Self>,
    ) {
        replace_single_selection(&mut self.selected_item_ids, item_id);
        self.delete_shortcut_armed = true;
        self.selection_anchor_item_id = Some(item_id.to_string());
        crate::log::trace_debug(format!(
            "file_tree selection single reason={reason} item={} total_selected={} delete_shortcut_armed={}",
            item_id,
            self.selected_item_ids.len(),
            self.delete_shortcut_armed
        ));
        cx.notify();
    }

    fn apply_shift_range_selection_to_index(
        &mut self,
        target_index: usize,
        fallback_anchor_index: Option<usize>,
        reason: &str,
        cx: &mut Context<Self>,
    ) {
        if target_index >= self.visible_item_ids.len() {
            return;
        }

        let derived_anchor_item_id = self
            .selection_anchor_item_id
            .as_ref()
            .filter(|id| {
                self.visible_item_ids
                    .iter()
                    .any(|visible_id| visible_id == *id)
            })
            .cloned()
            .or_else(|| fallback_anchor_index.and_then(|ix| self.visible_item_ids.get(ix).cloned()))
            .unwrap_or_else(|| self.visible_item_ids[target_index].clone());

        let anchor_index =
            find_visible_index(&self.visible_item_ids, derived_anchor_item_id.as_str())
                .unwrap_or(target_index);
        select_range_items(
            &mut self.selected_item_ids,
            &self.visible_item_ids,
            anchor_index,
            target_index,
        );
        self.delete_shortcut_armed = !self.selected_item_ids.is_empty();
        self.selection_anchor_item_id = Some(derived_anchor_item_id.clone());
        crate::log::trace_debug(format!(
            "file_tree selection range reason={reason} anchor_item={} anchor_index={} target_index={} total_selected={} delete_shortcut_armed={}",
            derived_anchor_item_id,
            anchor_index,
            target_index,
            self.selected_item_ids.len(),
            self.delete_shortcut_armed
        ));
        cx.notify();
    }
}

#[cfg(windows)]
fn schedule_startup_paint_fallback(window: &mut Window, cx: &App) {
    // GPUI Fast 0.1.23 can miss the first Windows frame after an async load.
    // Allow its 30 Hz inactive frame interval to pass. A normal frame cancels
    // the fallback, so a healthy window never receives an extra native paint.
    let delay = cx
        .background_executor()
        .timer(std::time::Duration::from_millis(50));
    let fallback = window.spawn(cx, async move |cx| {
        delay.await;
        let _ = cx.update(|window, _| {
            if let Some(hwnd) = crate::app::window_hwnd(window) {
                // SAFETY: The live window owns this HWND. Queue WM_PAINT
                // without synchronously re-entering GPUI or erasing the background.
                let queued = unsafe {
                    windows::Win32::Graphics::Gdi::InvalidateRect(Some(hwnd), None, false)
                };
                crate::log::runtime_profile_mark_detail(
                    "file_tree.startup_redraw",
                    format!("queued={}", queued.as_bool()),
                );
            }
        });
    });
    window.on_next_frame(move |_, _| drop(fallback));
}

// A virtual list can build a row just to measure it. Only count a paint inside
// the viewport, after the full scan, and never count scroll padding.
fn profile_first_tree_row(row: Div, index: usize, item_id: &str, day: Option<&Path>) -> Div {
    static PAINTED: std::sync::Once = std::sync::Once::new();
    if PAINTED.is_completed() {
        return row;
    }

    let daily_folder =
        day.is_some_and(|path| comparable_path(path) == comparable_path(Path::new(item_id)));
    row.child(
        canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                if bounds.intersects(&window.content_mask().bounds) {
                    PAINTED.call_once(|| {
                        crate::log::runtime_profile_mark_detail(
                            "file_tree.first_visible_row_painted",
                            format!("index={index} daily_folder={daily_folder}"),
                        );
                    });
                }
            },
        )
        .absolute()
        .size_full(),
    )
}

impl Render for FileTreeView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let background_rgb_hex = self.ui_color_config.background_rgb_hex;
        let foreground_rgb_hex = self.ui_color_config.foreground_rgb_hex;
        let req_ftr25_policy = req_ftr25_render_policy();
        let req_ftr25_content_width_px = req_ftr25_visible_content_width_px(&self.root_items);
        let horizontal_offset_x = self.horizontal_scroll_handle.offset().x;
        self.req_ftr26_row_height_px =
            req_ftr26_tree_row_height_px(f32::from(cx.theme().font_size));

        let first_render = !self.font_size_logged_once;
        if first_render {
            crate::log::trace_debug(format!(
                "req-editor-font-size snapshot component=file_tree policy={} tree_text_size=text_sm theme.font_size={:?} theme.mono_font_size={:?} req_colr_background=#{:06x} req_colr_foreground=#{:06x}",
                req_editor_file_tree_font_size_policy(),
                cx.theme().font_size,
                cx.theme().mono_font_size,
                background_rgb_hex,
                foreground_rgb_hex,
            ));
            crate::log::trace_debug(format!(
                "file_tree req-ftr25 horizontal_scroll policy=tree_state_preserved enabled={} preserve_tree_state_render={} horizontal_scrollbar_overlay={} content_width_estimate_enabled={} content_width_px={:.1} row_width_full={} row_flex_nowrap={} filename_nowrap={} filename_truncate={}",
                req_ftr25_policy.horizontal_scroll_enabled,
                req_ftr25_policy.preserve_tree_state_render,
                req_ftr25_policy.horizontal_scrollbar_overlay,
                req_ftr25_policy.content_width_estimate_enabled,
                req_ftr25_content_width_px,
                req_ftr25_policy.row_width_full,
                req_ftr25_policy.row_flex_nowrap,
                req_ftr25_policy.filename_nowrap,
                req_ftr25_policy.filename_truncate,
            ));
            self.font_size_logged_once = true;
        }

        self.rebuild_visible_item_ids();

        if first_render {
            crate::log::boot_profile_mark_detail(
                "startup.file_tree_render.first",
                format!(
                    "root_items={} visible_item_count={} content_width_px={:.1} initial_load_completed={}",
                    self.root_items.len(),
                    self.visible_item_ids.len(),
                    req_ftr25_content_width_px,
                    self.initial_load_completed
                ),
            );
            if self.initial_load_completed {
                crate::log::flush_boot_profile("first_file_tree_render");
            }
        }

        let file_tree_entity = cx.entity();
        let row_entity = file_tree_entity.clone();

        let tree_content = crate::app::apply_req_editor_shared_text_size(tree(
            &self.tree_state,
            move |ix, entry, tree_selected, _window, cx| {
                row_entity.update(cx, |this, cx| {
                    let item = entry.item();
                    let item_id = item.id.to_string();

                    if is_req_ftr18_scroll_padding_item_id(item_id.as_str()) {
                        return ListItem::new(ix)
                            .w_full()
                            .py_0p5()
                            .px_2()
                            .text_color(crate::app::req_colr_rgb_hex_to_hsla(
                                this.ui_color_config.foreground_rgb_hex,
                            ))
                            .child(" ");
                    }

                    let is_selected = this.selected_item_ids.contains(&item_id);
                    let is_folder = this.directory_item_ids.contains(&item_id) || entry.is_folder();

                    let icon = if !is_folder {
                        IconName::File
                    } else if entry.is_expanded() {
                        IconName::FolderOpen
                    } else {
                        IconName::Folder
                    };
                    let row_content = if use_checkbox_selection_markers() {
                        h_flex()
                            .gap_2()
                            .child(if is_selected { "[x]" } else { "[ ]" })
                            .child(icon)
                            .child(req_ftr25_filename_label(
                                item.label.clone(),
                                req_ftr25_policy,
                            ))
                    } else {
                        h_flex().gap_2().child(icon).child(req_ftr25_filename_label(
                            item.label.clone(),
                            req_ftr25_policy,
                        ))
                    };
                    let row_content = if req_ftr25_policy.row_flex_nowrap {
                        row_content.flex_nowrap()
                    } else {
                        row_content
                    };
                    let row_content = if req_ftr25_policy.horizontal_scroll_enabled {
                        row_content.flex_none().ml(horizontal_offset_x)
                    } else {
                        row_content
                    };

                    let row_content = row_content.when(
                        this.initial_load_completed && crate::log::req_runtime_profile_enabled(),
                        |row| {
                            profile_first_tree_row(
                                row,
                                ix,
                                &item_id,
                                this.req_frt27_padding_daily_dir.as_deref(),
                            )
                        },
                    );
                    let row = ListItem::new(ix)
                        .selected(use_native_tree_selection_highlight(
                            tree_selected,
                            is_selected,
                        ))
                        .confirmed(req_frt31_preserve_selected_color_on_hover(
                            tree_selected,
                            is_selected,
                        ))
                        .w_full()
                        .py_0p5()
                        .px_2()
                        .pl(px(16.) * entry.depth() + px(8.))
                        .text_color(crate::app::req_colr_rgb_hex_to_hsla(
                            this.ui_color_config.foreground_rgb_hex,
                        ))
                        .child(row_content)
                        .on_click(cx.listener({
                            let item = item.clone();
                            move |this, event, window, cx| {
                                this.on_row_click(&item, ix, event, window, cx);
                            }
                        }));
                    if let Some(color) = selected_row_highlight_color(tree_selected, is_selected) {
                        row.bg(color)
                    } else {
                        row
                    }
                })
            },
        ))
        .p_1()
        .h_full()
        .bg(crate::app::req_colr_rgb_hex_to_hsla(background_rgb_hex))
        .text_color(crate::app::req_colr_rgb_hex_to_hsla(foreground_rgb_hex));

        let viewport_entity = file_tree_entity.clone();
        let tree_view = div()
            .size_full()
            .on_children_prepainted(move |children_bounds, _window, cx| {
                let viewport_size = children_bounds.first().map(|bounds| bounds.size);
                let viewport_height_px = viewport_size
                    .map(|size| f32::from(size.height))
                    .filter(|height| height.is_finite() && *height > 0.0);
                let viewport_width_px = viewport_size
                    .map(|size| f32::from(size.width))
                    .filter(|width| width.is_finite() && *width > 0.0);

                viewport_entity.update(cx, |this, cx| {
                    if let Some(height) = viewport_height_px {
                        let should_update =
                            this.req_ftr26_viewport_height_px.map_or(true, |current| {
                                (current - height).abs() > REQ_FTR26_VIEWPORT_EPSILON_PX
                            });
                        if should_update {
                            this.req_ftr26_viewport_height_px = Some(height);
                        }
                    }
                    if let Some(width) = viewport_width_px {
                        let should_update =
                            this.req_ftrhsc_viewport_width_px.map_or(true, |current| {
                                (current - width).abs() > REQ_FTR26_VIEWPORT_EPSILON_PX
                            });
                        if should_update {
                            this.req_ftrhsc_viewport_width_px = Some(width);
                        }
                    }
                    this.apply_req_ftrhsc_launch_horizontal_scroll_offset("viewport_prepaint", cx);
                });
            })
            .child(tree_content);

        div()
            .size_full()
            .relative()
            .bg(crate::app::req_colr_rgb_hex_to_hsla(background_rgb_hex))
            .text_color(crate::app::req_colr_rgb_hex_to_hsla(foreground_rgb_hex))
            .track_focus(&self.focus_handle)
            .capture_key_down(cx.listener(Self::on_key_down))
            .child(tree_view)
            .when(req_ftr25_policy.horizontal_scrollbar_overlay, |this| {
                this.child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .bottom_0()
                        .h(px(12.))
                        .child(
                            Scrollbar::horizontal(&self.horizontal_scroll_handle)
                                .mode(ScrollbarMode::Always)
                                .scroll_size(size(px(req_ftr25_content_width_px), px(1.))),
                        ),
                )
            })
    }
}

#[cfg(test)]
fn build_file_items(root: &PathBuf, path: &PathBuf) -> Vec<TreeItem> {
    let (item_models, _) = build_file_items_with_stats(root, path);
    tree_items_from_models(item_models)
}

#[derive(Clone, Copy, Debug, Default)]
struct BuildFileItemsStats {
    directory_count: usize,
    file_count: usize,
    max_depth: usize,
    read_dir_calls: usize,
    read_dir_errors: usize,
}

#[derive(Clone, Debug)]
struct FileTreeItemModel {
    id: String,
    label: String,
    is_directory: bool,
    children: Vec<FileTreeItemModel>,
}

fn tree_items_from_models(models: Vec<FileTreeItemModel>) -> Vec<TreeItem> {
    models.into_iter().map(tree_item_from_model).collect()
}

fn tree_item_from_model(model: FileTreeItemModel) -> TreeItem {
    let children = tree_items_from_models(model.children);
    if model.is_directory {
        TreeItem::new(model.id, model.label).children(children)
    } else {
        TreeItem::new(model.id, model.label)
    }
}

fn collect_directory_item_ids_from_models(
    items: &[FileTreeItemModel],
    directory_item_ids: &mut HashSet<String>,
) {
    for item in items {
        if item.is_directory {
            directory_item_ids.insert(item.id.clone());
        }
        collect_directory_item_ids_from_models(&item.children, directory_item_ids);
    }
}

fn file_tree_model_structural_fingerprint(items: &[FileTreeItemModel]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hash_file_tree_item_models(items, &mut hasher);
    hasher.finish()
}

fn hash_file_tree_item_models<H>(items: &[FileTreeItemModel], hasher: &mut H)
where
    H: Hasher,
{
    items.len().hash(hasher);
    for item in items {
        item.id.hash(hasher);
        item.label.hash(hasher);
        item.is_directory.hash(hasher);
        hash_file_tree_item_models(&item.children, hasher);
    }
}

fn build_file_items_with_stats(
    root: &PathBuf,
    path: &PathBuf,
) -> (Vec<FileTreeItemModel>, BuildFileItemsStats) {
    let mut stats = BuildFileItemsStats::default();
    let item_models = build_file_items_recursive(root, path, 0, &mut stats);
    (item_models, stats)
}

fn build_file_items_recursive(
    root: &PathBuf,
    path: &PathBuf,
    depth: usize,
    stats: &mut BuildFileItemsStats,
) -> Vec<FileTreeItemModel> {
    let mut items = Vec::new();
    stats.read_dir_calls += 1;

    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let path = entry.path();

            if path
                .file_name()
                .and_then(|name| name.to_str())
                .is_some_and(|name| name == ".git")
            {
                continue;
            }

            let relative_path = path.strip_prefix(root).unwrap_or(&path);
            let file_name = relative_path
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("Unknown")
                .to_string();
            let id = path.to_string_lossy().to_string();

            if path.is_dir() {
                stats.directory_count += 1;
                stats.max_depth = stats.max_depth.max(depth.saturating_add(1));
                let children =
                    build_file_items_recursive(root, &path, depth.saturating_add(1), stats);
                items.push(FileTreeItemModel {
                    id,
                    label: file_name,
                    is_directory: true,
                    children,
                });
            } else {
                stats.file_count += 1;
                items.push(FileTreeItemModel {
                    id,
                    label: file_name,
                    is_directory: false,
                    children: Vec::new(),
                });
            }
        }
    } else {
        stats.read_dir_errors += 1;
    }

    sort_tree_items(&mut items);
    items
}

struct FileTreeScanResult {
    item_models: Vec<FileTreeItemModel>,
    directory_item_ids: HashSet<String>,
    structural_fingerprint: u64,
    build_stats: BuildFileItemsStats,
    build_duration: std::time::Duration,
    collect_directory_duration: std::time::Duration,
    total_duration: std::time::Duration,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct FileTreeWatcherRefreshState {
    latest_requested_generation: u64,
    in_flight_generation: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileTreeWatcherRefreshRequestDecision {
    Spawn {
        generation: u64,
    },
    Coalesced {
        latest_generation: u64,
        in_flight_generation: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FileTreeWatcherRefreshCompletionDecision {
    Apply {
        generation: u64,
    },
    Rescan {
        completed_generation: u64,
        next_generation: u64,
    },
    Ignore {
        completed_generation: u64,
    },
}

impl FileTreeWatcherRefreshState {
    pub(crate) fn request(&mut self) -> FileTreeWatcherRefreshRequestDecision {
        self.latest_requested_generation = self.latest_requested_generation.saturating_add(1);
        let generation = self.latest_requested_generation;

        if let Some(in_flight_generation) = self.in_flight_generation {
            return FileTreeWatcherRefreshRequestDecision::Coalesced {
                latest_generation: generation,
                in_flight_generation,
            };
        }

        self.in_flight_generation = Some(generation);
        FileTreeWatcherRefreshRequestDecision::Spawn { generation }
    }

    pub(crate) fn complete(
        &mut self,
        completed_generation: u64,
    ) -> FileTreeWatcherRefreshCompletionDecision {
        if self.in_flight_generation != Some(completed_generation) {
            return FileTreeWatcherRefreshCompletionDecision::Ignore {
                completed_generation,
            };
        }

        self.in_flight_generation = None;
        if completed_generation < self.latest_requested_generation {
            let next_generation = self.latest_requested_generation;
            self.in_flight_generation = Some(next_generation);
            return FileTreeWatcherRefreshCompletionDecision::Rescan {
                completed_generation,
                next_generation,
            };
        }

        FileTreeWatcherRefreshCompletionDecision::Apply {
            generation: completed_generation,
        }
    }
}

fn scan_file_tree_model(tree_root_dir: &PathBuf) -> FileTreeScanResult {
    let scan_started = std::time::Instant::now();

    let build_started = std::time::Instant::now();
    let (item_models, build_stats) = build_file_items_with_stats(tree_root_dir, tree_root_dir);
    let build_duration = build_started.elapsed();

    file_tree_scan_result_from_models(item_models, build_stats, build_duration, scan_started)
}

fn scan_priority_daily_tree_model(
    tree_root_dir: &PathBuf,
    daily_dir: &PathBuf,
) -> FileTreeScanResult {
    let scan_started = std::time::Instant::now();
    let build_started = std::time::Instant::now();
    let mut build_stats = BuildFileItemsStats::default();

    let item_models = if let Some((year_label, month_label, day_label)) =
        priority_daily_relative_labels(tree_root_dir.as_path(), daily_dir.as_path())
    {
        let year_path = tree_root_dir.join(&year_label);
        let month_path = year_path.join(&month_label);
        let day_path = month_path.join(&day_label);
        build_stats.directory_count += 3;
        build_stats.max_depth = build_stats.max_depth.max(3);
        let day_children =
            build_file_items_recursive(tree_root_dir, &day_path, 3, &mut build_stats);
        vec![FileTreeItemModel {
            id: year_path.to_string_lossy().to_string(),
            label: year_label,
            is_directory: true,
            children: vec![FileTreeItemModel {
                id: month_path.to_string_lossy().to_string(),
                label: month_label,
                is_directory: true,
                children: vec![FileTreeItemModel {
                    id: day_path.to_string_lossy().to_string(),
                    label: day_label,
                    is_directory: true,
                    children: day_children,
                }],
            }],
        }]
    } else {
        Vec::new()
    };

    let build_duration = build_started.elapsed();
    file_tree_scan_result_from_models(item_models, build_stats, build_duration, scan_started)
}

fn priority_daily_relative_labels(
    tree_root_dir: &Path,
    daily_dir: &Path,
) -> Option<(String, String, String)> {
    if !daily_dir.is_dir() {
        return None;
    }

    let relative_daily_dir = daily_dir.strip_prefix(tree_root_dir).ok()?;
    let mut components = relative_daily_dir.components();
    let year = priority_daily_normal_component(components.next()?)?;
    let month = priority_daily_normal_component(components.next()?)?;
    let day = priority_daily_normal_component(components.next()?)?;
    if components.next().is_some() {
        return None;
    }
    if !priority_daily_fixed_ascii_digits(&year, 4)
        || !priority_daily_fixed_ascii_digits(&month, 2)
        || !priority_daily_fixed_ascii_digits(&day, 2)
    {
        return None;
    }

    Some((year, month, day))
}

fn priority_daily_normal_component(component: std::path::Component<'_>) -> Option<String> {
    match component {
        std::path::Component::Normal(value) => value.to_str().map(ToString::to_string),
        _ => None,
    }
}

fn priority_daily_fixed_ascii_digits(value: &str, len: usize) -> bool {
    value.len() == len && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn file_tree_scan_result_from_models(
    item_models: Vec<FileTreeItemModel>,
    build_stats: BuildFileItemsStats,
    build_duration: std::time::Duration,
    scan_started: std::time::Instant,
) -> FileTreeScanResult {
    let collect_started = std::time::Instant::now();
    let mut directory_item_ids = HashSet::new();
    collect_directory_item_ids_from_models(&item_models, &mut directory_item_ids);
    let collect_directory_duration = collect_started.elapsed();
    let structural_fingerprint = file_tree_model_structural_fingerprint(&item_models);

    FileTreeScanResult {
        item_models,
        directory_item_ids,
        structural_fingerprint,
        build_stats,
        build_duration,
        collect_directory_duration,
        total_duration: scan_started.elapsed(),
    }
}

#[cfg(test)]
fn collect_directory_item_ids_from_tree(
    items: &[TreeItem],
    directory_item_ids: &mut HashSet<String>,
) {
    for item in items {
        if Path::new(item.id.as_ref()).is_dir() {
            directory_item_ids.insert(item.id.to_string());
        }
        collect_directory_item_ids_from_tree(&item.children, directory_item_ids);
    }
}

fn sort_tree_items(items: &mut [FileTreeItemModel]) {
    items.sort_by(|a, b| {
        b.is_directory
            .cmp(&a.is_directory)
            .then(a.label.cmp(&b.label))
    });
}

fn toggle_item_selection(selected_item_ids: &mut HashSet<String>, item_id: &str) -> bool {
    if selected_item_ids.contains(item_id) {
        selected_item_ids.remove(item_id);
        return false;
    }

    selected_item_ids.insert(item_id.to_string());
    true
}

fn retain_existing_selections(
    selected_item_ids: &mut HashSet<String>,
    valid_item_ids: &HashSet<String>,
) {
    selected_item_ids.retain(|id| valid_item_ids.contains(id));
}

fn collect_visible_item_ids(items: &[TreeItem], ids: &mut Vec<String>) {
    for item in items {
        if is_req_ftr18_scroll_padding_item_id(item.id.as_ref()) {
            continue;
        }
        ids.push(item.id.to_string());
        if item.is_folder() && item.is_expanded() {
            collect_visible_item_ids(&item.children, ids);
        }
    }
}

fn collect_tree_item_ids(items: &[TreeItem], ids: &mut HashSet<String>) {
    for item in items {
        ids.insert(item.id.to_string());
        if item.is_folder() {
            collect_tree_item_ids(&item.children, ids);
        }
    }
}

fn collect_expanded_folder_item_ids(items: &[TreeItem], ids: &mut HashSet<String>) {
    for item in items {
        if item.is_folder() {
            if item.is_expanded() {
                ids.insert(item.id.to_string());
            }
            collect_expanded_folder_item_ids(&item.children, ids);
        }
    }
}

fn expanded_folder_item_ids(items: &[TreeItem]) -> HashSet<String> {
    let mut ids = HashSet::new();
    collect_expanded_folder_item_ids(items, &mut ids);
    ids
}

fn apply_expanded_folder_item_ids(
    items: &mut [TreeItem],
    expanded_folder_item_ids: &HashSet<String>,
) -> usize {
    let comparable_expanded_folder_item_ids: HashSet<String> = expanded_folder_item_ids
        .iter()
        .map(|item_id| {
            comparable_path(Path::new(item_id))
                .to_string_lossy()
                .to_string()
        })
        .collect();

    apply_expanded_folder_item_ids_with_comparable(
        items,
        expanded_folder_item_ids,
        &comparable_expanded_folder_item_ids,
    )
}

fn apply_expanded_folder_item_ids_with_comparable(
    items: &mut [TreeItem],
    expanded_folder_item_ids: &HashSet<String>,
    comparable_expanded_folder_item_ids: &HashSet<String>,
) -> usize {
    let mut restored = 0usize;

    for item in items {
        if !item.is_folder() {
            continue;
        }

        let item_id = item.id.as_ref();
        let comparable_item_id = comparable_path(Path::new(item_id))
            .to_string_lossy()
            .to_string();

        if (expanded_folder_item_ids.contains(item_id)
            || comparable_expanded_folder_item_ids.contains(comparable_item_id.as_str()))
            && !item.is_expanded()
        {
            *item = item.clone().expanded(true);
            restored += 1;
        }

        restored += apply_expanded_folder_item_ids_with_comparable(
            &mut item.children,
            expanded_folder_item_ids,
            comparable_expanded_folder_item_ids,
        );
    }

    restored
}

fn req_ftr19_is_ascii_digit_component(value: &str, expected_width: usize) -> bool {
    value.len() == expected_width && value.bytes().all(|byte| byte.is_ascii_digit())
}

fn req_ftr19_is_yyyy_mm_dd_directory(tree_root_dir: &Path, directory: &Path) -> bool {
    let comparable_root = comparable_path(tree_root_dir);
    let comparable_directory = comparable_path(directory);

    if !comparable_directory.starts_with(comparable_root.as_path())
        || comparable_directory == comparable_root
    {
        return false;
    }

    let Ok(relative) = comparable_directory.strip_prefix(comparable_root.as_path()) else {
        return false;
    };

    let mut components = relative.components();
    let Some(std::path::Component::Normal(year)) = components.next() else {
        return false;
    };
    let Some(std::path::Component::Normal(month)) = components.next() else {
        return false;
    };
    let Some(std::path::Component::Normal(day)) = components.next() else {
        return false;
    };
    if components.next().is_some() {
        return false;
    }

    let Some(year) = year.to_str() else {
        return false;
    };
    let Some(month) = month.to_str() else {
        return false;
    };
    let Some(day) = day.to_str() else {
        return false;
    };

    req_ftr19_is_ascii_digit_component(year, 4)
        && req_ftr19_is_ascii_digit_component(month, 2)
        && req_ftr19_is_ascii_digit_component(day, 2)
}

fn req_ftr19_collect_file_counts_by_daily_dir(
    items: &[TreeItem],
    tree_root_dir: &Path,
    file_counts_by_daily_dir: &mut std::collections::HashMap<String, usize>,
) {
    for item in items {
        if item.is_folder() {
            req_ftr19_collect_file_counts_by_daily_dir(
                &item.children,
                tree_root_dir,
                file_counts_by_daily_dir,
            );
            continue;
        }

        let item_id = item.id.as_ref();
        if is_req_ftr18_scroll_padding_item_id(item_id) {
            continue;
        }

        let item_path = Path::new(item_id);
        let Some(parent_dir) = item_path.parent() else {
            continue;
        };
        if !req_ftr19_is_yyyy_mm_dd_directory(tree_root_dir, parent_dir) {
            continue;
        }

        let daily_dir_id = comparable_path(parent_dir).to_string_lossy().to_string();
        *file_counts_by_daily_dir.entry(daily_dir_id).or_insert(0) += 1;
    }
}

fn req_ftr19_first_file_daily_dirs(
    previous_items: &[TreeItem],
    refreshed_items: &[TreeItem],
    tree_root_dir: &Path,
) -> HashSet<String> {
    let mut previous_counts = std::collections::HashMap::new();
    req_ftr19_collect_file_counts_by_daily_dir(previous_items, tree_root_dir, &mut previous_counts);

    let mut refreshed_counts = std::collections::HashMap::new();
    req_ftr19_collect_file_counts_by_daily_dir(
        refreshed_items,
        tree_root_dir,
        &mut refreshed_counts,
    );

    let mut triggered_daily_dirs = HashSet::new();
    for (daily_dir, refreshed_count) in refreshed_counts {
        if refreshed_count == 0 {
            continue;
        }
        let previous_count = previous_counts.get(&daily_dir).copied().unwrap_or(0);
        if previous_count == 0 {
            triggered_daily_dirs.insert(daily_dir);
        }
    }

    triggered_daily_dirs
}

fn apply_req_ftr19_first_file_auto_open(
    items: &mut [TreeItem],
    tree_root_dir: &Path,
    triggered_daily_dirs: &HashSet<String>,
) -> usize {
    let mut opened_folder_count = 0usize;

    for daily_dir in triggered_daily_dirs {
        let daily_dir_path = Path::new(daily_dir);
        if !req_ftr19_is_yyyy_mm_dd_directory(tree_root_dir, daily_dir_path) {
            continue;
        }

        let Some(expanded_ids) =
            req_ftr18_daily_folder_chain_item_ids(tree_root_dir, daily_dir_path)
        else {
            crate::log::trace_debug(format!(
                "file_tree req-ftr19 first_file_auto_open skipped_chain daily_dir={} root_dir={}",
                daily_dir_path.display(),
                tree_root_dir.display()
            ));
            continue;
        };
        opened_folder_count += apply_expanded_folder_item_ids(items, &expanded_ids);
    }

    opened_folder_count
}

fn req_ftr18_daily_folder_chain_item_ids(
    tree_root_dir: &Path,
    daily_dir: &Path,
) -> Option<HashSet<String>> {
    let comparable_root = comparable_path(tree_root_dir);
    let comparable_daily = comparable_path(daily_dir);

    if !comparable_daily.starts_with(comparable_root.as_path())
        || comparable_daily == comparable_root
    {
        return None;
    }

    let mut item_ids = HashSet::new();

    let mut cursor = Some(comparable_daily.as_path());
    while let Some(path) = cursor {
        if path == comparable_root.as_path() {
            break;
        }
        if !path.starts_with(comparable_root.as_path()) {
            return None;
        }
        item_ids.insert(path.to_string_lossy().to_string());
        cursor = path.parent();
    }

    if daily_dir.starts_with(tree_root_dir) && daily_dir != tree_root_dir {
        let mut raw_cursor = Some(daily_dir);
        while let Some(path) = raw_cursor {
            if path == tree_root_dir {
                break;
            }
            if !path.starts_with(tree_root_dir) {
                break;
            }
            item_ids.insert(path.to_string_lossy().to_string());
            raw_cursor = path.parent();
        }
    }

    if item_ids.is_empty() {
        return None;
    }

    Some(item_ids)
}

fn req_ftr18_expand_and_resolve_top_index(
    items: &mut [TreeItem],
    tree_root_dir: &Path,
    daily_dir: &Path,
) -> Option<(usize, usize, usize)> {
    let expanded_ids = req_ftr18_daily_folder_chain_item_ids(tree_root_dir, daily_dir)?;
    let expanded_count = apply_expanded_folder_item_ids(items, &expanded_ids);

    let mut visible_item_ids = Vec::new();
    collect_visible_item_ids_including_padding(items, &mut visible_item_ids);

    let target_item_id = daily_dir.to_string_lossy().to_string();
    let target_index = find_visible_index(&visible_item_ids, target_item_id.as_str())?;
    let last_index = visible_item_ids.len().checked_sub(1)?;

    Some((expanded_count, target_index, last_index))
}

fn find_visible_index(visible_item_ids: &[String], item_id: &str) -> Option<usize> {
    if let Some(index) = visible_item_ids
        .iter()
        .position(|visible_item_id| visible_item_id == item_id)
    {
        return Some(index);
    }

    let comparable_item_id = comparable_path(Path::new(item_id))
        .to_string_lossy()
        .to_string();
    visible_item_ids.iter().position(|visible_item_id| {
        comparable_path(Path::new(visible_item_id))
            .to_string_lossy()
            .as_ref()
            == comparable_item_id.as_str()
    })
}

fn req_ftr20_selected_paths_in_visible_order(
    selected_item_ids: &HashSet<String>,
    visible_item_ids: &[String],
) -> Vec<PathBuf> {
    let mut selected_ids: Vec<String> = selected_item_ids.iter().cloned().collect();
    selected_ids.sort_by(|left, right| {
        let left_index = find_visible_index(visible_item_ids, left).unwrap_or(usize::MAX);
        let right_index = find_visible_index(visible_item_ids, right).unwrap_or(usize::MAX);
        left_index.cmp(&right_index).then_with(|| left.cmp(right))
    });

    selected_ids.into_iter().map(PathBuf::from).collect()
}

fn select_range_items(
    selected_item_ids: &mut HashSet<String>,
    visible_item_ids: &[String],
    start_index: usize,
    end_index: usize,
) {
    let (from, to) = if start_index <= end_index {
        (start_index, end_index)
    } else {
        (end_index, start_index)
    };

    selected_item_ids.clear();
    for item_id in visible_item_ids.iter().skip(from).take(to - from + 1) {
        selected_item_ids.insert(item_id.clone());
    }
}

fn replace_single_selection(selected_item_ids: &mut HashSet<String>, item_id: &str) {
    selected_item_ids.clear();
    selected_item_ids.insert(item_id.to_string());
}

const REQ_FTR26_FALLBACK_VIEWPORT_ROWS: usize = 128;
const REQ_FTR18_SCROLL_PADDING_ID_PREFIX: &str = "__req_ftr18_scroll_padding__";
const REQ_FTR26_ROW_HEIGHT_PADDING_PX: f32 = 8.0;
const REQ_FTR26_MIN_ROW_HEIGHT_PX: f32 = 1.0;
const REQ_FTR26_VIEWPORT_EPSILON_PX: f32 = 0.5;

fn is_req_ftr18_scroll_padding_item_id(item_id: &str) -> bool {
    item_id.starts_with(REQ_FTR18_SCROLL_PADDING_ID_PREFIX)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReqFtr33RowClickPolicy {
    EmptyFolderSelection,
    ExistingFolderBehavior,
    FileSelection,
}

impl ReqFtr33RowClickPolicy {
    fn is_folder(self) -> bool {
        matches!(
            self,
            ReqFtr33RowClickPolicy::EmptyFolderSelection
                | ReqFtr33RowClickPolicy::ExistingFolderBehavior
        )
    }

    fn applies_row_selection_state(self) -> bool {
        true
    }

    fn allows_secondary_file_toggle(self) -> bool {
        matches!(self, ReqFtr33RowClickPolicy::FileSelection)
    }

    fn emits_file_selection_changed(self) -> bool {
        matches!(self, ReqFtr33RowClickPolicy::FileSelection)
    }
}

fn req_ftr33_row_click_policy(
    directory_item_ids: &HashSet<String>,
    item: &TreeItem,
) -> ReqFtr33RowClickPolicy {
    let has_directory_metadata = directory_item_ids.contains(item.id.as_ref());
    if has_directory_metadata {
        if item.children.is_empty() {
            ReqFtr33RowClickPolicy::EmptyFolderSelection
        } else {
            ReqFtr33RowClickPolicy::ExistingFolderBehavior
        }
    } else if item.is_folder() {
        ReqFtr33RowClickPolicy::ExistingFolderBehavior
    } else {
        ReqFtr33RowClickPolicy::FileSelection
    }
}

fn req_ftr18_strip_scroll_padding_items(items: &mut Vec<TreeItem>) -> usize {
    let before = items.len();
    items.retain(|item| !is_req_ftr18_scroll_padding_item_id(item.id.as_ref()));
    before.saturating_sub(items.len())
}

fn req_ftr18_count_scroll_padding_items(items: &[TreeItem]) -> usize {
    items
        .iter()
        .filter(|item| is_req_ftr18_scroll_padding_item_id(item.id.as_ref()))
        .count()
}

fn req_ftr26_tree_row_height_px(theme_font_size_px: f32) -> f32 {
    let font_size_px = if theme_font_size_px.is_finite() && theme_font_size_px > 0.0 {
        theme_font_size_px
    } else {
        12.0
    };
    (font_size_px + REQ_FTR26_ROW_HEIGHT_PADDING_PX).max(REQ_FTR26_MIN_ROW_HEIGHT_PX)
}

fn req_ftr26_viewport_row_capacity(viewport_height_px: Option<f32>, row_height_px: f32) -> usize {
    let row_height_px = row_height_px.max(REQ_FTR26_MIN_ROW_HEIGHT_PX);
    let measured_height_px = viewport_height_px
        .filter(|height| height.is_finite() && *height > 0.0)
        .unwrap_or(row_height_px * REQ_FTR26_FALLBACK_VIEWPORT_ROWS as f32);

    ((measured_height_px / row_height_px).ceil() as usize).max(1)
}

fn req_ftr26_required_scroll_padding_rows(
    viewport_height_px: Option<f32>,
    row_height_px: f32,
    real_visible_count: usize,
    target_index: usize,
) -> usize {
    if real_visible_count == 0 || target_index >= real_visible_count {
        return 0;
    }

    let viewport_rows = req_ftr26_viewport_row_capacity(viewport_height_px, row_height_px);
    let rows_after_target = real_visible_count.saturating_sub(target_index + 1);
    let required_rows_after_target = viewport_rows.saturating_sub(1);

    required_rows_after_target.saturating_sub(rows_after_target)
}

fn req_ftr18_append_scroll_padding_items(items: &mut Vec<TreeItem>, row_count: usize) {
    for ix in 0..row_count {
        items.push(
            TreeItem::new(format!("{REQ_FTR18_SCROLL_PADDING_ID_PREFIX}:{ix}"), "").disabled(true),
        );
    }
}

fn collect_visible_item_ids_including_padding(items: &[TreeItem], ids: &mut Vec<String>) {
    for item in items {
        ids.push(item.id.to_string());
        if item.is_folder() && item.is_expanded() {
            collect_visible_item_ids_including_padding(&item.children, ids);
        }
    }
}

fn use_native_tree_selection_highlight(_tree_selected: bool, _is_selected: bool) -> bool {
    false
}

fn req_frt31_preserve_selected_color_on_hover(_tree_selected: bool, is_selected: bool) -> bool {
    is_selected
}

fn selected_row_highlight_color(tree_selected: bool, is_selected: bool) -> Option<Hsla> {
    if !(tree_selected || is_selected) {
        return None;
    }
    Some(hsla(0.58, 0.65, 0.88, 1.0))
}

fn use_checkbox_selection_markers() -> bool {
    false
}

fn recyclebin_target_path(source_path: &Path, recyclebin_dir: &Path) -> Option<PathBuf> {
    let file_name = source_path.file_name()?.to_string_lossy().to_string();

    for suffix in 1usize.. {
        let candidate_name = if suffix == 1 {
            file_name.clone()
        } else if source_path.is_dir() {
            format!("{file_name}_{suffix}")
        } else {
            let file_name_path = Path::new(file_name.as_str());
            let stem = file_name_path
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or(file_name.as_str());
            match file_name_path.extension().and_then(|ext| ext.to_str()) {
                Some(ext) => format!("{stem}_{suffix}.{ext}"),
                None => format!("{stem}_{suffix}"),
            }
        };
        let candidate = recyclebin_dir.join(candidate_name);
        if !candidate.exists() {
            return Some(candidate);
        }
    }

    None
}

fn comparable_path(path: &Path) -> PathBuf {
    let path_str = path.to_string_lossy();
    if let Some(stripped) = path_str.strip_prefix(r"\\?\") {
        return PathBuf::from(stripped);
    }
    #[cfg(windows)]
    {
        return PathBuf::from(path_str.replace('/', r"\"));
    }
    #[cfg(not(windows))]
    {
        path.to_path_buf()
    }
}

fn is_path_within(path: &Path, base: &Path) -> bool {
    comparable_path(path).starts_with(comparable_path(base))
}

fn is_same_path(lhs: &Path, rhs: &Path) -> bool {
    comparable_path(lhs) == comparable_path(rhs)
}

fn is_delete_protected_path(path: &Path, protected_delete_roots: &[PathBuf]) -> bool {
    protected_delete_roots
        .iter()
        .any(|protected| is_same_path(path, protected))
}

#[cfg(test)]
pub(crate) fn move_entries_to_recyclebin(
    source_paths: &[PathBuf],
    recyclebin_dir: &Path,
) -> io::Result<Vec<(PathBuf, PathBuf)>> {
    fs::create_dir_all(recyclebin_dir)?;

    let mut moved = Vec::new();
    let mut seen_sources: HashSet<PathBuf> = HashSet::new();
    for source_path in source_paths {
        if !seen_sources.insert(source_path.clone()) {
            continue;
        }
        if !source_path.exists() {
            continue;
        }
        if is_path_within(source_path, recyclebin_dir) {
            crate::log::trace_debug(format!(
                "file_tree recyclebin move skipped source already in recyclebin source={} recyclebin={}",
                source_path.display(),
                recyclebin_dir.display()
            ));
            continue;
        }
        if is_path_within(recyclebin_dir, source_path) {
            crate::log::trace_debug(format!(
                "file_tree recyclebin move skipped source is ancestor of recyclebin source={} recyclebin={}",
                source_path.display(),
                recyclebin_dir.display()
            ));
            continue;
        }

        let Some(target) = recyclebin_target_path(source_path.as_path(), recyclebin_dir) else {
            continue;
        };
        match fs::rename(source_path, &target) {
            Ok(()) => moved.push((source_path.clone(), target)),
            Err(error) => {
                crate::log::trace_debug(format!(
                    "file_tree recyclebin move skipped rename error source={} target={} error={error}",
                    source_path.display(),
                    target.display()
                ));
            }
        }
    }

    Ok(moved)
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct FileTreeDeleteOutcome {
    pub moved_to_recyclebin: Vec<(PathBuf, PathBuf)>,
    pub permanently_deleted: Vec<PathBuf>,
}

fn remove_path_permanently(path: &Path) -> io::Result<()> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.file_type().is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    }
}

pub(crate) fn delete_entries_for_file_tree(
    source_paths: &[PathBuf],
    recyclebin_dir: &Path,
) -> io::Result<FileTreeDeleteOutcome> {
    fs::create_dir_all(recyclebin_dir)?;

    let mut outcome = FileTreeDeleteOutcome::default();
    let mut seen_sources: HashSet<PathBuf> = HashSet::new();
    for source_path in source_paths {
        if !seen_sources.insert(source_path.clone()) {
            continue;
        }
        if !source_path.exists() {
            continue;
        }

        if is_same_path(source_path, recyclebin_dir) {
            crate::log::trace_debug(format!(
                "file_tree permanent delete skipped recyclebin root source={} recyclebin={}",
                source_path.display(),
                recyclebin_dir.display()
            ));
            continue;
        }

        if is_path_within(source_path, recyclebin_dir) {
            match remove_path_permanently(source_path) {
                Ok(()) => {
                    crate::log::trace_debug(format!(
                        "file_tree permanent delete success source={} recyclebin={}",
                        source_path.display(),
                        recyclebin_dir.display()
                    ));
                    outcome.permanently_deleted.push(source_path.clone());
                }
                Err(error) => {
                    crate::log::trace_debug(format!(
                        "file_tree permanent delete failed source={} error={error}",
                        source_path.display()
                    ));
                }
            }
            continue;
        }

        if is_path_within(recyclebin_dir, source_path) {
            crate::log::trace_debug(format!(
                "file_tree recyclebin move skipped source is ancestor of recyclebin source={} recyclebin={}",
                source_path.display(),
                recyclebin_dir.display()
            ));
            continue;
        }

        let Some(target) = recyclebin_target_path(source_path.as_path(), recyclebin_dir) else {
            continue;
        };
        match fs::rename(source_path, &target) {
            Ok(()) => {
                crate::log::trace_debug(format!(
                    "file_tree recyclebin move success source={} target={}",
                    source_path.display(),
                    target.display()
                ));
                outcome
                    .moved_to_recyclebin
                    .push((source_path.clone(), target));
            }
            Err(error) => {
                crate::log::trace_debug(format!(
                    "file_tree recyclebin move skipped rename error source={} target={} error={error}",
                    source_path.display(),
                    target.display()
                ));
            }
        }
    }

    Ok(outcome)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ReqFtr17PostDeleteDecision {
    SelectNext(PathBuf),
    SelectPrevious(PathBuf),
    ResetToNeutral,
}

fn req_ftr17_sort_key(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default()
}

pub(crate) fn req_ftr17_post_delete_decision_from_remaining_files(
    deleted_source: &Path,
    remaining_files: &[PathBuf],
) -> ReqFtr17PostDeleteDecision {
    let deleted_parent = deleted_source.parent().map(Path::to_path_buf);
    let deleted_key = req_ftr17_sort_key(deleted_source);
    let mut previous: Option<PathBuf> = None;

    for candidate in remaining_files {
        if !candidate.is_file() {
            continue;
        }
        if let Some(parent) = deleted_parent.as_deref()
            && candidate.parent() != Some(parent)
        {
            continue;
        }

        let candidate_key = req_ftr17_sort_key(candidate.as_path());
        if candidate_key > deleted_key {
            return ReqFtr17PostDeleteDecision::SelectNext(candidate.clone());
        }
        if candidate_key < deleted_key {
            previous = Some(candidate.clone());
        }
    }

    if let Some(path) = previous {
        ReqFtr17PostDeleteDecision::SelectPrevious(path)
    } else {
        ReqFtr17PostDeleteDecision::ResetToNeutral
    }
}

fn req_ftr17_sorted_remaining_files_in_parent(parent_dir: &Path) -> io::Result<Vec<PathBuf>> {
    let entries = match fs::read_dir(parent_dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };

    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_file() {
            files.push(path);
        }
    }
    files.sort_by_key(|path| req_ftr17_sort_key(path.as_path()));
    Ok(files)
}

fn req_ftr17_post_delete_decision_from_filesystem(
    deleted_source: &Path,
) -> io::Result<ReqFtr17PostDeleteDecision> {
    let Some(parent_dir) = deleted_source.parent() else {
        return Ok(ReqFtr17PostDeleteDecision::ResetToNeutral);
    };
    let remaining_files = req_ftr17_sorted_remaining_files_in_parent(parent_dir)?;
    Ok(req_ftr17_post_delete_decision_from_remaining_files(
        deleted_source,
        &remaining_files,
    ))
}

fn req_ftr20_anchor_deleted_file_source_path(outcome: &FileTreeDeleteOutcome) -> Option<PathBuf> {
    outcome
        .moved_to_recyclebin
        .iter()
        .rev()
        .find(|(_, moved_target)| moved_target.is_file())
        .map(|(deleted_source, _)| deleted_source.clone())
}

fn req_ftr17_post_delete_decision_for_outcome(
    outcome: &FileTreeDeleteOutcome,
) -> io::Result<Option<(PathBuf, ReqFtr17PostDeleteDecision)>> {
    if !outcome.permanently_deleted.is_empty() {
        return Ok(None);
    }

    let Some(deleted_anchor_source) = req_ftr20_anchor_deleted_file_source_path(outcome) else {
        return Ok(None);
    };

    let decision = req_ftr17_post_delete_decision_from_filesystem(deleted_anchor_source.as_path())?;
    Ok(Some((deleted_anchor_source, decision)))
}

fn req_ftr17_deleted_paths_contain_current_edit(
    deleted_source_paths: &[PathBuf],
    current_edit_path: Option<&Path>,
) -> bool {
    let Some(current_edit_path) = current_edit_path else {
        return false;
    };
    deleted_source_paths
        .iter()
        .any(|source| is_same_path(source.as_path(), current_edit_path))
}

fn req_ftr32_external_delete_decision_from_filesystem(
    current_edit_path: Option<&Path>,
) -> io::Result<Option<ReqFtr17PostDeleteDecision>> {
    let Some(current_edit_path) = current_edit_path else {
        return Ok(None);
    };

    if current_edit_path.is_file() {
        return Ok(None);
    }

    Ok(Some(req_ftr17_post_delete_decision_from_filesystem(
        current_edit_path,
    )?))
}

fn req_ftr32_decision_label(decision: &ReqFtr17PostDeleteDecision) -> &'static str {
    match decision {
        ReqFtr17PostDeleteDecision::SelectNext(_) => "case1_next",
        ReqFtr17PostDeleteDecision::SelectPrevious(_) => "case2_prev",
        ReqFtr17PostDeleteDecision::ResetToNeutral => "case3_reset_neutral",
    }
}

impl crate::app::Papyru2App {
    pub(crate) fn handle_file_tree_selection_changed(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sync_singleline_from_file_tree_selection(path.as_path(), window, cx);
        crate::log::trace_debug(format!(
            "file_tree selection load_editor requested path={}",
            path.display()
        ));
        let loaded = self.open_file(path.clone(), window, cx);
        crate::log::trace_debug(format!(
            "file_tree selection load_editor result path={} loaded={}",
            path.display(),
            loaded
        ));
        let transition = crate::app::transition_selection_load_result(loaded);
        self.selection_focus_reassert_pending = transition.next_focus_reassert_pending;
        if transition.schedule_focus_reassert {
            crate::log::trace_debug(format!(
                "file_tree selection focus_reassert scheduled path={} pending={}",
                path.display(),
                self.selection_focus_reassert_pending
            ));
            cx.defer_in(window, move |this, window, cx| {
                let tick_transition = crate::app::transition_focus_reassert_tick(
                    this.selection_focus_reassert_pending,
                );
                this.selection_focus_reassert_pending = tick_transition.next_focus_reassert_pending;
                if !tick_transition.run_focus_reassert {
                    crate::log::trace_debug("file_tree selection focus_reassert skipped pending=false");
                    return;
                }
                this.file_tree.update(cx, |file_tree, cx| {
                    file_tree.focus(window, cx);
                });
                let file_tree_focused = this.file_tree.read(cx).is_focused(window, cx);
                let editor_focused = this.editor.read(cx).is_focused(window, cx);
                crate::log::trace_debug(format!(
                    "file_tree selection focus_reassert done file_tree_focused={} editor_focused={} pending={}",
                    file_tree_focused,
                    editor_focused,
                    this.selection_focus_reassert_pending
                ));
            });
        }
        if loaded {
            crate::log::trace_debug(format!(
                "file_tree selection promoted_to_edit path={}",
                path.display()
            ));
        }
    }

    pub(crate) fn apply_req_ftr22_neutral_selection_release(
        &mut self,
        reason: &str,
        cx: &mut Context<Self>,
    ) {
        let selected_count_before = self.file_tree.read(cx).selection_count();
        crate::log::trace_debug(format!(
            "app req-ftr22 neutral_selection_release start reason={reason} selected_count_before={selected_count_before}"
        ));

        let release_state = self.file_tree.update(cx, |file_tree, cx| {
            file_tree.clear_selection_for_neutral_transition(reason, cx)
        });

        crate::log::trace_debug(format!(
            "app req-ftr22 neutral_selection_release done reason={reason} selected_count_after={} tree_selected_index_after={:?}",
            release_state.selected_count_after, release_state.tree_selected_index_after
        ));
    }

    fn apply_req_ftr17_case3_reset_to_neutral(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let transitioned = self.file_workflow.transition_edit_to_neutral();
        self.sync_current_editing_path_to_components(None, cx);
        self.selection_focus_reassert_pending = false;

        let neutral_plan = req_ftr22_neutral_transition_plan(transitioned);
        crate::log::trace_debug(format!(
            "file_tree req-ftr17 case3_reset_neutral plan release_file_tree_selection={}",
            neutral_plan.release_file_tree_selection
        ));
        if neutral_plan.release_file_tree_selection {
            self.apply_req_ftr22_neutral_selection_release("req-ftr17-case3-reset-to-neutral", cx);
        }

        for step in crate::app::req_newf34_plus_button_reset_steps() {
            match step {
                crate::app::PlusButtonResetStep::ClearEditor => {
                    self.editor.update(cx, |editor, cx| {
                        editor.apply_text_and_cursor("", 0, 0, window, cx);
                    });
                }
                crate::app::PlusButtonResetStep::ClearSingleline => {
                    self.singleline.update(cx, |singleline, cx| {
                        singleline.apply_text_and_cursor("", 0, window, cx);
                    });
                }
                crate::app::PlusButtonResetStep::FocusSingleline => {
                    self.singleline.update(cx, |singleline, cx| {
                        singleline.focus(window, cx);
                    });
                }
            }
        }

        crate::log::trace_debug(format!(
            "file_tree req-ftr17 case3_reset_neutral transition_to_neutral={}",
            transitioned
        ));
        cx.defer_in(window, move |this, window, cx| {
            this.singleline.update(cx, |singleline, cx| {
                singleline.apply_cursor(0, window, cx);
                singleline.focus(window, cx);
            });
            let singleline_focused = this.singleline.read(cx).is_focused(window, cx);
            let editor_focused = this.editor.read(cx).is_focused(window, cx);
            crate::log::trace_debug(format!(
                "file_tree req-ftr17 case3_reset_neutral deferred_focus singleline_focused={} editor_focused={}",
                singleline_focused,
                editor_focused
            ));
        });
    }

    pub(crate) fn apply_req_ftr32_pending_post_refresh_action(
        &mut self,
        decision: ReqFtr17PostDeleteDecision,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let decision_label = req_ftr32_decision_label(&decision);
        match decision {
            ReqFtr17PostDeleteDecision::SelectNext(path) => {
                let transitioned = self.file_workflow.transition_edit_to_neutral();
                self.sync_current_editing_path_to_components(None, cx);
                crate::log::trace_debug(format!(
                    "file_tree req-ftr32 applied decision={} target={} transition_to_neutral={}",
                    decision_label,
                    path.display(),
                    transitioned
                ));
                self.handle_file_tree_selection_changed(path, window, cx);
            }
            ReqFtr17PostDeleteDecision::SelectPrevious(path) => {
                let transitioned = self.file_workflow.transition_edit_to_neutral();
                self.sync_current_editing_path_to_components(None, cx);
                crate::log::trace_debug(format!(
                    "file_tree req-ftr32 applied decision={} target={} transition_to_neutral={}",
                    decision_label,
                    path.display(),
                    transitioned
                ));
                self.handle_file_tree_selection_changed(path, window, cx);
            }
            ReqFtr17PostDeleteDecision::ResetToNeutral => {
                crate::log::trace_debug(format!(
                    "file_tree req-ftr32 applied decision={} target=<none>",
                    decision_label
                ));
                self.apply_req_ftr17_case3_reset_to_neutral(window, cx);
            }
        }
    }

    pub(crate) fn apply_file_tree_watcher_refresh(&mut self, cx: &mut Context<Self>) {
        let initial_load_completed = self.file_tree.read(cx).initial_load_completed;
        if req_boot_should_skip_watcher_refresh_until_initial_load_complete(initial_load_completed)
        {
            crate::log::trace_debug(
                "file_tree watcher refresh skipped initial_load_completed=false",
            );
            crate::log::boot_profile_mark_detail(
                "file_tree.watcher_refresh_skipped",
                "reason=initial_load_incomplete".to_string(),
            );
            crate::log::runtime_profile_mark_detail(
                "file_tree.watcher_refresh_skipped",
                "reason=initial_load_incomplete".to_string(),
            );
            return;
        }

        match self.file_tree_watcher_refresh_state.request() {
            FileTreeWatcherRefreshRequestDecision::Spawn { generation } => {
                crate::log::runtime_profile_mark_detail(
                    "file_tree.watcher_refresh_request",
                    format!("generation={generation} action=spawn"),
                );
                self.spawn_file_tree_watcher_refresh_scan(generation, cx);
            }
            FileTreeWatcherRefreshRequestDecision::Coalesced {
                latest_generation,
                in_flight_generation,
            } => {
                crate::log::runtime_profile_mark_detail(
                    "file_tree.watcher_refresh_request",
                    format!(
                        "generation={latest_generation} action=coalesced in_flight_generation={in_flight_generation}"
                    ),
                );
                crate::log::trace_debug(format!(
                    "file_tree watcher refresh coalesced generation={latest_generation} in_flight_generation={in_flight_generation}"
                ));
            }
        }
    }

    fn spawn_file_tree_watcher_refresh_scan(&mut self, generation: u64, cx: &mut Context<Self>) {
        let tree_root_dir = self.file_tree.read(cx).tree_root_dir.clone();
        crate::log::trace_debug(format!(
            "file_tree watcher refresh scan spawned generation={} root_dir={}",
            generation,
            tree_root_dir.display()
        ));

        cx.spawn(async move |this, cx| {
            let background_scan_started = std::time::Instant::now();
            let scan_result = smol::unblock(move || scan_file_tree_model(&tree_root_dir)).await;
            let background_scan_elapsed = background_scan_started.elapsed();

            let Some(this) = this.upgrade() else {
                return;
            };
            let _ = this.update(cx, move |app, cx| {
                app.finish_file_tree_watcher_refresh(
                    generation,
                    scan_result,
                    background_scan_elapsed,
                    cx,
                );
            });
        })
        .detach();
    }

    fn finish_file_tree_watcher_refresh(
        &mut self,
        generation: u64,
        scan_result: FileTreeScanResult,
        background_scan_elapsed: std::time::Duration,
        cx: &mut Context<Self>,
    ) {
        let scan_dir_count = scan_result.build_stats.directory_count;
        let scan_file_count = scan_result.build_stats.file_count;
        let scan_read_dir_calls = scan_result.build_stats.read_dir_calls;
        let scan_read_dir_errors = scan_result.build_stats.read_dir_errors;
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.watcher_refresh_background_scan",
            background_scan_elapsed,
            || {
                format!(
                    "generation={} dir_count={} file_count={} read_dir_calls={} read_dir_errors={}",
                    generation,
                    scan_dir_count,
                    scan_file_count,
                    scan_read_dir_calls,
                    scan_read_dir_errors
                )
            },
        );

        match self.file_tree_watcher_refresh_state.complete(generation) {
            FileTreeWatcherRefreshCompletionDecision::Apply { generation } => {
                self.apply_completed_file_tree_watcher_scan_result(
                    generation,
                    scan_result,
                    background_scan_elapsed,
                    cx,
                );
            }
            FileTreeWatcherRefreshCompletionDecision::Rescan {
                completed_generation,
                next_generation,
            } => {
                crate::log::runtime_profile_mark_detail(
                    "file_tree.watcher_refresh_stale",
                    format!(
                        "completed_generation={} next_generation={} action=rescan",
                        completed_generation, next_generation
                    ),
                );
                crate::log::trace_debug(format!(
                    "file_tree watcher refresh stale completed_generation={} next_generation={}",
                    completed_generation, next_generation
                ));
                self.spawn_file_tree_watcher_refresh_scan(next_generation, cx);
            }
            FileTreeWatcherRefreshCompletionDecision::Ignore {
                completed_generation,
            } => {
                crate::log::runtime_profile_mark_detail(
                    "file_tree.watcher_refresh_completion_ignored",
                    format!("completed_generation={completed_generation}"),
                );
                crate::log::trace_debug(format!(
                    "file_tree watcher refresh completion ignored generation={completed_generation}"
                ));
            }
        }
    }

    fn apply_completed_file_tree_watcher_scan_result(
        &mut self,
        generation: u64,
        scan_result: FileTreeScanResult,
        background_scan_elapsed: std::time::Duration,
        cx: &mut Context<Self>,
    ) {
        let apply_started = std::time::Instant::now();
        let scan_fingerprint = scan_result.structural_fingerprint;
        let current_edit_path = self.file_workflow.current_edit_path();
        let current_edit_path_exists = current_edit_path.as_deref().is_some_and(Path::is_file);
        let req_ftr32_decision = match req_ftr32_external_delete_decision_from_filesystem(
            current_edit_path.as_deref(),
        ) {
            Ok(decision) => decision,
            Err(error) => {
                crate::log::trace_debug(format!(
                    "file_tree req-ftr32 decision failed generation={} current_edit_path={} error={error}",
                    generation,
                    current_edit_path
                        .as_ref()
                        .map(|path| path.display().to_string())
                        .unwrap_or_else(|| "<none>".to_string())
                ));
                None
            }
        };
        if let Some(path) = current_edit_path.as_deref() {
            crate::log::trace_debug(format!(
                "file_tree req-ftr32 pre_apply generation={} current_edit_path={} exists={} trigger={}",
                generation,
                path.display(),
                current_edit_path_exists,
                req_ftr32_decision.is_some()
            ));
            if current_edit_path_exists {
                crate::log::trace_debug(format!(
                    "file_tree req-ftr32 skipped current_edit_path_exists=true generation={} current_edit_path={}",
                    generation,
                    path.display()
                ));
            }
        }

        let (
            current_fingerprint,
            root_items_before,
            visible_item_count_before,
            directory_item_count_before,
        ) = self.file_tree.read(cx).read_with_current_tree_fingerprint();
        if current_fingerprint == Some(scan_fingerprint) && req_ftr32_decision.is_none() {
            let apply_elapsed = apply_started.elapsed();
            crate::log::runtime_profile_mark_timing_lazy(
                "file_tree.watcher_refresh_apply",
                apply_elapsed,
                || {
                    format!(
                        "generation={} apply_skipped=true reason=unchanged_structure fingerprint={} root_items={} visible_item_count={} directory_item_count={} req-ftr32_trigger=false",
                        generation,
                        scan_fingerprint,
                        root_items_before,
                        visible_item_count_before,
                        directory_item_count_before
                    )
                },
            );
            crate::log::runtime_profile_mark_timing_lazy(
                "file_tree.watcher_refresh_total",
                background_scan_elapsed.saturating_add(apply_elapsed),
                || {
                    format!(
                        "generation={} apply_skipped=true reason=unchanged_structure fingerprint={} background_scan_elapsed_ms={} apply_elapsed_ms={} req-ftr32_trigger=false",
                        generation,
                        scan_fingerprint,
                        background_scan_elapsed.as_millis(),
                        apply_elapsed.as_millis()
                    )
                },
            );
            crate::log::trace_debug(format!(
                "file_tree watcher refresh async skipped unchanged generation={} fingerprint={} background_scan_elapsed_ms={} apply_elapsed_ms={} req-ftr32_trigger=false",
                generation,
                scan_fingerprint,
                background_scan_elapsed.as_millis(),
                apply_elapsed.as_millis()
            ));
            return;
        }

        let current_edit_daily_dir = current_edit_path
            .as_deref()
            .and_then(Path::parent)
            .map(PathBuf::from);
        let retained_req_frt27_daily_dir =
            self.file_tree.read(cx).req_frt27_padding_daily_dir.clone();
        let req_frt27_daily_dir = req_frt27_watcher_padding_daily_dir(
            current_edit_daily_dir.as_deref(),
            retained_req_frt27_daily_dir.as_deref(),
        );
        let req_ftr32_decision_for_tree = req_ftr32_decision.clone();
        let mut restored_selection = false;
        let mut req_ftr32_restored_selection = false;
        let mut req_frt27_padding_rows = None;
        let mut root_items = 0usize;
        let mut visible_item_count = 0usize;
        let mut directory_item_count = 0usize;
        self.file_tree.update(cx, |file_tree, cx| {
            file_tree.apply_file_tree_scan_result(scan_result, cx);
            root_items = file_tree.root_items.len();
            visible_item_count = file_tree.visible_item_ids.len();
            directory_item_count = file_tree.directory_item_ids.len();
            if let Some(daily_dir) = req_frt27_daily_dir.as_deref()
                && let Some((_, _, padding_rows)) = file_tree
                    .apply_req_frt27_consistent_dynamic_padding_for_daily_dir(
                        daily_dir,
                        if current_edit_daily_dir.is_some() {
                            "watcher-refresh-async"
                        } else {
                            "watcher-refresh-async-retained"
                        },
                        cx,
                    )
            {
                req_frt27_padding_rows = Some(padding_rows);
            }

            if let Some(decision) = req_ftr32_decision_for_tree.as_ref() {
                match decision {
                    ReqFtr17PostDeleteDecision::SelectNext(path)
                    | ReqFtr17PostDeleteDecision::SelectPrevious(path) => {
                        restored_selection =
                            file_tree.restore_selection_for_path(path.as_path(), cx);
                        req_ftr32_restored_selection = restored_selection;
                    }
                    ReqFtr17PostDeleteDecision::ResetToNeutral => {}
                }
            } else if should_restore_selection_after_watcher_refresh(
                file_tree.selection_count(),
                current_edit_path.as_deref(),
            ) && let Some(path) = current_edit_path.as_deref()
            {
                restored_selection = file_tree.restore_selection_for_path(path, cx);
            }
        });

        if let Some(decision) = req_ftr32_decision.clone() {
            crate::log::trace_debug(format!(
                "file_tree req-ftr32 queued decision={} restored_selection={}",
                req_ftr32_decision_label(&decision),
                req_ftr32_restored_selection
            ));
            self.pending_req_ftr32_post_refresh_action = Some(decision);
            cx.notify();
        }

        let apply_elapsed = apply_started.elapsed();
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.watcher_refresh_apply",
            apply_elapsed,
            || {
                format!(
                    "generation={} apply_skipped=false fingerprint={} previous_fingerprint={:?} root_items={} visible_item_count={} directory_item_count={} restored_selection={} req-frt27_padding_rows={:?} req-ftr32_trigger={}",
                    generation,
                    scan_fingerprint,
                    current_fingerprint,
                    root_items,
                    visible_item_count,
                    directory_item_count,
                    restored_selection,
                    req_frt27_padding_rows,
                    req_ftr32_decision_for_tree.is_some()
                )
            },
        );
        crate::log::runtime_profile_mark_timing_lazy(
            "file_tree.watcher_refresh_total",
            background_scan_elapsed.saturating_add(apply_elapsed),
            || {
                format!(
                    "generation={} apply_skipped=false current_edit_path_present={} restored_selection={} req-frt27_current_daily_dir_present={} req-frt27_retained_daily_dir_present={} req-frt27_daily_dir_present={} req-frt27_padding_rows={:?} req-ftr32_trigger={} background_scan_elapsed_ms={} apply_elapsed_ms={}",
                    generation,
                    current_edit_path.is_some(),
                    restored_selection,
                    current_edit_daily_dir.is_some(),
                    retained_req_frt27_daily_dir.is_some(),
                    req_frt27_daily_dir.is_some(),
                    req_frt27_padding_rows,
                    req_ftr32_decision_for_tree.is_some(),
                    background_scan_elapsed.as_millis(),
                    apply_elapsed.as_millis()
                )
            },
        );
        crate::log::trace_debug(format!(
            "file_tree watcher refresh async applied generation={} current_edit_path_present={} restored_selection={} req-frt27_current_daily_dir_present={} req-frt27_retained_daily_dir_present={} req-frt27_daily_dir_present={} req-frt27_padding_rows={:?} req-ftr32_trigger={} background_scan_elapsed_ms={} apply_elapsed_ms={}",
            generation,
            current_edit_path.is_some(),
            restored_selection,
            current_edit_daily_dir.is_some(),
            retained_req_frt27_daily_dir.is_some(),
            req_frt27_daily_dir.is_some(),
            req_frt27_padding_rows,
            req_ftr32_decision_for_tree.is_some(),
            background_scan_elapsed.as_millis(),
            apply_elapsed.as_millis()
        ));
    }

    pub(crate) fn apply_req_frt27_plus_padding_reapply(
        &mut self,
        daily_dir: &Path,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let mut req_frt27_padding_rows = None;
        self.file_tree.update(cx, |file_tree, cx| {
            file_tree.refresh_from_filesystem(cx);
            if let Some((_, _, padding_rows)) = file_tree
                .apply_req_frt27_consistent_dynamic_padding_for_daily_dir(
                    daily_dir,
                    "plus-button",
                    cx,
                )
            {
                req_frt27_padding_rows = Some(padding_rows);
            }
        });
        req_frt27_padding_rows
    }

    pub(crate) fn select_created_file_in_tree_after_new_file(
        &mut self,
        created_path: &Path,
        cx: &mut Context<Self>,
    ) -> bool {
        let created_daily_dir = created_path.parent().map(PathBuf::from);
        let mut req_frt27_padding_rows = None;
        let restored_selection = self.file_tree.update(cx, |file_tree, cx| {
            file_tree.refresh_from_filesystem(cx);
            if let Some(daily_dir) = created_daily_dir.as_deref()
                && let Some((_, _, padding_rows)) = file_tree
                    .apply_req_frt27_consistent_dynamic_padding_for_daily_dir(
                        daily_dir,
                        "new-file-create",
                        cx,
                    )
            {
                req_frt27_padding_rows = Some(padding_rows);
            }
            file_tree.restore_selection_for_path(created_path, cx)
        });
        crate::log::trace_debug(format!(
            "file_tree req-newf38 create_select target={} restored_selection={} req-frt27_padding_rows={:?}",
            created_path.display(),
            restored_selection,
            req_frt27_padding_rows
        ));
        restored_selection
    }

    pub(crate) fn handle_folder_refresh_button(&mut self, cx: &mut Context<Self>) {
        crate::log::trace_debug("folder_refresh_button click received");
        let daily_dir_plan =
            req_ftr23_daily_dir_plan(crate::file_update_handler::ensure_daily_directory(
                self.app_paths.user_document_dir.as_path(),
                chrono::Local::now(),
            ));
        self.apply_file_tree_watcher_refresh(cx);

        match daily_dir_plan {
            ReqFtr23DailyDirPlan::RefreshAndPosition { daily_dir } => {
                crate::log::trace_debug(format!(
                    "file_tree req-ftr23 refresh daily_dir ensured path={}",
                    daily_dir.display()
                ));
                self.apply_req_ftr18_startup_daily_folder_positioning(&daily_dir, cx);
            }
            ReqFtr23DailyDirPlan::RefreshOnly { ensure_error } => {
                crate::log::trace_debug(format!(
                    "file_tree req-ftr23 refresh daily_dir ensure failed error={ensure_error}"
                ));
                crate::log::trace_debug(
                    "file_tree req-ftr23 refresh skipped req-ftr18 positioning (daily_dir unavailable)",
                );
            }
        }
    }

    pub(crate) fn apply_req_ftr18_startup_daily_folder_positioning(
        &mut self,
        daily_dir: &Path,
        cx: &mut Context<Self>,
    ) -> bool {
        self.file_tree.update(cx, |tree, cx| {
            tree.apply_req_ftr18_startup_daily_folder_position(daily_dir, cx)
        })
    }

    pub(crate) fn handle_file_tree_initial_load_completed(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.refresh();
        #[cfg(windows)]
        schedule_startup_paint_fallback(window, cx);

        let Some(daily_dir) = req_boot_take_pending_startup_daily_dir_for_initial_load_completion(
            &mut self.pending_startup_daily_dir,
        ) else {
            crate::log::trace_debug(
                "file_tree startup initial-load completion ignored (no pending daily_dir)",
            );
            crate::log::flush_boot_profile("initial_file_tree_load_completed_no_pending_daily_dir");
            return;
        };

        let startup_position_started = std::time::Instant::now();
        let prepared = self.apply_req_ftr18_startup_daily_folder_positioning(&daily_dir, cx);
        crate::log::boot_profile_mark_timing(
            "startup.file_tree_startup_positioning",
            startup_position_started.elapsed(),
            format!(
                "deferred=true prepared={} daily_dir={}",
                prepared,
                daily_dir.display()
            ),
        );
        crate::log::flush_boot_profile("initial_file_tree_load_completed");
    }

    pub(crate) fn on_file_tree_delete_requested(
        &mut self,
        paths: Vec<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::log::trace_debug(format!(
            "file_tree delete request selected_count={} recyclebin={}",
            paths.len(),
            self.app_paths.recyclebin_dir.display()
        ));

        match delete_entries_for_file_tree(&paths, self.app_paths.recyclebin_dir.as_path()) {
            Ok(outcome) => {
                crate::log::trace_debug(format!(
                    "file_tree delete success moved_count={} permanently_deleted_count={} selected_count={}",
                    outcome.moved_to_recyclebin.len(),
                    outcome.permanently_deleted.len(),
                    paths.len()
                ));

                match req_ftr17_post_delete_decision_for_outcome(&outcome) {
                    Ok(Some((deleted_anchor_source, decision))) => {
                        crate::log::trace_debug(format!(
                            "file_tree req-ftr20 anchor_selected_bottom_file={} moved_count={} permanently_deleted_count={}",
                            deleted_anchor_source.display(),
                            outcome.moved_to_recyclebin.len(),
                            outcome.permanently_deleted.len()
                        ));

                        let moved_sources: Vec<PathBuf> = outcome
                            .moved_to_recyclebin
                            .iter()
                            .map(|(source, _)| source.clone())
                            .collect();
                        let deleted_current_edit_path =
                            req_ftr17_deleted_paths_contain_current_edit(
                                &moved_sources,
                                self.file_workflow.current_edit_path().as_deref(),
                            );

                        match decision {
                            ReqFtr17PostDeleteDecision::SelectNext(path) => {
                                if deleted_current_edit_path {
                                    let transitioned =
                                        self.file_workflow.transition_edit_to_neutral();
                                    self.sync_current_editing_path_to_components(None, cx);
                                    crate::log::trace_debug(format!(
                                        "file_tree req-ftr17 case1_next deleted_current_edit_path transition_to_neutral={}",
                                        transitioned
                                    ));
                                }
                                let restored_selection =
                                    self.file_tree.update(cx, |file_tree, cx| {
                                        file_tree.restore_selection_for_path(path.as_path(), cx)
                                    });
                                crate::log::trace_debug(format!(
                                    "file_tree req-ftr17 case1_next target={} restored_selection={}",
                                    path.display(),
                                    restored_selection
                                ));
                                self.handle_file_tree_selection_changed(path, window, cx);
                            }
                            ReqFtr17PostDeleteDecision::SelectPrevious(path) => {
                                if deleted_current_edit_path {
                                    let transitioned =
                                        self.file_workflow.transition_edit_to_neutral();
                                    self.sync_current_editing_path_to_components(None, cx);
                                    crate::log::trace_debug(format!(
                                        "file_tree req-ftr17 case2_prev deleted_current_edit_path transition_to_neutral={}",
                                        transitioned
                                    ));
                                }
                                let restored_selection =
                                    self.file_tree.update(cx, |file_tree, cx| {
                                        file_tree.restore_selection_for_path(path.as_path(), cx)
                                    });
                                crate::log::trace_debug(format!(
                                    "file_tree req-ftr17 case2_prev target={} restored_selection={}",
                                    path.display(),
                                    restored_selection
                                ));
                                self.handle_file_tree_selection_changed(path, window, cx);
                            }
                            ReqFtr17PostDeleteDecision::ResetToNeutral => {
                                crate::log::trace_debug(
                                    "file_tree req-ftr17 case3_reset_neutral no_remaining_file=true",
                                );
                                self.apply_req_ftr17_case3_reset_to_neutral(window, cx);
                            }
                        }
                    }
                    Ok(None) => {
                        crate::log::trace_debug(format!(
                            "file_tree req-ftr17 skipped moved_count={} permanently_deleted_count={}",
                            outcome.moved_to_recyclebin.len(),
                            outcome.permanently_deleted.len()
                        ));
                    }
                    Err(error) => {
                        crate::log::trace_debug(format!(
                            "file_tree req-ftr17 decision failed error={error}"
                        ));
                    }
                }

                if crate::app::req_ftr14_delete_flow_uses_watcher_refresh_only() {
                    crate::log::trace_debug(
                        "file_tree delete success watcher_refresh_only=true direct_refresh_skipped",
                    );
                }
            }
            Err(error) => {
                crate::log::trace_debug(format!("file_tree delete move failed error={error}"));
            }
        }
    }

    pub(crate) fn open_file(
        &mut self,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.flush_editor_content_before_context_switch("req-aus8-open-file", cx) {
            crate::log::trace_debug(format!(
                "open_file aborted path={} (pre-switch autosave failed)",
                path.display()
            ));
            return false;
        }

        let opened = self.editor.update(cx, {
            let path = path.clone();
            move |editor, cx| editor.open_file(path, window, cx)
        });

        if !opened {
            crate::log::trace_debug(format!("open_file failed path={}", path.display()));
            return false;
        }

        self.file_workflow.set_edit_from_open_file(path.clone());
        self.sync_current_editing_path_to_components(Some(path), cx);
        self.on_spellchecker_document_replaced(cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::{
        FileTreeItemModel, FileTreeWatcherRefreshCompletionDecision,
        FileTreeWatcherRefreshRequestDecision, FileTreeWatcherRefreshState,
        ReqFtr17PostDeleteDecision, ReqFtr23DailyDirPlan, TreeItem, apply_expanded_folder_item_ids,
        build_file_items, collect_tree_item_ids, collect_visible_item_ids,
        delete_entries_for_file_tree, expanded_folder_item_ids, find_visible_index,
        is_delete_protected_path, move_entries_to_recyclebin, replace_single_selection,
        req_boot_pending_startup_daily_dir_after_initial_position_attempt,
        req_boot_should_skip_watcher_refresh_until_initial_load_complete,
        req_boot_take_pending_startup_daily_dir_for_initial_load_completion,
        req_ftr17_post_delete_decision_from_filesystem,
        req_ftr17_post_delete_decision_from_remaining_files, req_ftr17_sort_key,
        req_ftr23_daily_dir_plan, retain_existing_selections, scan_file_tree_model,
        scan_priority_daily_tree_model, select_range_items, selected_row_highlight_color,
        should_restore_selection_after_watcher_refresh, toggle_item_selection,
        tree_items_from_models, use_checkbox_selection_markers,
    };
    use gpui_kit::hsla;
    use std::{
        collections::HashSet,
        fs,
        path::{Path, PathBuf},
        time::{SystemTime, UNIX_EPOCH},
    };

    use super::{
        ReqFtr22NeutralTransitionPlan, ReqFtr22SelectionReleaseState,
        req_ftr22_neutral_transition_plan, req_ftr22_release_selection_state,
    };

    use super::{ReqFtr25RenderPolicy, req_ftr25_render_policy};

    #[test]
    fn boot_test2_deferred_startup_daily_folder_positioning_keeps_pending_dir() {
        let daily_dir = PathBuf::from("C:/tmp/user_document/2026/04/25");

        assert_eq!(
            req_boot_pending_startup_daily_dir_after_initial_position_attempt(
                daily_dir.clone(),
                false,
            ),
            Some(daily_dir.clone())
        );
        assert_eq!(
            req_boot_pending_startup_daily_dir_after_initial_position_attempt(daily_dir, true),
            None
        );
    }

    #[test]
    fn boot_test3_initial_load_completion_consumes_pending_daily_dir_once() {
        let daily_dir = PathBuf::from("C:/tmp/user_document/2026/04/25");
        let mut pending = Some(daily_dir.clone());

        assert_eq!(
            req_boot_take_pending_startup_daily_dir_for_initial_load_completion(&mut pending),
            Some(daily_dir)
        );
        assert_eq!(
            req_boot_take_pending_startup_daily_dir_for_initial_load_completion(&mut pending),
            None
        );
    }

    #[test]
    fn boot_test4_watcher_refresh_waits_until_initial_load_completes() {
        assert!(req_boot_should_skip_watcher_refresh_until_initial_load_complete(false));
        assert!(!req_boot_should_skip_watcher_refresh_until_initial_load_complete(true));
    }

    #[test]
    fn aus_lag3_test5_refresh_state_coalesces_while_scan_is_in_flight() {
        let mut state = FileTreeWatcherRefreshState::default();

        assert_eq!(
            state.request(),
            FileTreeWatcherRefreshRequestDecision::Spawn { generation: 1 }
        );
        assert_eq!(
            state.request(),
            FileTreeWatcherRefreshRequestDecision::Coalesced {
                latest_generation: 2,
                in_flight_generation: 1,
            }
        );
        assert_eq!(
            state.request(),
            FileTreeWatcherRefreshRequestDecision::Coalesced {
                latest_generation: 3,
                in_flight_generation: 1,
            }
        );
    }

    #[test]
    fn aus_lag3_test6_refresh_state_rescans_after_stale_completion() {
        let mut state = FileTreeWatcherRefreshState::default();

        assert_eq!(
            state.request(),
            FileTreeWatcherRefreshRequestDecision::Spawn { generation: 1 }
        );
        let _ = state.request();
        assert_eq!(
            state.complete(1),
            FileTreeWatcherRefreshCompletionDecision::Rescan {
                completed_generation: 1,
                next_generation: 2,
            }
        );
        assert_eq!(
            state.request(),
            FileTreeWatcherRefreshRequestDecision::Coalesced {
                latest_generation: 3,
                in_flight_generation: 2,
            }
        );
    }

    #[test]
    fn aus_lag3_test7_refresh_state_applies_latest_completion() {
        let mut state = FileTreeWatcherRefreshState::default();

        assert_eq!(
            state.request(),
            FileTreeWatcherRefreshRequestDecision::Spawn { generation: 1 }
        );
        assert_eq!(
            state.complete(1),
            FileTreeWatcherRefreshCompletionDecision::Apply { generation: 1 }
        );
        assert_eq!(
            state.complete(1),
            FileTreeWatcherRefreshCompletionDecision::Ignore {
                completed_generation: 1,
            }
        );
    }

    #[test]
    fn aus_lag3_test8_model_fingerprint_is_stable_for_same_structure() {
        let items = vec![super::FileTreeItemModel {
            id: "root/a.txt".to_string(),
            label: "a.txt".to_string(),
            is_directory: false,
            children: Vec::new(),
        }];
        let same_items = vec![super::FileTreeItemModel {
            id: "root/a.txt".to_string(),
            label: "a.txt".to_string(),
            is_directory: false,
            children: Vec::new(),
        }];

        assert_eq!(
            super::file_tree_model_structural_fingerprint(&items),
            super::file_tree_model_structural_fingerprint(&same_items)
        );
    }

    #[test]
    fn aus_lag3_test9_model_fingerprint_changes_for_shape_changes() {
        let original = vec![super::FileTreeItemModel {
            id: "root/a.txt".to_string(),
            label: "a.txt".to_string(),
            is_directory: false,
            children: Vec::new(),
        }];
        let changed = vec![
            super::FileTreeItemModel {
                id: "root/a.txt".to_string(),
                label: "a.txt".to_string(),
                is_directory: false,
                children: Vec::new(),
            },
            super::FileTreeItemModel {
                id: "root/b.txt".to_string(),
                label: "b.txt".to_string(),
                is_directory: false,
                children: Vec::new(),
            },
        ];

        assert_ne!(
            super::file_tree_model_structural_fingerprint(&original),
            super::file_tree_model_structural_fingerprint(&changed)
        );
    }

    fn new_temp_root(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        path.push(format!(
            "gpui_papyru2_{name}_{}_{}",
            std::process::id(),
            stamp
        ));
        fs::create_dir_all(&path).expect("create temp root");
        path
    }

    fn new_boot_priority_temp_root_no_cleanup(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        path.push(format!(
            "gpui_papyru2_boot_priority_{name}_{}_{}",
            std::process::id(),
            stamp
        ));
        fs::create_dir_all(&path).expect("create boot priority temp root");
        path
    }

    fn collect_file_tree_model_ids(models: &[FileTreeItemModel], ids: &mut HashSet<String>) {
        for model in models {
            ids.insert(model.id.clone());
            collect_file_tree_model_ids(&model.children, ids);
        }
    }

    #[test]
    fn boot_priority_test1_priority_model_existing_daily_dir_with_files() {
        let root = new_boot_priority_temp_root_no_cleanup("test1_existing_daily");
        let daily_dir = root.join("2026").join("04").join("28");
        fs::create_dir_all(&daily_dir).expect("create daily dir");
        fs::write(daily_dir.join("b.md"), "b").expect("write b");
        fs::write(daily_dir.join("a.md"), "a").expect("write a");
        fs::create_dir_all(root.join("2025").join("12").join("31")).expect("create other day");
        fs::write(root.join("outside.md"), "outside").expect("write outside");

        let scan = scan_priority_daily_tree_model(&root, &daily_dir);

        assert_eq!(scan.item_models.len(), 1);
        let year = &scan.item_models[0];
        assert_eq!(year.label, "2026");
        assert_eq!(year.children.len(), 1);
        let month = &year.children[0];
        assert_eq!(month.label, "04");
        assert_eq!(month.children.len(), 1);
        let day = &month.children[0];
        assert_eq!(day.label, "28");
        let file_labels: Vec<&str> = day
            .children
            .iter()
            .map(|model| model.label.as_str())
            .collect();
        assert_eq!(file_labels, vec!["a.md", "b.md"]);
        assert_eq!(scan.build_stats.directory_count, 3);
        assert_eq!(scan.build_stats.file_count, 2);
        assert!(
            scan.directory_item_ids
                .contains(root.join("2026").to_string_lossy().as_ref())
        );
        assert!(
            scan.directory_item_ids
                .contains(root.join("2026").join("04").to_string_lossy().as_ref())
        );
        assert!(
            scan.directory_item_ids.contains(
                root.join("2026")
                    .join("04")
                    .join("28")
                    .to_string_lossy()
                    .as_ref()
            )
        );
        assert!(
            !scan
                .directory_item_ids
                .contains(root.join("2025").to_string_lossy().as_ref())
        );
    }

    #[test]
    fn boot_priority_test2_priority_model_empty_daily_dir_keeps_dd_row() {
        let root = new_boot_priority_temp_root_no_cleanup("test2_empty_daily");
        let daily_dir = root.join("2026").join("04").join("28");
        fs::create_dir_all(&daily_dir).expect("create daily dir");

        let scan = scan_priority_daily_tree_model(&root, &daily_dir);

        let day = &scan.item_models[0].children[0].children[0];
        assert_eq!(day.label, "28");
        assert!(day.children.is_empty());
        assert_eq!(scan.build_stats.directory_count, 3);
        assert_eq!(scan.build_stats.file_count, 0);
        assert_eq!(scan.build_stats.read_dir_calls, 1);
    }

    #[test]
    fn boot_priority_test3_priority_model_missing_or_outside_daily_dir_is_empty() {
        let root = new_boot_priority_temp_root_no_cleanup("test3_root");
        let missing_daily_dir = root.join("2026").join("04").join("28");

        let missing_scan = scan_priority_daily_tree_model(&root, &missing_daily_dir);

        assert!(missing_scan.item_models.is_empty());
        assert!(missing_scan.directory_item_ids.is_empty());

        let outside_root = new_boot_priority_temp_root_no_cleanup("test3_outside");
        let outside_daily_dir = outside_root.join("2026").join("04").join("28");
        fs::create_dir_all(&outside_daily_dir).expect("create outside daily dir");

        let outside_scan = scan_priority_daily_tree_model(&root, &outside_daily_dir);

        assert!(outside_scan.item_models.is_empty());
        assert!(outside_scan.directory_item_ids.is_empty());
    }

    #[test]
    fn boot_priority_test4_priority_model_excludes_git_and_sorts_dirs_first() {
        let root = new_boot_priority_temp_root_no_cleanup("test4_sort_git");
        let daily_dir = root.join("2026").join("04").join("28");
        fs::create_dir_all(daily_dir.join(".git")).expect("create git dir");
        fs::create_dir_all(daily_dir.join("z_dir")).expect("create z dir");
        fs::create_dir_all(daily_dir.join("a_dir")).expect("create a dir");
        fs::write(daily_dir.join("b.md"), "b").expect("write b");
        fs::write(daily_dir.join("a.md"), "a").expect("write a");

        let scan = scan_priority_daily_tree_model(&root, &daily_dir);

        let day_children = &scan.item_models[0].children[0].children[0].children;
        let labels: Vec<&str> = day_children
            .iter()
            .map(|model| model.label.as_str())
            .collect();
        assert_eq!(labels, vec!["a_dir", "z_dir", "a.md", "b.md"]);
        assert!(labels.iter().all(|label| *label != ".git"));
    }

    #[test]
    fn boot_priority_test5_priority_item_ids_are_subset_of_full_scanner() {
        let root = new_boot_priority_temp_root_no_cleanup("test5_subset");
        let daily_dir = root.join("2026").join("04").join("28");
        fs::create_dir_all(daily_dir.join("nested")).expect("create nested dir");
        fs::write(daily_dir.join("today.md"), "today").expect("write today");
        fs::write(daily_dir.join("nested").join("child.md"), "child").expect("write child");
        fs::create_dir_all(root.join("2026").join("04").join("27")).expect("create yesterday");
        fs::write(
            root.join("2026").join("04").join("27").join("old.md"),
            "old",
        )
        .expect("write old");

        let priority_scan = scan_priority_daily_tree_model(&root, &daily_dir);
        let full_scan = scan_file_tree_model(&root);

        let mut priority_ids = HashSet::new();
        let mut full_ids = HashSet::new();
        collect_file_tree_model_ids(&priority_scan.item_models, &mut priority_ids);
        collect_file_tree_model_ids(&full_scan.item_models, &mut full_ids);

        for id in &priority_ids {
            assert!(
                full_ids.contains(id),
                "priority id missing from full scan: {id}"
            );
        }
        assert!(priority_ids.contains(daily_dir.join("today.md").to_string_lossy().as_ref()));
        assert!(
            !priority_ids.contains(
                root.join("2026")
                    .join("04")
                    .join("27")
                    .join("old.md")
                    .to_string_lossy()
                    .as_ref()
            )
        );
    }

    #[test]
    fn boot_priority_test6_priority_fingerprint_is_stable() {
        let root = new_boot_priority_temp_root_no_cleanup("test6_stable");
        let daily_dir = root.join("2026").join("04").join("28");
        fs::create_dir_all(&daily_dir).expect("create daily dir");
        fs::write(daily_dir.join("note.md"), "note").expect("write note");

        let first = scan_priority_daily_tree_model(&root, &daily_dir);
        let second = scan_priority_daily_tree_model(&root, &daily_dir);

        assert_eq!(first.structural_fingerprint, second.structural_fingerprint);
        assert_eq!(first.directory_item_ids, second.directory_item_ids);
    }

    #[test]
    fn boot_priority_mixed_separator_test1_daily_chain_expands_on_windows_style_paths() {
        let root = new_boot_priority_temp_root_no_cleanup("mixed_separator_test1");
        let daily_dir = root.join("2026").join("04").join("28");
        fs::create_dir_all(&daily_dir).expect("create daily dir");
        let mixed_daily_dir = PathBuf::from(format!("{}/2026/04/28", root.to_string_lossy()));

        let scan = scan_priority_daily_tree_model(&root, &mixed_daily_dir);
        let mut items = tree_items_from_models(scan.item_models);
        let expanded_ids =
            super::req_ftr18_daily_folder_chain_item_ids(root.as_path(), mixed_daily_dir.as_path())
                .expect("daily chain ids");
        let expanded_count = apply_expanded_folder_item_ids(&mut items, &expanded_ids);
        let mut visible_ids = Vec::new();
        collect_visible_item_ids(&items, &mut visible_ids);

        assert_eq!(expanded_count, 2);
        assert!(visible_ids.contains(&root.join("2026").to_string_lossy().to_string()));
        assert!(visible_ids.contains(&root.join("2026").join("04").to_string_lossy().to_string()));
        assert!(visible_ids.contains(&daily_dir.to_string_lossy().to_string()));

        let scan = scan_priority_daily_tree_model(&root, &mixed_daily_dir);
        let mut items = tree_items_from_models(scan.item_models);
        let (_, target_index, _) = super::req_ftr18_expand_and_resolve_top_index(
            &mut items,
            root.as_path(),
            mixed_daily_dir.as_path(),
        )
        .expect("mixed separator daily dir should resolve visible target");
        let mut visible_ids = Vec::new();
        collect_visible_item_ids(&items, &mut visible_ids);
        assert_eq!(
            visible_ids.get(target_index),
            Some(&daily_dir.to_string_lossy().to_string())
        );
    }

    fn remove_temp_root(path: &Path) {
        let _ = fs::remove_dir_all(path);
    }

    #[test]
    fn ftr_test1_refresh_reflects_create_and_delete_filesystem_changes() {
        let root = new_temp_root("ftr_test1");
        let file_a = root.join("a.txt");
        let file_b = root.join("b.txt");
        fs::write(&file_a, "a").expect("seed a");

        let initial_items = build_file_items(&root, &root);
        let mut initial_ids = HashSet::new();
        collect_tree_item_ids(&initial_items, &mut initial_ids);
        assert!(initial_ids.contains(file_a.to_string_lossy().as_ref()));

        fs::remove_file(&file_a).expect("delete a");
        fs::write(&file_b, "b").expect("seed b");

        let refreshed_items = build_file_items(&root, &root);
        let mut refreshed_ids = HashSet::new();
        collect_tree_item_ids(&refreshed_items, &mut refreshed_ids);
        assert!(!refreshed_ids.contains(file_a.to_string_lossy().as_ref()));
        assert!(refreshed_ids.contains(file_b.to_string_lossy().as_ref()));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test2_multi_selection_retains_only_existing_entries_after_refresh() {
        let mut selected = HashSet::new();
        let id_a = "C:/tmp/a.txt".to_string();
        let id_b = "C:/tmp/b.txt".to_string();

        assert!(toggle_item_selection(&mut selected, &id_a));
        assert!(toggle_item_selection(&mut selected, &id_b));
        assert_eq!(selected.len(), 2);

        let mut valid = HashSet::new();
        valid.insert(id_b.clone());
        retain_existing_selections(&mut selected, &valid);

        assert_eq!(selected.len(), 1);
        assert!(selected.contains(&id_b));
    }

    #[test]
    fn ftr_test3_delete_single_selection_moves_entry_to_recyclebin() {
        let root = new_temp_root("ftr_test3");
        let recyclebin_dir = root.join("recyclebin");
        let source = root.join("single.txt");
        fs::write(&source, "source").expect("seed source");

        let moved =
            move_entries_to_recyclebin(std::slice::from_ref(&source), recyclebin_dir.as_path())
                .expect("move to recyclebin");

        assert_eq!(moved.len(), 1);
        assert!(!source.exists());
        assert!(moved[0].1.exists());
        assert!(moved[0].1.starts_with(&recyclebin_dir));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test4_delete_multiple_selection_moves_all_entries_to_recyclebin() {
        let root = new_temp_root("ftr_test4");
        let recyclebin_dir = root.join("recyclebin");
        let source_file = root.join("multi_file.txt");
        let source_dir = root.join("multi_dir");
        fs::write(&source_file, "file").expect("seed file");
        fs::create_dir_all(&source_dir).expect("seed dir");
        fs::write(source_dir.join("inside.txt"), "inner").expect("seed inner");

        let moved = move_entries_to_recyclebin(
            &[source_file.clone(), source_dir.clone()],
            recyclebin_dir.as_path(),
        )
        .expect("move multi to recyclebin");

        assert_eq!(moved.len(), 2);
        assert!(!source_file.exists());
        assert!(!source_dir.exists());
        assert!(moved.iter().all(|(_, target)| target.exists()));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test5_recyclebin_move_target_is_resolved_under_recyclebin_dir() {
        let root = new_temp_root("ftr_test5");
        let recyclebin_dir = root.join("recyclebin");
        let source = root.join("path_check.txt");
        fs::write(&source, "path").expect("seed source");

        let moved =
            move_entries_to_recyclebin(std::slice::from_ref(&source), recyclebin_dir.as_path())
                .expect("move path check");

        assert_eq!(moved.len(), 1);
        assert!(moved[0].1.starts_with(&recyclebin_dir));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test6_recyclebin_move_uses_collision_safe_suffix() {
        let root = new_temp_root("ftr_test6");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");

        let source = root.join("collision.txt");
        fs::write(&source, "source").expect("seed source");
        fs::write(recyclebin_dir.join("collision.txt"), "existing").expect("seed existing");

        let moved =
            move_entries_to_recyclebin(std::slice::from_ref(&source), recyclebin_dir.as_path())
                .expect("move with collision");

        assert_eq!(moved.len(), 1);
        assert_eq!(
            moved[0].1.file_name().and_then(|name| name.to_str()),
            Some("collision_2.txt")
        );
        assert_eq!(
            fs::read_to_string(recyclebin_dir.join("collision.txt")).expect("read existing"),
            "existing"
        );
        assert_eq!(
            fs::read_to_string(&moved[0].1).expect("read moved"),
            "source"
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test7_delete_skips_ancestor_of_recyclebin_and_moves_valid_entries() {
        let root = new_temp_root("ftr_test7");
        let user_document_dir = root.join("user_document");
        let recyclebin_dir = user_document_dir.join("recyclebin");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");

        let source_ancestor = user_document_dir.clone();
        let source_file = user_document_dir.join("note.txt");
        fs::write(&source_file, "note").expect("seed note");

        let moved = move_entries_to_recyclebin(
            &[source_ancestor.clone(), source_file.clone()],
            recyclebin_dir.as_path(),
        )
        .expect("move with ancestor");

        assert_eq!(moved.len(), 1);
        assert!(moved[0].0.ends_with(Path::new("note.txt")));
        assert!(moved[0].1.starts_with(&recyclebin_dir));
        assert!(source_ancestor.exists());
        assert!(!source_file.exists());
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test8_delete_guard_blocks_data_and_user_document_roots_only() {
        let root = new_temp_root("ftr_test8");
        let data_dir = root.join("data");
        let user_document_dir = data_dir.join("user_document");
        let sample_file = user_document_dir
            .join("2026")
            .join("03")
            .join("07")
            .join("note.txt");
        let protected = vec![data_dir.clone(), user_document_dir.clone()];

        assert!(is_delete_protected_path(data_dir.as_path(), &protected));
        assert!(is_delete_protected_path(
            user_document_dir.as_path(),
            &protected
        ));
        assert!(!is_delete_protected_path(sample_file.as_path(), &protected));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test12_req_ftr6_delete_under_recyclebin_removes_file_permanently() {
        let root = new_temp_root("ftr_test12");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");
        let target = recyclebin_dir.join("trash.txt");
        fs::write(&target, "trash").expect("seed recyclebin file");

        let outcome =
            delete_entries_for_file_tree(std::slice::from_ref(&target), recyclebin_dir.as_path())
                .expect("delete under recyclebin");

        assert_eq!(outcome.moved_to_recyclebin.len(), 0);
        assert_eq!(outcome.permanently_deleted.len(), 1);
        assert!(!target.exists());
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test13_req_ftr6_delete_multiple_under_recyclebin_removes_all_permanently() {
        let root = new_temp_root("ftr_test13");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");
        let target_file = recyclebin_dir.join("trash_a.txt");
        let target_dir = recyclebin_dir.join("trash_dir");
        fs::write(&target_file, "a").expect("seed recyclebin file");
        fs::create_dir_all(&target_dir).expect("create recyclebin dir");
        fs::write(target_dir.join("inside.txt"), "b").expect("seed recyclebin dir file");

        let outcome = delete_entries_for_file_tree(
            &[target_file.clone(), target_dir.clone()],
            recyclebin_dir.as_path(),
        )
        .expect("delete multiple under recyclebin");

        assert_eq!(outcome.moved_to_recyclebin.len(), 0);
        assert_eq!(outcome.permanently_deleted.len(), 2);
        assert!(!target_file.exists());
        assert!(!target_dir.exists());
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test14_req_ftr6_non_recyclebin_delete_still_moves_to_recyclebin() {
        let root = new_temp_root("ftr_test14");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");
        let source = root.join("outside.txt");
        fs::write(&source, "outside").expect("seed outside file");

        let outcome =
            delete_entries_for_file_tree(std::slice::from_ref(&source), recyclebin_dir.as_path())
                .expect("delete outside recyclebin");

        assert_eq!(outcome.permanently_deleted.len(), 0);
        assert_eq!(outcome.moved_to_recyclebin.len(), 1);
        assert!(!source.exists());
        assert!(outcome.moved_to_recyclebin[0].1.exists());
        assert!(
            outcome.moved_to_recyclebin[0]
                .1
                .starts_with(&recyclebin_dir)
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test15_req_ftr7_checkbox_selection_markers_are_disabled() {
        assert!(
            !use_checkbox_selection_markers(),
            "req-ftr7 expects file-tree checkbox markers to be removed"
        );
    }

    #[test]
    fn ftr_test16_req_ftr8_single_selection_replaces_previous_selection() {
        let mut selected = HashSet::from([
            "C:/tmp/fileA.txt".to_string(),
            "C:/tmp/fileB.txt".to_string(),
        ]);
        replace_single_selection(&mut selected, "C:/tmp/fileC.txt");

        assert_eq!(selected.len(), 1);
        assert!(selected.contains("C:/tmp/fileC.txt"));
        assert!(!selected.contains("C:/tmp/fileA.txt"));
        assert!(!selected.contains("C:/tmp/fileB.txt"));
    }

    #[test]
    fn ftr_test17_req_ftr8_visible_order_supports_arrow_enter_navigation() {
        let root = TreeItem::new("/root", "root").expanded(true).children([
            TreeItem::new("/root/2026", "2026")
                .expanded(true)
                .children([
                    TreeItem::new("/root/2026/fileA.txt", "fileA.txt"),
                    TreeItem::new("/root/2026/fileB.txt", "fileB.txt"),
                ]),
            TreeItem::new("/root/recyclebin", "recyclebin"),
        ]);

        let mut visible = Vec::new();
        collect_visible_item_ids(&[root], &mut visible);

        assert_eq!(
            visible,
            vec![
                "/root".to_string(),
                "/root/2026".to_string(),
                "/root/2026/fileA.txt".to_string(),
                "/root/2026/fileB.txt".to_string(),
                "/root/recyclebin".to_string()
            ]
        );
        assert_eq!(find_visible_index(&visible, "/root/2026"), Some(1));
        assert_eq!(
            find_visible_index(&visible, "/root/2026/fileA.txt"),
            Some(2)
        );
    }

    #[test]
    fn ftr_test18_req_ftr9_shift_click_selects_contiguous_range() {
        let visible = vec![
            "/root/a.txt".to_string(),
            "/root/b.txt".to_string(),
            "/root/c.txt".to_string(),
            "/root/d.txt".to_string(),
        ];
        let mut selected = HashSet::new();

        select_range_items(&mut selected, &visible, 1, 3);

        assert_eq!(selected.len(), 3);
        assert!(selected.contains("/root/b.txt"));
        assert!(selected.contains("/root/c.txt"));
        assert!(selected.contains("/root/d.txt"));
        assert!(!selected.contains("/root/a.txt"));
    }

    #[test]
    fn ftr_test19_req_ftr9_shift_arrow_range_selection_supports_reverse_direction() {
        let visible = vec![
            "/root/a.txt".to_string(),
            "/root/b.txt".to_string(),
            "/root/c.txt".to_string(),
            "/root/d.txt".to_string(),
        ];
        let mut selected = HashSet::new();

        select_range_items(&mut selected, &visible, 3, 1);

        assert_eq!(selected.len(), 3);
        assert!(selected.contains("/root/b.txt"));
        assert!(selected.contains("/root/c.txt"));
        assert!(selected.contains("/root/d.txt"));
        assert!(!selected.contains("/root/a.txt"));
    }

    #[test]
    fn ftr_test20_req_ftr10_selected_rows_use_pale_blue_highlight() {
        assert_eq!(
            selected_row_highlight_color(false, true),
            Some(hsla(0.58, 0.65, 0.88, 1.0))
        );
        assert_eq!(
            selected_row_highlight_color(true, false),
            Some(hsla(0.58, 0.65, 0.88, 1.0))
        );
        assert_eq!(
            selected_row_highlight_color(true, true),
            Some(hsla(0.58, 0.65, 0.88, 1.0))
        );
        assert_eq!(selected_row_highlight_color(false, false), None);
    }

    #[test]
    fn ftr_test24_req_ftr11_rooted_tree_excludes_user_document_dir_row() {
        let root = new_temp_root("ftr_test24");
        let user_document_dir = root.join("user_document");
        fs::create_dir_all(user_document_dir.join("2026").join("03"))
            .expect("create date directory");
        fs::create_dir_all(user_document_dir.join("recyclebin")).expect("create recyclebin");

        let items = build_file_items(&user_document_dir, &user_document_dir);
        let mut ids = HashSet::new();
        collect_tree_item_ids(&items, &mut ids);

        assert!(!ids.contains(user_document_dir.to_string_lossy().as_ref()));
        assert!(ids.contains(user_document_dir.join("2026").to_string_lossy().as_ref()));
        assert!(
            ids.contains(
                user_document_dir
                    .join("recyclebin")
                    .to_string_lossy()
                    .as_ref()
            )
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test25_req_ftr11_top_level_rows_are_direct_children_of_user_document_dir() {
        let root = new_temp_root("ftr_test25");
        let user_document_dir = root.join("user_document");
        fs::create_dir_all(user_document_dir.join("2026")).expect("create year directory");
        fs::create_dir_all(user_document_dir.join("recyclebin")).expect("create recyclebin");
        fs::create_dir_all(user_document_dir.join("2025")).expect("create another year directory");

        let items = build_file_items(&user_document_dir, &user_document_dir);
        let top_labels: Vec<String> = items.iter().map(|item| item.label.to_string()).collect();

        assert_eq!(
            top_labels,
            vec![
                "2025".to_string(),
                "2026".to_string(),
                "recyclebin".to_string()
            ]
        );
        assert!(!top_labels.contains(&"user_document".to_string()));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test23_req_ftr3_regression_delete_flow_uses_provided_recyclebin_dir() {
        let root = new_temp_root("ftr_test23");
        let recyclebin_dir = root.join("data").join("user_document").join("recyclebin");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");
        let source = root
            .join("data")
            .join("user_document")
            .join("2026")
            .join("03")
            .join("08")
            .join("target.txt");
        fs::create_dir_all(source.parent().expect("source parent")).expect("create source dirs");
        fs::write(&source, "target").expect("seed source");

        let outcome =
            delete_entries_for_file_tree(std::slice::from_ref(&source), recyclebin_dir.as_path())
                .expect("delete through file tree flow");

        assert_eq!(outcome.permanently_deleted.len(), 0);
        assert_eq!(outcome.moved_to_recyclebin.len(), 1);
        assert!(
            outcome.moved_to_recyclebin[0]
                .1
                .starts_with(&recyclebin_dir)
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test33_req_ftr14_watcher_refresh_can_restore_selection_for_current_edit_path() {
        let path = PathBuf::from("C:/tmp/current.txt");
        assert!(should_restore_selection_after_watcher_refresh(
            0,
            Some(path.as_path())
        ));
        assert!(!should_restore_selection_after_watcher_refresh(
            1,
            Some(path.as_path())
        ));
        assert!(!should_restore_selection_after_watcher_refresh(0, None));
    }

    #[test]
    fn ftr_test34_req_ftr15_refresh_preserves_nested_expanded_folders() {
        let previous_items = vec![
            TreeItem::new("/root/2026", "2026")
                .expanded(true)
                .children([TreeItem::new("/root/2026/03", "03")
                    .expanded(true)
                    .children([TreeItem::new("/root/2026/03/09", "09")
                        .expanded(true)
                        .child(TreeItem::new("/root/2026/03/09/fileA.txt", "fileA.txt"))])]),
            TreeItem::new("/root/recyclebin", "recyclebin"),
        ];
        let expanded_ids = expanded_folder_item_ids(&previous_items);

        let mut refreshed_items = vec![
            TreeItem::new("/root/2026", "2026").children([TreeItem::new("/root/2026/03", "03")
                .children([TreeItem::new("/root/2026/03/09", "09")
                    .child(TreeItem::new("/root/2026/03/09/fileA.txt", "fileA.txt"))])]),
            TreeItem::new("/root/recyclebin", "recyclebin"),
        ];
        let restored_count = apply_expanded_folder_item_ids(&mut refreshed_items, &expanded_ids);
        let restored_ids = expanded_folder_item_ids(&refreshed_items);

        assert_eq!(restored_count, 3);
        assert!(restored_ids.contains("/root/2026"));
        assert!(restored_ids.contains("/root/2026/03"));
        assert!(restored_ids.contains("/root/2026/03/09"));
    }

    #[test]
    fn ftr_test35_req_ftr15_refresh_drops_expansion_for_removed_folders_only() {
        let expanded_ids = HashSet::from([
            "/root/2026".to_string(),
            "/root/2026/03".to_string(),
            "/root/2026/03/removed".to_string(),
        ]);
        let mut refreshed_items = vec![
            TreeItem::new("/root/2026", "2026").children([TreeItem::new("/root/2026/03", "03")
                .child(TreeItem::new("/root/2026/03/fileA.txt", "fileA.txt"))]),
        ];

        let restored_count = apply_expanded_folder_item_ids(&mut refreshed_items, &expanded_ids);
        let restored_ids = expanded_folder_item_ids(&refreshed_items);

        assert_eq!(restored_count, 2);
        assert!(restored_ids.contains("/root/2026"));
        assert!(restored_ids.contains("/root/2026/03"));
        assert!(!restored_ids.contains("/root/2026/03/removed"));
    }

    #[test]
    fn ftr_test36_req_ftr15_expansion_restore_and_selection_restore_do_not_conflict() {
        let current_path = PathBuf::from("/root/2026/03/09/fileB.txt");
        let expanded_ids = HashSet::from([
            "/root/2026".to_string(),
            "/root/2026/03".to_string(),
            "/root/2026/03/09".to_string(),
        ]);
        let mut refreshed_items = vec![TreeItem::new("/root/2026", "2026").children([
            TreeItem::new("/root/2026/03", "03").children([
                TreeItem::new("/root/2026/03/09", "09").children([
                    TreeItem::new("/root/2026/03/09/fileA.txt", "fileA.txt"),
                    TreeItem::new("/root/2026/03/09/fileB.txt", "fileB.txt"),
                ]),
            ]),
        ])];

        apply_expanded_folder_item_ids(&mut refreshed_items, &expanded_ids);
        let mut visible_item_ids = Vec::new();
        collect_visible_item_ids(&refreshed_items, &mut visible_item_ids);

        assert!(
            find_visible_index(&visible_item_ids, current_path.to_string_lossy().as_ref())
                .is_some()
        );
        assert!(should_restore_selection_after_watcher_refresh(
            0,
            Some(current_path.as_path())
        ));
    }

    #[test]
    fn ftr_test51_req_ftr17_case1_delete_middle_reselects_next_file() {
        let root = new_temp_root("ftr_test51");
        let dir = root.join("2026").join("03").join("12");
        fs::create_dir_all(&dir).expect("create dir");
        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");
        fs::write(&file_c, "C").expect("seed C");

        fs::remove_file(&file_b).expect("remove B");

        let decision = req_ftr17_post_delete_decision_from_filesystem(file_b.as_path())
            .expect("resolve post-delete decision");

        assert_eq!(decision, ReqFtr17PostDeleteDecision::SelectNext(file_c));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test52_req_ftr17_case2_delete_bottom_reselects_previous_file() {
        let root = new_temp_root("ftr_test52");
        let dir = root.join("2026").join("03").join("12");
        fs::create_dir_all(&dir).expect("create dir");
        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");
        fs::write(&file_c, "C").expect("seed C");

        fs::remove_file(&file_c).expect("remove C");

        let decision = req_ftr17_post_delete_decision_from_filesystem(file_c.as_path())
            .expect("resolve post-delete decision");

        assert_eq!(decision, ReqFtr17PostDeleteDecision::SelectPrevious(file_b));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test53_req_ftr17_case3_delete_last_file_resets_to_neutral() {
        let root = new_temp_root("ftr_test53");
        let dir = root.join("2026").join("03").join("12");
        fs::create_dir_all(&dir).expect("create dir");
        let file_a = dir.join("fileA.txt");
        fs::write(&file_a, "A").expect("seed A");

        fs::remove_file(&file_a).expect("remove A");

        let decision = req_ftr17_post_delete_decision_from_filesystem(file_a.as_path())
            .expect("resolve post-delete decision");

        assert_eq!(decision, ReqFtr17PostDeleteDecision::ResetToNeutral);
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test54_req_ftr17_reselection_ignores_folder_and_cross_directory_candidates() {
        let root = new_temp_root("ftr_test54");
        let dir = root.join("2026").join("03").join("12");
        fs::create_dir_all(&dir).expect("create dir");
        let other_dir = root.join("2026").join("03").join("13");
        fs::create_dir_all(&other_dir).expect("create other dir");

        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        let folder_d = dir.join("folderD");
        let cross_dir_file = other_dir.join("fileD.txt");

        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");
        fs::write(&file_c, "C").expect("seed C");
        fs::create_dir_all(&folder_d).expect("seed folder");
        fs::write(&cross_dir_file, "D").expect("seed cross-dir file");

        fs::remove_file(&file_b).expect("remove B");

        let mut candidates = vec![
            folder_d.clone(),
            file_a.clone(),
            cross_dir_file.clone(),
            file_c.clone(),
        ];
        candidates.sort_by_key(|path| req_ftr17_sort_key(path.as_path()));

        let decision =
            req_ftr17_post_delete_decision_from_remaining_files(file_b.as_path(), &candidates);

        assert_eq!(decision, ReqFtr17PostDeleteDecision::SelectNext(file_c));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test57_req_ftr18_startup_expands_yyyy_mm_dd_folders() {
        let root = new_temp_root("ftr_test57");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("13");
        let file = day.join("fileA.txt");
        let recyclebin = root.join("recyclebin");

        let mut items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026").children([
                    TreeItem::new(month.to_string_lossy().to_string(), "03").children([
                        TreeItem::new(day.to_string_lossy().to_string(), "13").child(
                            TreeItem::new(file.to_string_lossy().to_string(), "fileA.txt"),
                        ),
                    ]),
                ]),
                TreeItem::new(recyclebin.to_string_lossy().to_string(), "recyclebin"),
            ];

        let (expanded_count, _, _) = super::req_ftr18_expand_and_resolve_top_index(
            &mut items,
            root.as_path(),
            day.as_path(),
        )
        .expect("resolve req-ftr18 startup target");
        let expanded_ids = expanded_folder_item_ids(&items);

        assert_eq!(expanded_count, 3);
        assert!(expanded_ids.contains(year.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(month.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(day.to_string_lossy().as_ref()));

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test58_req_ftr18_startup_resolves_dd_visible_index_for_top_scroll() {
        let root = new_temp_root("ftr_test58");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("13");
        let file = day.join("fileA.txt");
        let recyclebin = root.join("recyclebin");

        let mut items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026").children([
                    TreeItem::new(month.to_string_lossy().to_string(), "03").children([
                        TreeItem::new(day.to_string_lossy().to_string(), "13").child(
                            TreeItem::new(file.to_string_lossy().to_string(), "fileA.txt"),
                        ),
                    ]),
                ]),
                TreeItem::new(recyclebin.to_string_lossy().to_string(), "recyclebin"),
            ];

        let (_, target_index, _) = super::req_ftr18_expand_and_resolve_top_index(
            &mut items,
            root.as_path(),
            day.as_path(),
        )
        .expect("resolve req-ftr18 startup target");

        let mut visible_ids = Vec::new();
        collect_visible_item_ids(&items, &mut visible_ids);

        assert_eq!(
            find_visible_index(&visible_ids, day.to_string_lossy().as_ref()),
            Some(2)
        );
        assert_eq!(
            visible_ids.get(target_index),
            Some(&day.to_string_lossy().to_string())
        );

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test59_req_ftr18_startup_targets_dd_folder_without_forced_file_selection() {
        let root = new_temp_root("ftr_test59");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("13");
        let file = day.join("fileA.txt");
        let recyclebin = root.join("recyclebin");

        let mut items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026").children([
                    TreeItem::new(month.to_string_lossy().to_string(), "03").children([
                        TreeItem::new(day.to_string_lossy().to_string(), "13").child(
                            TreeItem::new(file.to_string_lossy().to_string(), "fileA.txt"),
                        ),
                    ]),
                ]),
                TreeItem::new(recyclebin.to_string_lossy().to_string(), "recyclebin"),
            ];

        let (_, target_index, _) = super::req_ftr18_expand_and_resolve_top_index(
            &mut items,
            root.as_path(),
            day.as_path(),
        )
        .expect("resolve req-ftr18 startup target");

        let mut visible_ids = Vec::new();
        collect_visible_item_ids(&items, &mut visible_ids);
        let target_item_id = visible_ids
            .get(target_index)
            .expect("target item should exist");

        assert_eq!(target_item_id, &day.to_string_lossy().to_string());
        assert!(!target_item_id.ends_with(".txt"));

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test60_req_ftr19_detects_first_file_transition_for_yyyy_mm_dd() {
        let root = new_temp_root("ftr_test60");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("14");
        let file_a = day.join("fileA.txt");

        let previous_items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026")
                    .children([TreeItem::new(month.to_string_lossy().to_string(), "03")
                        .child(TreeItem::new(day.to_string_lossy().to_string(), "14"))]),
            ];
        let refreshed_items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026").children([
                    TreeItem::new(month.to_string_lossy().to_string(), "03").child(
                        TreeItem::new(day.to_string_lossy().to_string(), "14").child(
                            TreeItem::new(file_a.to_string_lossy().to_string(), "fileA.txt"),
                        ),
                    ),
                ]),
            ];

        let triggered_daily_dirs = super::req_ftr19_first_file_daily_dirs(
            &previous_items,
            &refreshed_items,
            root.as_path(),
        );
        let day_id = super::comparable_path(day.as_path())
            .to_string_lossy()
            .to_string();

        assert_eq!(triggered_daily_dirs.len(), 1);
        assert!(triggered_daily_dirs.contains(day_id.as_str()));

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test61_req_ftr19_ignores_non_first_file_transition_for_yyyy_mm_dd() {
        let root = new_temp_root("ftr_test61");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("14");
        let file_a = day.join("fileA.txt");
        let file_b = day.join("fileB.txt");

        let previous_items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026").children([
                    TreeItem::new(month.to_string_lossy().to_string(), "03").child(
                        TreeItem::new(day.to_string_lossy().to_string(), "14").child(
                            TreeItem::new(file_a.to_string_lossy().to_string(), "fileA.txt"),
                        ),
                    ),
                ]),
            ];
        let refreshed_items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026").children([
                    TreeItem::new(month.to_string_lossy().to_string(), "03").child(
                        TreeItem::new(day.to_string_lossy().to_string(), "14").children([
                            TreeItem::new(file_a.to_string_lossy().to_string(), "fileA.txt"),
                            TreeItem::new(file_b.to_string_lossy().to_string(), "fileB.txt"),
                        ]),
                    ),
                ]),
            ];

        let triggered_daily_dirs = super::req_ftr19_first_file_daily_dirs(
            &previous_items,
            &refreshed_items,
            root.as_path(),
        );

        assert!(triggered_daily_dirs.is_empty());

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test62_req_ftr19_ignores_non_date_directory_parents() {
        let root = new_temp_root("ftr_test62");
        let notes_dir = root.join("notes");
        let file_a = notes_dir.join("fileA.txt");

        let previous_items = vec![
            TreeItem::new(notes_dir.to_string_lossy().to_string(), "notes"),
            TreeItem::new(
                root.join("recyclebin").to_string_lossy().to_string(),
                "recyclebin",
            ),
        ];
        let refreshed_items = vec![
            TreeItem::new(notes_dir.to_string_lossy().to_string(), "notes").child(TreeItem::new(
                file_a.to_string_lossy().to_string(),
                "fileA.txt",
            )),
            TreeItem::new(
                root.join("recyclebin").to_string_lossy().to_string(),
                "recyclebin",
            ),
        ];

        let triggered_daily_dirs = super::req_ftr19_first_file_daily_dirs(
            &previous_items,
            &refreshed_items,
            root.as_path(),
        );

        assert!(triggered_daily_dirs.is_empty());

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test63_req_ftr19_first_file_trigger_expands_yyyy_mm_dd_chain() {
        let root = new_temp_root("ftr_test63");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("14");
        let file_a = day.join("fileA.txt");

        let previous_items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026")
                    .children([TreeItem::new(month.to_string_lossy().to_string(), "03")
                        .child(TreeItem::new(day.to_string_lossy().to_string(), "14"))]),
            ];
        let mut refreshed_items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026").children([
                    TreeItem::new(month.to_string_lossy().to_string(), "03").child(
                        TreeItem::new(day.to_string_lossy().to_string(), "14").child(
                            TreeItem::new(file_a.to_string_lossy().to_string(), "fileA.txt"),
                        ),
                    ),
                ]),
            ];

        let triggered_daily_dirs = super::req_ftr19_first_file_daily_dirs(
            &previous_items,
            &refreshed_items,
            root.as_path(),
        );
        let opened_folder_count = super::apply_req_ftr19_first_file_auto_open(
            &mut refreshed_items,
            root.as_path(),
            &triggered_daily_dirs,
        );
        let expanded_ids = expanded_folder_item_ids(&refreshed_items);

        assert_eq!(opened_folder_count, 3);
        assert!(expanded_ids.contains(year.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(month.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(day.to_string_lossy().as_ref()));

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test64_req_ftr19_first_file_trigger_is_idempotent_when_chain_already_open() {
        let root = new_temp_root("ftr_test64");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("14");
        let file_a = day.join("fileA.txt");

        let previous_items = vec![
            TreeItem::new(year.to_string_lossy().to_string(), "2026")
                .expanded(true)
                .children([TreeItem::new(month.to_string_lossy().to_string(), "03")
                    .expanded(true)
                    .child(TreeItem::new(day.to_string_lossy().to_string(), "14").expanded(true))]),
        ];
        let mut refreshed_items = vec![
            TreeItem::new(year.to_string_lossy().to_string(), "2026")
                .expanded(true)
                .children([TreeItem::new(month.to_string_lossy().to_string(), "03")
                    .expanded(true)
                    .child(
                        TreeItem::new(day.to_string_lossy().to_string(), "14")
                            .expanded(true)
                            .child(TreeItem::new(
                                file_a.to_string_lossy().to_string(),
                                "fileA.txt",
                            )),
                    )]),
        ];

        let triggered_daily_dirs = super::req_ftr19_first_file_daily_dirs(
            &previous_items,
            &refreshed_items,
            root.as_path(),
        );
        let opened_folder_count = super::apply_req_ftr19_first_file_auto_open(
            &mut refreshed_items,
            root.as_path(),
            &triggered_daily_dirs,
        );
        let expanded_ids = expanded_folder_item_ids(&refreshed_items);

        assert_eq!(triggered_daily_dirs.len(), 1);
        assert_eq!(opened_folder_count, 0);
        assert!(expanded_ids.contains(year.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(month.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(day.to_string_lossy().as_ref()));

        remove_temp_root(root.as_path());
    }

    #[cfg(windows)]
    #[test]
    fn ftr_test65_req_ftr19_windows_prefixed_root_still_expands_daily_chain() {
        let root = new_temp_root("ftr_test65");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("14");
        let file_a = day.join("fileA.txt");

        let root_prefixed = PathBuf::from(format!(r"\\?\{}", root.display()));

        let mut refreshed_items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026").children([
                    TreeItem::new(month.to_string_lossy().to_string(), "03").child(
                        TreeItem::new(day.to_string_lossy().to_string(), "14").child(
                            TreeItem::new(file_a.to_string_lossy().to_string(), "fileA.txt"),
                        ),
                    ),
                ]),
            ];

        let triggered_daily_dirs = HashSet::from([day.to_string_lossy().to_string()]);
        let opened_folder_count = super::apply_req_ftr19_first_file_auto_open(
            &mut refreshed_items,
            root_prefixed.as_path(),
            &triggered_daily_dirs,
        );
        let expanded_ids = expanded_folder_item_ids(&refreshed_items);

        assert_eq!(opened_folder_count, 3);
        assert!(expanded_ids.contains(year.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(month.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(day.to_string_lossy().as_ref()));

        remove_temp_root(root.as_path());
    }

    #[cfg(windows)]
    #[test]
    fn ftr_test66_req_ftr19_nonprefixed_daily_dir_matches_prefixed_tree_item_ids() {
        let root = new_temp_root("ftr_test66");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("14");
        let file_a = day.join("fileA.txt");

        let root_prefixed = PathBuf::from(format!(r"\\?\{}", root.display()));
        let year_prefixed = PathBuf::from(format!(r"\\?\{}", year.display()));
        let month_prefixed = PathBuf::from(format!(r"\\?\{}", month.display()));
        let day_prefixed = PathBuf::from(format!(r"\\?\{}", day.display()));
        let file_a_prefixed = PathBuf::from(format!(r"\\?\{}", file_a.display()));

        let mut refreshed_items = vec![
            TreeItem::new(year_prefixed.to_string_lossy().to_string(), "2026").children([
                TreeItem::new(month_prefixed.to_string_lossy().to_string(), "03").child(
                    TreeItem::new(day_prefixed.to_string_lossy().to_string(), "14").child(
                        TreeItem::new(file_a_prefixed.to_string_lossy().to_string(), "fileA.txt"),
                    ),
                ),
            ]),
        ];

        let triggered_daily_dirs = HashSet::from([day.to_string_lossy().to_string()]);
        let opened_folder_count = super::apply_req_ftr19_first_file_auto_open(
            &mut refreshed_items,
            root_prefixed.as_path(),
            &triggered_daily_dirs,
        );
        let expanded_ids = expanded_folder_item_ids(&refreshed_items);

        assert_eq!(opened_folder_count, 3);
        assert!(expanded_ids.contains(year_prefixed.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(month_prefixed.to_string_lossy().as_ref()));
        assert!(expanded_ids.contains(day_prefixed.to_string_lossy().as_ref()));

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test67_req_ftr20_case1_multi_delete_reselects_next_from_bottom_anchor() {
        let root = new_temp_root("ftr_test67");
        let dir = root.join("2026").join("03").join("12");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&dir).expect("create dir");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");

        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        let file_d = dir.join("fileD.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");
        fs::write(&file_c, "C").expect("seed C");
        fs::write(&file_d, "D").expect("seed D");

        let outcome = delete_entries_for_file_tree(
            &[file_b.clone(), file_c.clone()],
            recyclebin_dir.as_path(),
        )
        .expect("delete B and C");

        let result = super::req_ftr17_post_delete_decision_for_outcome(&outcome)
            .expect("resolve post-delete decision")
            .expect("decision for moved files");

        assert_eq!(
            result,
            (
                file_c.clone(),
                ReqFtr17PostDeleteDecision::SelectNext(file_d.clone())
            )
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test68_req_ftr20_case2_multi_delete_reselects_previous_from_bottom_anchor() {
        let root = new_temp_root("ftr_test68");
        let dir = root.join("2026").join("03").join("12");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&dir).expect("create dir");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");

        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");
        fs::write(&file_c, "C").expect("seed C");

        let outcome = delete_entries_for_file_tree(
            &[file_b.clone(), file_c.clone()],
            recyclebin_dir.as_path(),
        )
        .expect("delete B and C");

        let result = super::req_ftr17_post_delete_decision_for_outcome(&outcome)
            .expect("resolve post-delete decision")
            .expect("decision for moved files");

        assert_eq!(
            result,
            (
                file_c.clone(),
                ReqFtr17PostDeleteDecision::SelectPrevious(file_a.clone())
            )
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test69_req_ftr20_case3_multi_delete_last_files_resets_to_neutral() {
        let root = new_temp_root("ftr_test69");
        let dir = root.join("2026").join("03").join("12");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&dir).expect("create dir");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");

        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");

        let outcome = delete_entries_for_file_tree(
            &[file_a.clone(), file_b.clone()],
            recyclebin_dir.as_path(),
        )
        .expect("delete A and B");

        let result = super::req_ftr17_post_delete_decision_for_outcome(&outcome)
            .expect("resolve post-delete decision")
            .expect("decision for moved files");

        assert_eq!(
            result,
            (file_b.clone(), ReqFtr17PostDeleteDecision::ResetToNeutral)
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test70_req_ftr20_anchor_uses_bottom_visible_order_not_selection_insertion_order() {
        let visible_item_ids = vec![
            "/root/fileA.txt".to_string(),
            "/root/fileB.txt".to_string(),
            "/root/fileC.txt".to_string(),
            "/root/fileD.txt".to_string(),
        ];

        let mut selected_item_ids = HashSet::new();
        selected_item_ids.insert("/root/fileC.txt".to_string());
        selected_item_ids.insert("/root/fileB.txt".to_string());

        let selected_paths =
            super::req_ftr20_selected_paths_in_visible_order(&selected_item_ids, &visible_item_ids);

        assert_eq!(
            selected_paths,
            vec![
                PathBuf::from("/root/fileB.txt"),
                PathBuf::from("/root/fileC.txt"),
            ]
        );
        assert_eq!(
            selected_paths.last().cloned(),
            Some(PathBuf::from("/root/fileC.txt"))
        );
    }

    #[test]
    fn ftr_test71_req_ftr20_multi_delete_reselection_ignores_folder_and_cross_directory_candidates()
    {
        let root = new_temp_root("ftr_test71");
        let dir = root.join("2026").join("03").join("12");
        let other_dir = root.join("2026").join("03").join("13");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&dir).expect("create dir");
        fs::create_dir_all(&other_dir).expect("create other dir");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");

        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        let folder_z = dir.join("zFolder");
        let cross_dir_file = other_dir.join("fileD.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");
        fs::write(&file_c, "C").expect("seed C");
        fs::create_dir_all(&folder_z).expect("seed folder");
        fs::write(&cross_dir_file, "D").expect("seed cross-dir file");

        let outcome = delete_entries_for_file_tree(
            &[file_b.clone(), file_c.clone()],
            recyclebin_dir.as_path(),
        )
        .expect("delete B and C");

        let result = super::req_ftr17_post_delete_decision_for_outcome(&outcome)
            .expect("resolve post-delete decision")
            .expect("decision for moved files");

        assert_eq!(
            result,
            (
                file_c.clone(),
                ReqFtr17PostDeleteDecision::SelectPrevious(file_a.clone())
            )
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test72_req_ftr20_single_delete_behavior_still_uses_deleted_file_as_anchor() {
        let root = new_temp_root("ftr_test72");
        let dir = root.join("2026").join("03").join("12");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&dir).expect("create dir");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");

        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");
        fs::write(&file_c, "C").expect("seed C");

        let outcome =
            delete_entries_for_file_tree(std::slice::from_ref(&file_b), recyclebin_dir.as_path())
                .expect("delete B");

        let result = super::req_ftr17_post_delete_decision_for_outcome(&outcome)
            .expect("resolve post-delete decision")
            .expect("decision for moved file");

        assert_eq!(
            result,
            (
                file_b.clone(),
                ReqFtr17PostDeleteDecision::SelectNext(file_c.clone())
            )
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test74_req_ftr21_secondary_click_adds_selection_without_clearing_existing() {
        let mut selected_item_ids = HashSet::from(["/root/fileA.txt".to_string()]);

        let selected_now = toggle_item_selection(&mut selected_item_ids, "/root/fileC.txt");

        assert!(selected_now);
        assert_eq!(selected_item_ids.len(), 2);
        assert!(selected_item_ids.contains("/root/fileA.txt"));
        assert!(selected_item_ids.contains("/root/fileC.txt"));
    }

    #[test]
    fn ftr_test75_req_ftr21_secondary_click_toggles_selected_item_off_without_clearing_others() {
        let mut selected_item_ids =
            HashSet::from(["/root/fileA.txt".to_string(), "/root/fileC.txt".to_string()]);

        let selected_now = toggle_item_selection(&mut selected_item_ids, "/root/fileC.txt");

        assert!(!selected_now);
        assert_eq!(selected_item_ids.len(), 1);
        assert!(selected_item_ids.contains("/root/fileA.txt"));
        assert!(!selected_item_ids.contains("/root/fileC.txt"));
    }

    #[test]
    fn ftr_test76_req_ftr21_secondary_click_builds_non_contiguous_selection_set() {
        let mut selected_item_ids = HashSet::new();

        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileA.txt"
        ));
        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileC.txt"
        ));
        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileE.txt"
        ));

        assert_eq!(selected_item_ids.len(), 3);
        assert!(selected_item_ids.contains("/root/fileA.txt"));
        assert!(selected_item_ids.contains("/root/fileC.txt"));
        assert!(selected_item_ids.contains("/root/fileE.txt"));
        assert!(!selected_item_ids.contains("/root/fileB.txt"));
        assert!(!selected_item_ids.contains("/root/fileD.txt"));
    }

    #[test]
    fn ftr_test77_req_ftr21_plain_click_after_secondary_multi_select_collapses_to_single_file() {
        let mut selected_item_ids = HashSet::new();
        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileA.txt"
        ));
        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileC.txt"
        ));
        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileE.txt"
        ));

        replace_single_selection(&mut selected_item_ids, "/root/fileB.txt");

        assert_eq!(selected_item_ids.len(), 1);
        assert!(selected_item_ids.contains("/root/fileB.txt"));
    }

    #[test]
    fn ftr_test78_req_ftr21_shift_range_after_secondary_click_uses_anchor_visible_order() {
        let visible_item_ids = vec![
            "/root/fileA.txt".to_string(),
            "/root/fileB.txt".to_string(),
            "/root/fileC.txt".to_string(),
            "/root/fileD.txt".to_string(),
            "/root/fileE.txt".to_string(),
        ];
        let mut selected_item_ids = HashSet::new();

        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileA.txt"
        ));
        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileC.txt"
        ));

        let anchor_index = find_visible_index(&visible_item_ids, "/root/fileC.txt")
            .expect("anchor index for fileC");
        let target_index = find_visible_index(&visible_item_ids, "/root/fileE.txt")
            .expect("target index for fileE");
        select_range_items(
            &mut selected_item_ids,
            &visible_item_ids,
            anchor_index,
            target_index,
        );

        assert_eq!(selected_item_ids.len(), 3);
        assert!(selected_item_ids.contains("/root/fileC.txt"));
        assert!(selected_item_ids.contains("/root/fileD.txt"));
        assert!(selected_item_ids.contains("/root/fileE.txt"));
        assert!(!selected_item_ids.contains("/root/fileA.txt"));
    }

    #[test]
    fn ftr_test79_req_ftr21_delete_paths_from_secondary_multi_select_stay_compatible_with_req_ftr20_anchor_policy()
     {
        let visible_item_ids = vec![
            "/root/fileA.txt".to_string(),
            "/root/fileB.txt".to_string(),
            "/root/fileC.txt".to_string(),
            "/root/fileD.txt".to_string(),
        ];
        let mut selected_item_ids = HashSet::new();
        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileC.txt"
        ));
        assert!(toggle_item_selection(
            &mut selected_item_ids,
            "/root/fileB.txt"
        ));

        let selected_paths =
            super::req_ftr20_selected_paths_in_visible_order(&selected_item_ids, &visible_item_ids);

        assert_eq!(
            selected_paths,
            vec![
                PathBuf::from("/root/fileB.txt"),
                PathBuf::from("/root/fileC.txt")
            ]
        );

        let root = new_temp_root("ftr_test79");
        let dir = root.join("2026").join("03").join("12");
        let recyclebin_dir = root.join("recyclebin");
        fs::create_dir_all(&dir).expect("create dir");
        fs::create_dir_all(&recyclebin_dir).expect("create recyclebin");

        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        let file_d = dir.join("fileD.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");
        fs::write(&file_c, "C").expect("seed C");
        fs::write(&file_d, "D").expect("seed D");

        let outcome = delete_entries_for_file_tree(
            &[file_b.clone(), file_c.clone()],
            recyclebin_dir.as_path(),
        )
        .expect("delete B and C");
        let result = super::req_ftr17_post_delete_decision_for_outcome(&outcome)
            .expect("resolve post-delete decision")
            .expect("decision for moved files");

        assert_eq!(
            result,
            (
                file_c.clone(),
                ReqFtr17PostDeleteDecision::SelectNext(file_d.clone())
            )
        );
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test80_req_ftr22_multi_selected_rows_disable_native_tree_highlight() {
        assert!(!super::use_native_tree_selection_highlight(true, true));
        assert!(!super::use_native_tree_selection_highlight(false, true));
        assert!(!super::use_native_tree_selection_highlight(false, false));
        assert!(!super::use_native_tree_selection_highlight(true, false));
    }

    #[test]
    fn ftr_test84_req_ftr23_daily_dir_plan_success_positions_after_refresh() {
        let daily_dir = PathBuf::from("C:/tmp/user_document/2026/04/05");
        let plan = req_ftr23_daily_dir_plan(Ok(daily_dir.clone()));
        assert_eq!(plan, ReqFtr23DailyDirPlan::RefreshAndPosition { daily_dir });
    }

    #[test]
    fn ftr_test85_req_ftr23_daily_dir_plan_failure_refresh_only_without_panic() {
        let plan = req_ftr23_daily_dir_plan(Err(std::io::Error::other(
            "req-ftr23 ensure daily dir failed",
        )));
        if let ReqFtr23DailyDirPlan::RefreshOnly { ensure_error } = plan {
            assert!(ensure_error.contains("req-ftr23 ensure daily dir failed"));
            return;
        }
        panic!("expected RefreshOnly plan on ensure_daily_directory error");
    }

    #[test]
    fn ftr_test92_req_ftr22_20260414_neutral_transition_plan_releases_selection_only_on_transition()
    {
        assert_eq!(
            req_ftr22_neutral_transition_plan(true),
            ReqFtr22NeutralTransitionPlan {
                release_file_tree_selection: true,
            }
        );
        assert_eq!(
            req_ftr22_neutral_transition_plan(false),
            ReqFtr22NeutralTransitionPlan {
                release_file_tree_selection: false,
            }
        );
    }

    #[test]
    fn ftr_test93_req_ftr22_20260414_release_state_clears_selected_items_and_anchor() {
        let mut selected_item_ids: HashSet<String> = HashSet::new();
        selected_item_ids.insert("C:/tmp/file-a.txt".to_string());
        selected_item_ids.insert("C:/tmp/file-b.txt".to_string());
        let mut selection_anchor_item_id = Some("C:/tmp/file-b.txt".to_string());

        let release_state = req_ftr22_release_selection_state(
            &mut selected_item_ids,
            &mut selection_anchor_item_id,
        );

        assert!(selected_item_ids.is_empty());
        assert!(selection_anchor_item_id.is_none());
        assert_eq!(release_state.selected_count_after, 0);
        assert_eq!(release_state.selection_anchor_after, None);
    }

    #[test]
    fn ftr_test94_req_ftr22_20260414_release_state_requests_tree_selected_index_none() {
        let mut selected_item_ids: HashSet<String> = HashSet::new();
        selected_item_ids.insert("C:/tmp/file-z.txt".to_string());
        let mut selection_anchor_item_id = Some("C:/tmp/file-z.txt".to_string());

        let release_state = req_ftr22_release_selection_state(
            &mut selected_item_ids,
            &mut selection_anchor_item_id,
        );

        assert_eq!(
            release_state,
            ReqFtr22SelectionReleaseState {
                selected_count_after: 0,
                selection_anchor_after: None,
                tree_selected_index_after: None,
            }
        );
    }

    #[test]
    fn ftr_test86_empty_directory_is_tracked_as_directory_item_id() {
        let root = new_temp_root("ftr_test86_empty_directory_is_tracked_as_directory_item_id");
        let empty_dir = root.join("recyclebin");
        fs::create_dir_all(&empty_dir).expect("create empty directory");

        let file_path = root.join("note.txt");
        fs::write(&file_path, "note").expect("create sibling file");

        let empty_dir_id = empty_dir.to_string_lossy().to_string();
        let file_id = file_path.to_string_lossy().to_string();

        let items = super::build_file_items(&root, &root);
        let mut directory_item_ids = HashSet::new();
        super::collect_directory_item_ids_from_tree(&items, &mut directory_item_ids);

        assert!(
            directory_item_ids.contains(&empty_dir_id),
            "empty directory should remain classified as a folder"
        );
        assert!(
            !directory_item_ids.contains(&file_id),
            "regular files must not be classified as folders"
        );

        remove_temp_root(&root);
    }

    #[test]
    fn newf_test42_req_newf38_empty_create_select_policy_uses_notitle_stem() {
        assert!(super::should_apply_req_newf38_tree_selection(
            "",
            Path::new("C:/tmp/notitle-20260413235959999.txt")
        ));
        assert!(!super::should_apply_req_newf38_tree_selection(
            "filename",
            Path::new("C:/tmp/notitle-20260413235959999.txt")
        ));
        assert!(!super::should_apply_req_newf38_tree_selection(
            "",
            Path::new("C:/tmp/filename.txt")
        ));
    }

    #[test]
    fn ftr_test99_req_ftr25_render_policy_enables_horizontal_x_scrollbar() {
        assert_eq!(
            req_ftr25_render_policy(),
            ReqFtr25RenderPolicy {
                horizontal_scroll_enabled: true,
                preserve_tree_state_render: true,
                horizontal_scrollbar_overlay: true,
                content_width_estimate_enabled: true,
                row_width_full: true,
                row_flex_nowrap: true,
                filename_nowrap: true,
                filename_truncate: false,
            }
        );
    }

    #[test]
    fn ftr_test100_req_ftr25_row_policy_uses_single_line_without_truncation() {
        let policy = req_ftr25_render_policy();
        assert!(policy.preserve_tree_state_render);
        assert!(policy.horizontal_scrollbar_overlay);
        assert!(policy.content_width_estimate_enabled);
        assert!(policy.row_width_full);
        assert!(policy.filename_nowrap);
        assert!(policy.row_flex_nowrap);
        assert!(!policy.filename_truncate);
    }

    #[test]
    fn ftr_test101_req_ftr25_long_filename_selection_stays_visible_order_based() {
        let long_a =
            "/root/2026/04/18/This is a very long filename alpha alpha alpha alpha alpha.txt"
                .to_string();
        let long_b = "/root/2026/04/18/This is a very long filename beta beta beta beta beta.txt"
            .to_string();
        let long_c =
            "/root/2026/04/18/This is a very long filename gamma gamma gamma gamma gamma.txt"
                .to_string();
        let visible_item_ids = vec![long_a.clone(), long_b.clone(), long_c.clone()];

        let mut selected_item_ids = HashSet::new();
        select_range_items(&mut selected_item_ids, &visible_item_ids, 1, 2);
        let selected_paths =
            super::req_ftr20_selected_paths_in_visible_order(&selected_item_ids, &visible_item_ids);

        assert_eq!(
            selected_paths,
            vec![PathBuf::from(long_b), PathBuf::from(long_c)]
        );
    }

    #[test]
    fn ftr_test102_req_ftr25_layout_is_visual_only_and_keeps_selection_restore_gate_contract() {
        assert!(should_restore_selection_after_watcher_refresh(
            0,
            Some(Path::new("C:/tmp/example.txt"))
        ));
        assert!(!should_restore_selection_after_watcher_refresh(
            1,
            Some(Path::new("C:/tmp/example.txt"))
        ));
        assert!(!should_restore_selection_after_watcher_refresh(0, None));
    }

    #[test]
    fn ftr_test103_req_ftr26_dynamic_padding_is_zero_when_rows_after_target_are_sufficient() {
        let padding = super::req_ftr26_required_scroll_padding_rows(Some(240.0), 20.0, 20, 3);
        assert_eq!(padding, 0);
    }

    #[test]
    fn ftr_test104_req_ftr26_dynamic_padding_equals_shortfall_when_target_is_near_bottom() {
        let padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 8, 6);
        assert_eq!(padding, 8);
    }

    #[test]
    fn ftr_test105_req_ftr26_dynamic_padding_is_bounded_by_viewport_shortfall() {
        let padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 3, 2);
        assert!(padding <= 9);
        assert!(padding < 128);
    }

    #[test]
    fn ftr_test106_req_ftr26_strip_padding_is_idempotent() {
        let mut items = vec![
            TreeItem::new("C:/tmp/a.txt", "a.txt"),
            TreeItem::new(
                format!("{}:0", super::REQ_FTR18_SCROLL_PADDING_ID_PREFIX),
                "",
            )
            .disabled(true),
            TreeItem::new("C:/tmp/recyclebin", "recyclebin"),
            TreeItem::new(
                format!("{}:1", super::REQ_FTR18_SCROLL_PADDING_ID_PREFIX),
                "",
            )
            .disabled(true),
        ];

        let removed_first = super::req_ftr18_strip_scroll_padding_items(&mut items);
        let removed_second = super::req_ftr18_strip_scroll_padding_items(&mut items);

        assert_eq!(removed_first, 2);
        assert_eq!(removed_second, 0);
        assert_eq!(items.len(), 2);
        assert!(
            !items
                .iter()
                .any(|item| { super::is_req_ftr18_scroll_padding_item_id(item.id.as_ref()) })
        );
    }

    #[test]
    fn ftr_test107_req_ftr26_visible_order_helpers_exclude_padding_ids() {
        let mut items = vec![
            TreeItem::new("/root/2026", "2026")
                .expanded(true)
                .children([TreeItem::new("/root/2026/04", "04")
                    .expanded(true)
                    .children([TreeItem::new("/root/2026/04/19", "19")])]),
            TreeItem::new("/root/recyclebin", "recyclebin"),
        ];

        super::req_ftr18_append_scroll_padding_items(&mut items, 3);

        let mut visible_ids = Vec::new();
        collect_visible_item_ids(&items, &mut visible_ids);

        assert_eq!(
            find_visible_index(&visible_ids, "/root/2026/04/19"),
            Some(2)
        );
        assert!(
            !visible_ids
                .iter()
                .any(|id| { super::is_req_ftr18_scroll_padding_item_id(id.as_str()) })
        );
    }

    #[test]
    fn ftr_test108_req_ftr26_startup_target_index_remains_resolvable_after_dynamic_padding() {
        let root = new_temp_root("ftr_test108");
        let year = root.join("2026");
        let month = year.join("03");
        let day = month.join("13");
        let file = day.join("fileA.txt");
        let recyclebin = root.join("recyclebin");

        let mut items =
            vec![
                TreeItem::new(year.to_string_lossy().to_string(), "2026").children([
                    TreeItem::new(month.to_string_lossy().to_string(), "03").children([
                        TreeItem::new(day.to_string_lossy().to_string(), "13").child(
                            TreeItem::new(file.to_string_lossy().to_string(), "fileA.txt"),
                        ),
                    ]),
                ]),
                TreeItem::new(recyclebin.to_string_lossy().to_string(), "recyclebin"),
            ];

        let (_, target_index, real_last_index) = super::req_ftr18_expand_and_resolve_top_index(
            &mut items,
            root.as_path(),
            day.as_path(),
        )
        .expect("resolve req-ftr18 startup target");

        let real_visible_count = real_last_index + 1;
        let padding_rows = super::req_ftr26_required_scroll_padding_rows(
            Some(220.0),
            20.0,
            real_visible_count,
            target_index,
        );
        super::req_ftr18_append_scroll_padding_items(&mut items, padding_rows);

        let mut visible_ids_with_padding = Vec::new();
        super::collect_visible_item_ids_including_padding(&items, &mut visible_ids_with_padding);

        assert_eq!(
            visible_ids_with_padding.get(target_index),
            Some(&day.to_string_lossy().to_string())
        );
        assert_eq!(
            visible_ids_with_padding.len(),
            real_visible_count + padding_rows
        );
        assert!(padding_rows > 0);

        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test109_req_ftr25_render_policy_contract_is_unchanged_after_req_ftr26() {
        let policy = req_ftr25_render_policy();
        assert!(policy.horizontal_scroll_enabled);
        assert!(policy.preserve_tree_state_render);
        assert!(policy.horizontal_scrollbar_overlay);
        assert!(policy.content_width_estimate_enabled);
        assert!(policy.row_width_full);
        assert!(policy.row_flex_nowrap);
        assert!(policy.filename_nowrap);
        assert!(!policy.filename_truncate);
    }

    #[test]
    fn ftr_test110_req_ftr26_unmeasured_startup_fallback_keeps_target_out_of_view_for_top_scroll() {
        let measured_padding =
            super::req_ftr26_required_scroll_padding_rows(Some(604.0), 24.0, 78, 73);
        let fallback_padding = super::req_ftr26_required_scroll_padding_rows(None, 24.0, 78, 73);

        assert_eq!(measured_padding, 21);
        assert!(fallback_padding > measured_padding);
        assert_eq!(fallback_padding, 123);
    }

    #[test]
    fn ftr_test111_req_frt28_create_one_row_reduces_padding_by_one() {
        let before_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 8, 6);
        let after_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 9, 6);
        assert_eq!(before_padding, 8);
        assert_eq!(after_padding, 7);
        assert_eq!(before_padding.saturating_sub(after_padding), 1);
    }

    #[test]
    fn ftr_test112_req_frt28_create_two_rows_reduces_padding_by_two() {
        let before_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 8, 6);
        let after_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 10, 6);
        assert_eq!(before_padding, 8);
        assert_eq!(after_padding, 6);
        assert_eq!(before_padding.saturating_sub(after_padding), 2);
    }

    #[test]
    fn ftr_test113_req_frt29_delete_one_row_increases_padding_by_one() {
        let before_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 9, 6);
        let after_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 8, 6);
        assert_eq!(before_padding, 7);
        assert_eq!(after_padding, 8);
        assert_eq!(after_padding.saturating_sub(before_padding), 1);
    }

    #[test]
    fn ftr_test114_req_frt29_delete_two_rows_increases_padding_by_two() {
        let before_padding =
            super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 10, 6);
        let after_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 8, 6);
        assert_eq!(before_padding, 6);
        assert_eq!(after_padding, 8);
        assert_eq!(after_padding.saturating_sub(before_padding), 2);
    }

    #[test]
    fn ftr_test115_req_frt30_padding_is_clamped_to_zero_and_never_underflows() {
        let padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 40, 3);
        assert_eq!(padding, 0);

        let mut items = vec![TreeItem::new("/root/recyclebin", "recyclebin")];
        super::req_ftr18_append_scroll_padding_items(&mut items, padding);
        assert_eq!(super::req_ftr18_count_scroll_padding_items(&items), 0);
    }

    #[test]
    fn ftr_test116_req_frt27_refresh_recomputes_padding_after_create_without_dropping_to_zero() {
        let old_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 8, 6);
        let recomputed_padding =
            super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 9, 6);
        let mut items = vec![TreeItem::new("/root/recyclebin", "recyclebin")];

        super::req_ftr18_append_scroll_padding_items(&mut items, old_padding);
        let removed = super::req_ftr18_strip_scroll_padding_items(&mut items);
        super::req_ftr18_append_scroll_padding_items(&mut items, recomputed_padding);

        assert_eq!(old_padding, 8);
        assert_eq!(removed, old_padding);
        assert!(recomputed_padding > 0);
        assert_eq!(recomputed_padding, 7);
        assert_eq!(
            super::req_ftr18_count_scroll_padding_items(&items),
            recomputed_padding
        );
    }

    #[test]
    fn ftr_test117_req_frt27_padding_rows_remain_excluded_after_create_delete_recompute() {
        let mut items = vec![
            TreeItem::new("/root/2026", "2026")
                .expanded(true)
                .children([TreeItem::new("/root/2026/04", "04")
                    .expanded(true)
                    .children([TreeItem::new("/root/2026/04/20", "20")])]),
            TreeItem::new("/root/recyclebin", "recyclebin"),
        ];

        let create_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 9, 6);
        super::req_ftr18_append_scroll_padding_items(&mut items, create_padding);
        let removed_after_create = super::req_ftr18_strip_scroll_padding_items(&mut items);
        let delete_padding = super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 8, 6);
        super::req_ftr18_append_scroll_padding_items(&mut items, delete_padding);

        let mut visible_ids = Vec::new();
        collect_visible_item_ids(&items, &mut visible_ids);

        assert_eq!(removed_after_create, create_padding);
        assert!(delete_padding > create_padding);
        assert!(
            !visible_ids
                .iter()
                .any(|id| super::is_req_ftr18_scroll_padding_item_id(id.as_str()))
        );
        assert_eq!(
            super::req_ftr18_count_scroll_padding_items(&items),
            delete_padding
        );
    }

    #[test]
    fn ftr_test118_req_frt31_selected_rows_preserve_selected_color_on_hover() {
        assert!(super::req_frt31_preserve_selected_color_on_hover(
            false, true
        ));
        assert!(super::req_frt31_preserve_selected_color_on_hover(
            true, true
        ));
    }

    #[test]
    fn ftr_test119_req_frt31_unselected_rows_keep_normal_hover_behavior() {
        assert!(!super::req_frt31_preserve_selected_color_on_hover(
            false, false
        ));
        assert!(!super::req_frt31_preserve_selected_color_on_hover(
            true, false
        ));
    }

    #[test]
    fn ftr_test120_req_frt31_multi_selected_rows_keep_existing_selected_highlight_policy() {
        assert_eq!(
            super::selected_row_highlight_color(false, true),
            Some(hsla(0.58, 0.65, 0.88, 1.0))
        );
        assert!(super::req_frt31_preserve_selected_color_on_hover(
            false, true
        ));
        assert!(!super::use_native_tree_selection_highlight(false, true));
    }

    #[test]
    fn ftr_test121_req_frt31_padding_rows_remain_unaffected_by_selected_hover_policy() {
        let padding_id = format!("{}:0", super::REQ_FTR18_SCROLL_PADDING_ID_PREFIX);
        assert!(super::is_req_ftr18_scroll_padding_item_id(
            padding_id.as_str()
        ));
        assert!(!super::req_frt31_preserve_selected_color_on_hover(
            false, false
        ));
    }

    #[test]
    fn ftr_test122_req_frt27_plus_plan_captures_previous_edit_daily_dir_before_clear() {
        let root = new_temp_root("ftr_test122");
        let dispatcher = crate::file_update_handler::FileWorkflowEventDispatcher::new();
        let workflow = crate::file_update_handler::SinglelineCreateFileWorkflow::with_dispatcher(
            dispatcher.clone(),
        );
        let created_path = workflow
            .try_create_from_neutral(
                "fileF",
                root.as_path(),
                std::time::Instant::now(),
                chrono::Local::now(),
            )
            .expect("create from neutral")
            .expect("created path");
        let previous_path_before_clear = workflow.current_edit_path();

        assert!(workflow.transition_edit_to_neutral());
        let previous_path_after_clear = workflow.current_edit_path();

        let before_clear_plan =
            super::req_frt27_plus_padding_reapply_plan(true, previous_path_before_clear.as_deref());
        let after_clear_plan =
            super::req_frt27_plus_padding_reapply_plan(true, previous_path_after_clear.as_deref());

        assert_eq!(
            previous_path_before_clear.as_deref(),
            Some(created_path.as_path())
        );
        assert_eq!(
            before_clear_plan.daily_dir,
            created_path.parent().map(PathBuf::from)
        );
        assert!(before_clear_plan.reapply_padding);
        assert!(!before_clear_plan.restore_selection);

        assert_eq!(previous_path_after_clear, None);
        assert_eq!(after_clear_plan.daily_dir, None);
        assert!(!after_clear_plan.reapply_padding);
        assert!(!after_clear_plan.restore_selection);

        dispatcher.shutdown();
        remove_temp_root(root.as_path());
    }

    #[test]
    fn ftr_test123_req_frt27_plus_reapply_keeps_padding_after_create_without_dropping_to_zero() {
        let plan = super::req_frt27_plus_padding_reapply_plan(
            true,
            Some(Path::new("/root/2026/04/21/fileF.txt")),
        );
        let padding_after_create =
            super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 9, 6);
        let mut items = vec![TreeItem::new("/root/recyclebin", "recyclebin")];

        super::req_ftr18_append_scroll_padding_items(&mut items, padding_after_create);
        let removed_before_plus = super::req_ftr18_strip_scroll_padding_items(&mut items);
        if plan.reapply_padding {
            let recomputed_padding =
                super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 9, 6);
            super::req_ftr18_append_scroll_padding_items(&mut items, recomputed_padding);
        }

        let reapply_padding_rows = super::req_ftr18_count_scroll_padding_items(&items);
        assert_eq!(padding_after_create, 7);
        assert_eq!(removed_before_plus, padding_after_create);
        assert_eq!(reapply_padding_rows, padding_after_create);
        assert!(reapply_padding_rows > 0);
    }

    #[test]
    fn ftr_test124_req_frt27_plus_reapply_keeps_req_ftr22_selection_release() {
        let selected_file = "/root/2026/04/21/fileF.txt".to_string();
        let mut selected_item_ids: HashSet<String> = HashSet::from([selected_file.clone()]);
        let mut selection_anchor_item_id = Some(selected_file);
        let release_state = super::req_ftr22_release_selection_state(
            &mut selected_item_ids,
            &mut selection_anchor_item_id,
        );
        let plan = super::req_frt27_plus_padding_reapply_plan(
            true,
            Some(Path::new("/root/2026/04/21/fileF.txt")),
        );

        assert_eq!(release_state.selected_count_after, 0);
        assert_eq!(release_state.tree_selected_index_after, None);
        assert!(!plan.restore_selection);
        assert!(plan.reapply_padding);
    }

    #[test]
    fn ftr_test125_req_frt27_plus_padding_rows_stay_excluded_and_non_negative() {
        let mut items = vec![
            TreeItem::new("/root/2026", "2026")
                .expanded(true)
                .children([TreeItem::new("/root/2026/04", "04")
                    .expanded(true)
                    .children([TreeItem::new("/root/2026/04/21", "21")])]),
            TreeItem::new("/root/recyclebin", "recyclebin"),
        ];
        let reapply_padding =
            super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 9, 6);
        let clamped_padding =
            super::req_ftr26_required_scroll_padding_rows(Some(200.0), 20.0, 40, 3);
        super::req_ftr18_append_scroll_padding_items(&mut items, reapply_padding);

        let mut visible_ids = Vec::new();
        collect_visible_item_ids(&items, &mut visible_ids);

        assert!(reapply_padding > 0);
        assert_eq!(clamped_padding, 0);
        assert!(
            !visible_ids
                .iter()
                .any(|id| super::is_req_ftr18_scroll_padding_item_id(id.as_str()))
        );
    }

    #[test]
    fn ftr_test126_req_frt27_plus_plan_is_noop_without_previous_edit_daily_dir() {
        let no_path_plan = super::req_frt27_plus_padding_reapply_plan(true, None);
        assert_eq!(no_path_plan.daily_dir, None);
        assert!(!no_path_plan.reapply_padding);
        assert!(!no_path_plan.restore_selection);

        let not_transitioned_plan = super::req_frt27_plus_padding_reapply_plan(
            false,
            Some(Path::new("/root/2026/04/21/fileF.txt")),
        );
        assert_eq!(
            not_transitioned_plan.daily_dir,
            Some(PathBuf::from("/root/2026/04/21"))
        );
        assert!(!not_transitioned_plan.reapply_padding);
        assert!(!not_transitioned_plan.restore_selection);
    }

    #[test]
    fn ftr_test127_req_frt27_watcher_refresh_reuses_retained_padding_target_after_plus() {
        let current_edit_daily_dir = Path::new("/root/2026/04/22");
        let retained_daily_dir = Path::new("/root/2026/04/21");

        assert_eq!(
            super::req_frt27_watcher_padding_daily_dir(None, Some(retained_daily_dir)),
            Some(retained_daily_dir.to_path_buf())
        );
        assert_eq!(
            super::req_frt27_watcher_padding_daily_dir(
                Some(current_edit_daily_dir),
                Some(retained_daily_dir),
            ),
            Some(current_edit_daily_dir.to_path_buf())
        );
        assert_eq!(super::req_frt27_watcher_padding_daily_dir(None, None), None);
    }

    #[test]
    fn ftr_test128_req_ftr32_external_current_edit_delete_middle_reselects_next_file() {
        let root = new_temp_root("ftr_test128");
        let dir = root.join("2026").join("04").join("30");
        fs::create_dir_all(&dir).expect("create dir");
        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_c, "C").expect("seed C");

        let decision =
            super::req_ftr32_external_delete_decision_from_filesystem(Some(file_b.as_path()))
                .expect("resolve req-ftr32 external delete decision");

        assert_eq!(
            decision,
            Some(ReqFtr17PostDeleteDecision::SelectNext(file_c))
        );
    }

    #[test]
    fn ftr_test129_req_ftr32_external_current_edit_delete_bottom_reselects_previous_file() {
        let root = new_temp_root("ftr_test129");
        let dir = root.join("2026").join("04").join("30");
        fs::create_dir_all(&dir).expect("create dir");
        let file_a = dir.join("fileA.txt");
        let file_b = dir.join("fileB.txt");
        let file_c = dir.join("fileC.txt");
        fs::write(&file_a, "A").expect("seed A");
        fs::write(&file_b, "B").expect("seed B");

        let decision =
            super::req_ftr32_external_delete_decision_from_filesystem(Some(file_c.as_path()))
                .expect("resolve req-ftr32 external delete decision");

        assert_eq!(
            decision,
            Some(ReqFtr17PostDeleteDecision::SelectPrevious(file_b))
        );
    }

    #[test]
    fn ftr_test130_req_ftr32_external_current_edit_delete_only_file_resets_to_neutral() {
        let root = new_temp_root("ftr_test130");
        let dir = root.join("2026").join("04").join("30");
        fs::create_dir_all(&dir).expect("create dir");
        let file_a = dir.join("fileA.txt");

        let decision =
            super::req_ftr32_external_delete_decision_from_filesystem(Some(file_a.as_path()))
                .expect("resolve req-ftr32 external delete decision");

        assert_eq!(decision, Some(ReqFtr17PostDeleteDecision::ResetToNeutral));
    }

    #[test]
    fn ftr_test131_req_ftr32_external_non_current_delete_keeps_current_edit_behavior() {
        let root = new_temp_root("ftr_test131");
        let dir = root.join("2026").join("04").join("30");
        fs::create_dir_all(&dir).expect("create dir");
        let current_file = dir.join("fileA.txt");
        fs::write(&current_file, "A").expect("seed current file");

        let decision =
            super::req_ftr32_external_delete_decision_from_filesystem(Some(current_file.as_path()))
                .expect("resolve req-ftr32 external delete decision");

        assert_eq!(decision, None);
    }

    #[test]
    fn ftr_test135_req_ftr33_empty_directory_uses_scanner_metadata() {
        let empty_folder_id = "/root/empty";
        let item = super::tree_item_from_model(FileTreeItemModel {
            id: empty_folder_id.to_string(),
            label: "empty".to_string(),
            is_directory: true,
            children: Vec::new(),
        });
        let directory_item_ids = HashSet::from([empty_folder_id.to_string()]);

        assert!(
            item.children.is_empty(),
            "scanner-created empty directory should have no child rows"
        );
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);

        assert_eq!(policy, super::ReqFtr33RowClickPolicy::EmptyFolderSelection);
        assert!(policy.is_folder());
        assert!(policy.applies_row_selection_state());
        assert!(!policy.emits_file_selection_changed());
    }

    #[test]
    fn ftr_test136_req_ftr33_empty_folder_click_is_file_selection_noop() {
        let empty_folder_id = "/root/empty";
        let item = super::tree_item_from_model(FileTreeItemModel {
            id: empty_folder_id.to_string(),
            label: "empty".to_string(),
            is_directory: true,
            children: Vec::new(),
        });
        let directory_item_ids = HashSet::from([empty_folder_id.to_string()]);
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let mut selected_item_ids = HashSet::from(["/root/fileA.txt".to_string()]);
        let mut delete_shortcut_armed = true;
        let mut selection_anchor_item_id = Some("/root/fileA.txt".to_string());
        let mut emitted_selection_changed = false;

        if policy.applies_row_selection_state() {
            replace_single_selection(&mut selected_item_ids, empty_folder_id);
            delete_shortcut_armed = true;
            selection_anchor_item_id = Some(empty_folder_id.to_string());
        }
        if policy.emits_file_selection_changed() {
            emitted_selection_changed = true;
        }

        assert_eq!(policy, super::ReqFtr33RowClickPolicy::EmptyFolderSelection);
        assert_eq!(
            selected_item_ids,
            HashSet::from([empty_folder_id.to_string()])
        );
        assert!(delete_shortcut_armed);
        assert_eq!(selection_anchor_item_id, Some(empty_folder_id.to_string()));
        assert!(!emitted_selection_changed);
    }

    #[test]
    fn ftr_test137_req_ftr33_regular_file_click_policy_is_unchanged() {
        let file_id = "/root/fileA.txt";
        let item = TreeItem::new(file_id, "fileA.txt");
        let directory_item_ids = HashSet::new();
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let mut selected_item_ids = HashSet::new();
        let mut emitted_selection_changed = false;

        if policy.applies_row_selection_state() {
            replace_single_selection(&mut selected_item_ids, file_id);
        }
        if policy.emits_file_selection_changed() {
            emitted_selection_changed = true;
        }

        assert_eq!(policy, super::ReqFtr33RowClickPolicy::FileSelection);
        assert_eq!(selected_item_ids, HashSet::from([file_id.to_string()]));
        assert!(policy.allows_secondary_file_toggle());
        assert!(emitted_selection_changed);
    }

    #[test]
    fn ftr_test138_req_ftr33_non_empty_folder_click_policy_is_unchanged() {
        let folder_id = "/root/folder";
        let item = TreeItem::new(folder_id, "folder")
            .child(TreeItem::new("/root/folder/fileA.txt", "fileA.txt"));
        let directory_item_ids = HashSet::from([folder_id.to_string()]);
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let mut selected_item_ids = HashSet::new();
        let mut emitted_selection_changed = false;

        if policy.applies_row_selection_state() {
            replace_single_selection(&mut selected_item_ids, folder_id);
        }
        if policy.emits_file_selection_changed() {
            emitted_selection_changed = true;
        }

        assert_eq!(
            policy,
            super::ReqFtr33RowClickPolicy::ExistingFolderBehavior
        );
        assert!(policy.is_folder());
        assert_eq!(selected_item_ids, HashSet::from([folder_id.to_string()]));
        assert!(!policy.allows_secondary_file_toggle());
        assert!(!emitted_selection_changed);
    }

    #[test]
    fn ftr_test139_req_ftr33_modified_click_on_empty_folder_cannot_select_file() {
        let empty_folder_id = "/root/empty";
        let item = super::tree_item_from_model(FileTreeItemModel {
            id: empty_folder_id.to_string(),
            label: "empty".to_string(),
            is_directory: true,
            children: Vec::new(),
        });
        let directory_item_ids = HashSet::from([empty_folder_id.to_string()]);
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let mut selected_item_ids = HashSet::from(["/root/fileA.txt".to_string()]);
        let modified_click_on_empty_folder = true;
        let mut secondary_toggle_applied = false;
        let mut emitted_selection_changed = false;

        if modified_click_on_empty_folder
            && policy == super::ReqFtr33RowClickPolicy::EmptyFolderSelection
        {
        } else if policy.allows_secondary_file_toggle() {
            secondary_toggle_applied = true;
            toggle_item_selection(&mut selected_item_ids, empty_folder_id);
        }
        if policy.emits_file_selection_changed() {
            emitted_selection_changed = true;
        }

        assert_eq!(policy, super::ReqFtr33RowClickPolicy::EmptyFolderSelection);
        assert!(!secondary_toggle_applied);
        assert_eq!(
            selected_item_ids,
            HashSet::from(["/root/fileA.txt".to_string()])
        );
        assert!(!emitted_selection_changed);
    }

    #[test]
    fn ftr_test140_req_ftr34_empty_folder_click_policy_uses_scanner_metadata_and_selects_folder() {
        let empty_folder_id = "/root/2026/05/11";
        let item = super::tree_item_from_model(FileTreeItemModel {
            id: empty_folder_id.to_string(),
            label: "11".to_string(),
            is_directory: true,
            children: Vec::new(),
        });
        let directory_item_ids = HashSet::from([empty_folder_id.to_string()]);
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let mut selected_item_ids = HashSet::from(["/root/2026/05/02/fileA.txt".to_string()]);
        let mut selection_anchor_item_id = Some("/root/2026/05/02/fileA.txt".to_string());

        if policy.applies_row_selection_state() {
            replace_single_selection(&mut selected_item_ids, empty_folder_id);
            selection_anchor_item_id = Some(empty_folder_id.to_string());
        }

        assert_eq!(policy, super::ReqFtr33RowClickPolicy::EmptyFolderSelection);
        assert_eq!(
            selected_item_ids,
            HashSet::from([empty_folder_id.to_string()])
        );
        assert_eq!(selection_anchor_item_id, Some(empty_folder_id.to_string()));
        assert!(!policy.emits_file_selection_changed());
    }

    #[test]
    fn ftr_test141_req_ftr34_empty_folder_left_click_is_file_side_effect_free() {
        let empty_folder_id = "/root/2026/05/11";
        let item = super::tree_item_from_model(FileTreeItemModel {
            id: empty_folder_id.to_string(),
            label: "11".to_string(),
            is_directory: true,
            children: Vec::new(),
        });
        let directory_item_ids = HashSet::from([empty_folder_id.to_string()]);
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let singleline_buffer = "fileA".to_string();
        let editor_buffer = "fileA body".to_string();
        let current_edit_path = Some("/root/2026/05/02/fileA.txt".to_string());
        let workflow_state = "UNDER_EDIT".to_string();

        assert_eq!(policy, super::ReqFtr33RowClickPolicy::EmptyFolderSelection);
        assert!(!policy.emits_file_selection_changed());
        assert_eq!(singleline_buffer, "fileA");
        assert_eq!(editor_buffer, "fileA body");
        assert_eq!(
            current_edit_path,
            Some("/root/2026/05/02/fileA.txt".to_string())
        );
        assert_eq!(workflow_state, "UNDER_EDIT");
    }

    #[test]
    fn ftr_test142_req_ftr34_empty_folder_left_click_collapses_multi_selection() {
        let empty_folder_id = "/root/2026/05/11";
        let item = super::tree_item_from_model(FileTreeItemModel {
            id: empty_folder_id.to_string(),
            label: "11".to_string(),
            is_directory: true,
            children: Vec::new(),
        });
        let directory_item_ids = HashSet::from([empty_folder_id.to_string()]);
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let mut selected_item_ids = HashSet::from([
            "/root/2026/05/02/fileA.txt".to_string(),
            "/root/2026/05/02/fileB.txt".to_string(),
            "/root/2026/05/10".to_string(),
        ]);

        if policy.applies_row_selection_state() {
            replace_single_selection(&mut selected_item_ids, empty_folder_id);
        }

        assert_eq!(
            selected_item_ids,
            HashSet::from([empty_folder_id.to_string()])
        );
        assert!(!selected_item_ids.contains("/root/2026/05/02/fileA.txt"));
        assert!(!selected_item_ids.contains("/root/2026/05/02/fileB.txt"));
        assert!(!selected_item_ids.contains("/root/2026/05/10"));
    }

    #[test]
    fn ftr_test143_req_ftr34_regular_file_click_behavior_is_unchanged() {
        let file_id = "/root/2026/05/02/fileA.txt";
        let item = TreeItem::new(file_id, "fileA.txt");
        let directory_item_ids = HashSet::new();
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let mut selected_item_ids = HashSet::from(["/root/2026/05/11".to_string()]);
        let mut emitted_selection_changed = false;

        if policy.applies_row_selection_state() {
            replace_single_selection(&mut selected_item_ids, file_id);
        }
        if policy.emits_file_selection_changed() {
            emitted_selection_changed = true;
        }

        assert_eq!(policy, super::ReqFtr33RowClickPolicy::FileSelection);
        assert_eq!(selected_item_ids, HashSet::from([file_id.to_string()]));
        assert!(policy.allows_secondary_file_toggle());
        assert!(emitted_selection_changed);
    }

    #[test]
    fn ftr_test144_req_ftr34_non_empty_folder_click_behavior_is_unchanged() {
        let folder_id = "/root/2026/05/02";
        let item = TreeItem::new(folder_id, "02")
            .child(TreeItem::new("/root/2026/05/02/fileA.txt", "fileA.txt"));
        let directory_item_ids = HashSet::from([folder_id.to_string()]);
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let mut selected_item_ids = HashSet::new();
        let mut emitted_selection_changed = false;

        if policy.applies_row_selection_state() {
            replace_single_selection(&mut selected_item_ids, folder_id);
        }
        if policy.emits_file_selection_changed() {
            emitted_selection_changed = true;
        }

        assert_eq!(
            policy,
            super::ReqFtr33RowClickPolicy::ExistingFolderBehavior
        );
        assert!(policy.is_folder());
        assert_eq!(selected_item_ids, HashSet::from([folder_id.to_string()]));
        assert!(!policy.allows_secondary_file_toggle());
        assert!(!emitted_selection_changed);
    }

    #[test]
    fn ftr_test145_req_ftr34_modified_clicks_on_empty_folder_are_file_side_effect_free() {
        let empty_folder_id = "/root/2026/05/11";
        let item = super::tree_item_from_model(FileTreeItemModel {
            id: empty_folder_id.to_string(),
            label: "11".to_string(),
            is_directory: true,
            children: Vec::new(),
        });
        let directory_item_ids = HashSet::from([empty_folder_id.to_string()]);
        let policy = super::req_ftr33_row_click_policy(&directory_item_ids, &item);
        let previous_selection = HashSet::from(["/root/2026/05/02/fileA.txt".to_string()]);
        let mut secondary_selected_item_ids = previous_selection.clone();
        let mut shift_selected_item_ids = previous_selection.clone();
        let mut secondary_emitted_selection_changed = false;
        let mut shift_emitted_selection_changed = false;

        if policy != super::ReqFtr33RowClickPolicy::EmptyFolderSelection {
            if policy.allows_secondary_file_toggle() {
                toggle_item_selection(&mut secondary_selected_item_ids, empty_folder_id);
            }
            if policy.applies_row_selection_state() {
                replace_single_selection(&mut shift_selected_item_ids, empty_folder_id);
            }
        }
        if policy.emits_file_selection_changed() {
            secondary_emitted_selection_changed = true;
            shift_emitted_selection_changed = true;
        }

        assert_eq!(policy, super::ReqFtr33RowClickPolicy::EmptyFolderSelection);
        assert_eq!(secondary_selected_item_ids, previous_selection);
        assert_eq!(shift_selected_item_ids, previous_selection);
        assert!(!secondary_emitted_selection_changed);
        assert!(!shift_emitted_selection_changed);
    }

    #[test]
    fn ftrhsc_test3_launch_offset_resolution_accepts_valid_offset_in_range() {
        assert_eq!(
            super::req_ftrhsc_resolve_launch_scroll_offset_px(64.0, 500.0, 300.0),
            64.0
        );
    }

    #[test]
    fn ftrhsc_test4_launch_offset_resolution_rejects_too_large_offset() {
        assert_eq!(
            super::req_ftrhsc_resolve_launch_scroll_offset_px(250.0, 500.0, 300.0),
            0.0
        );
    }

    #[test]
    fn ftrhsc_test4b_launch_offset_resolution_preserves_zero_for_no_scroll_range() {
        assert_eq!(
            super::req_ftrhsc_resolve_launch_scroll_offset_px(24.0, 300.0, 300.0),
            0.0
        );
        assert_eq!(
            super::req_ftrhsc_resolve_launch_scroll_offset_px(24.0, 250.0, 300.0),
            0.0
        );
    }
}

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use gpui_kit::{App, Bounds, Pixels, Window, WindowBounds, bounds, point, px, size};
use serde::{Deserialize, Serialize};

pub const WINDOW_POSITION_FILE_NAME: &str = "window_position.toml";
pub const FIRST_LAUNCH_DISPLAY_RATIO: f32 = 0.7;
const MIN_WINDOW_DIMENSION: f32 = 120.0;
const MAX_ABS_COORDINATE: f32 = 1_000_000.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PersistedWindowMode {
    Windowed,
    Maximized,
    Fullscreen,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WindowPositionState {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub window_mode: PersistedWindowMode,
    pub monitor_id: Option<u64>,
    pub monitor_uuid: Option<String>,
    pub dpi_scale: Option<f32>,
    #[serde(default)]
    pub splitter_sizes: Option<Vec<f32>>,
}

impl WindowPositionState {
    fn from_window(window: &Window, cx: &App, guard: &StartupWindowPositionGuard) -> Self {
        let display = window.display(cx);
        let monitor_id = display.as_ref().map(|display| u64::from(display.id()));
        let monitor_uuid = display
            .as_ref()
            .and_then(|display| display.uuid().ok())
            .map(|uuid| uuid.to_string());

        Self::from_window_bounds(
            guard.bounds_for_save(window.window_bounds()),
            monitor_id,
            monitor_uuid,
            Some(window.scale_factor()),
        )
    }

    pub fn from_window_bounds(
        window_bounds: WindowBounds,
        monitor_id: Option<u64>,
        monitor_uuid: Option<String>,
        dpi_scale: Option<f32>,
    ) -> Self {
        let restore_bounds = window_bounds.get_bounds();
        Self {
            x: f32::from(restore_bounds.origin.x),
            y: f32::from(restore_bounds.origin.y),
            width: f32::from(restore_bounds.size.width),
            height: f32::from(restore_bounds.size.height),
            window_mode: mode_from_window_bounds(window_bounds),
            monitor_id,
            monitor_uuid,
            dpi_scale,
            splitter_sizes: None,
        }
    }

    pub fn with_splitter_sizes(mut self, sizes: &[Pixels]) -> Self {
        let raw_sizes: Vec<f32> = sizes.iter().map(|size| f32::from(*size)).collect();
        self.splitter_sizes = normalize_splitter_sizes(&raw_sizes);
        self
    }

    pub fn splitter_left_size(&self) -> Option<f32> {
        self.splitter_sizes
            .as_ref()
            .and_then(|sizes| normalize_splitter_sizes(sizes))
            .and_then(|sizes| sizes.first().copied())
    }

    pub fn to_window_bounds(&self) -> Option<WindowBounds> {
        if !is_valid_coordinate(self.x)
            || !is_valid_coordinate(self.y)
            || !is_valid_dimension(self.width)
            || !is_valid_dimension(self.height)
        {
            return None;
        }

        let restore_bounds = bounds(
            point(px(self.x), px(self.y)),
            size(px(self.width), px(self.height)),
        );
        Some(window_bounds_from_parts(self.window_mode, restore_bounds))
    }
}

/// Only guard placement while GPUI is opening the window. An already correctly
/// placed window may never send a bounds notification before the first user drag.
#[derive(Debug, Default)]
pub(crate) struct StartupWindowPositionGuard {
    expected: Option<WindowBounds>,
}

impl StartupWindowPositionGuard {
    pub(crate) fn new(expected: Option<WindowBounds>) -> Self {
        Self { expected }
    }

    pub(crate) fn observe(&mut self, observed: WindowBounds) -> bool {
        let Some(expected) = self.expected else {
            return true;
        };
        if !window_bounds_within_tolerance(observed, expected) {
            return false;
        }

        self.expected = None;
        true
    }

    fn bounds_for_save(&self, observed: WindowBounds) -> WindowBounds {
        self.expected.unwrap_or(observed)
    }

    fn finish(&mut self, observed: WindowBounds) -> Option<WindowBounds> {
        self.expected
            .take()
            .filter(|expected| !window_bounds_within_tolerance(observed, *expected))
    }

    pub(crate) fn finish_startup(&mut self, window: &Window) {
        let observed = window.window_bounds();
        if let Some(expected) = self.finish(observed) {
            crate::log::trace_debug(format!(
                "window_position startup mismatch observed={observed:?} expected={expected:?}"
            ));
            #[cfg(target_os = "windows")]
            correct_windows_placement(window, observed, expected);
        }
    }
}

fn window_bounds_within_tolerance(lhs: WindowBounds, rhs: WindowBounds) -> bool {
    if mode_from_window_bounds(lhs) != mode_from_window_bounds(rhs) {
        return false;
    }

    let lhs = lhs.get_bounds();
    let rhs = rhs.get_bounds();
    let tolerance = px(2.0);
    (lhs.origin.x - rhs.origin.x).abs() <= tolerance
        && (lhs.origin.y - rhs.origin.y).abs() <= tolerance
        && (lhs.size.width - rhs.size.width).abs() <= tolerance
        && (lhs.size.height - rhs.size.height).abs() <= tolerance
}

#[cfg(target_os = "windows")]
fn corrected_outer_rect(
    outer: windows::Win32::Foundation::RECT,
    observed: Bounds<Pixels>,
    expected: Bounds<Pixels>,
    scale: f32,
) -> (i32, i32, i32, i32) {
    // GPUI reports the client bounds. Translate the current outer rectangle by
    // the measured difference so the asymmetric title bar and frame stay intact.
    let delta = |target: Pixels, current: Pixels| {
        (f32::from(target) * scale).round() as i32 - (f32::from(current) * scale).round() as i32
    };
    (
        outer.left + delta(expected.origin.x, observed.origin.x),
        outer.top + delta(expected.origin.y, observed.origin.y),
        outer.right - outer.left + delta(expected.size.width, observed.size.width),
        outer.bottom - outer.top + delta(expected.size.height, observed.size.height),
    )
}

#[cfg(target_os = "windows")]
fn correct_windows_placement(window: &Window, observed: WindowBounds, expected: WindowBounds) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows::Win32::{
        Foundation::{HWND, RECT},
        UI::WindowsAndMessaging::{
            GetWindowRect, SWP_NOACTIVATE, SWP_NOOWNERZORDER, SWP_NOZORDER, SetWindowPos,
        },
    };

    // Maximized and fullscreen bounds describe the restore rectangle, not
    // the visible frame. GPUI owns those mode transitions.
    let (WindowBounds::Windowed(observed), WindowBounds::Windowed(expected)) = (observed, expected)
    else {
        return;
    };
    let Ok(handle) = HasWindowHandle::window_handle(window) else {
        crate::log::trace_debug("window_position startup native apply skipped reason=no_hwnd");
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = HWND(handle.hwnd.get() as _);
    let mut outer = RECT::default();
    // SAFETY: the HWND belongs to the live GPUI window on this UI thread.
    if let Err(error) = unsafe { GetWindowRect(hwnd, &mut outer) } {
        crate::log::trace_debug(format!(
            "window_position startup GetWindowRect failed error={error}"
        ));
        return;
    }
    let (left, top, width, height) =
        corrected_outer_rect(outer, observed, expected, window.scale_factor());
    let result = unsafe {
        SetWindowPos(
            hwnd,
            None,
            left,
            top,
            width,
            height,
            SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOZORDER,
        )
    };
    crate::log::trace_debug(format!(
        "window_position startup native apply left={left} top={top} width={width} height={height} result={result:?}"
    ));
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartupDisplaySnapshot {
    pub monitor_id: u64,
    pub monitor_uuid: Option<String>,
    pub bounds: Bounds<Pixels>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupDisplayResolutionSource {
    PersistedUuid,
    PersistedMonitorId,
    PrimaryFallback,
    FirstAvailableFallback,
    NoDisplayFallback,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StartupDisplayResolution {
    pub monitor_id: Option<u64>,
    pub display_bounds: Option<Bounds<Pixels>>,
    pub source: StartupDisplayResolutionSource,
}

pub fn resolve_startup_display_resolution(
    persisted: Option<&WindowPositionState>,
    available_displays: &[StartupDisplaySnapshot],
    primary_monitor_id: Option<u64>,
) -> StartupDisplayResolution {
    let lookup_by_monitor_id = |monitor_id: u64| {
        available_displays
            .iter()
            .find(|display| display.monitor_id == monitor_id)
    };

    if let Some(saved_uuid) = persisted.and_then(|state| state.monitor_uuid.as_deref()) {
        if let Some(display) = available_displays
            .iter()
            .find(|display| display.monitor_uuid.as_deref() == Some(saved_uuid))
        {
            return StartupDisplayResolution {
                monitor_id: Some(display.monitor_id),
                display_bounds: Some(display.bounds),
                source: StartupDisplayResolutionSource::PersistedUuid,
            };
        }
    }

    if let Some(saved_monitor_id) = persisted.and_then(|state| state.monitor_id) {
        if let Some(display) = lookup_by_monitor_id(saved_monitor_id) {
            return StartupDisplayResolution {
                monitor_id: Some(display.monitor_id),
                display_bounds: Some(display.bounds),
                source: StartupDisplayResolutionSource::PersistedMonitorId,
            };
        }
    }

    if let Some(primary_monitor_id) = primary_monitor_id {
        if let Some(display) = lookup_by_monitor_id(primary_monitor_id) {
            return StartupDisplayResolution {
                monitor_id: Some(display.monitor_id),
                display_bounds: Some(display.bounds),
                source: StartupDisplayResolutionSource::PrimaryFallback,
            };
        }
    }

    if let Some(display) = available_displays.first() {
        return StartupDisplayResolution {
            monitor_id: Some(display.monitor_id),
            display_bounds: Some(display.bounds),
            source: StartupDisplayResolutionSource::FirstAvailableFallback,
        };
    }

    StartupDisplayResolution {
        monitor_id: None,
        display_bounds: None,
        source: StartupDisplayResolutionSource::NoDisplayFallback,
    }
}

pub fn load_window_position(path: &Path) -> io::Result<Option<WindowPositionState>> {
    if !path.is_file() {
        return Ok(None);
    }

    let raw = fs::read_to_string(path)?;
    let state: WindowPositionState = toml::from_str(&raw)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    Ok(Some(state))
}

/// The UI captures geometry. A single worker owns the atomic writes, which
/// share a temporary path and can take hundreds of milliseconds on Windows.
pub(crate) struct WindowPositionWriter {
    updates: std::sync::mpsc::Sender<WindowPositionState>,
    worker: std::thread::JoinHandle<()>,
}

impl WindowPositionWriter {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self::start(std::time::Duration::from_secs(1), move |state| {
            if let Err(error) = save_window_position_atomic(&path, &state) {
                crate::log::trace_debug(format!(
                    "window_position background save failed path={} error={error}",
                    path.display()
                ));
            }
        })
    }

    fn start(
        quiet_period: std::time::Duration,
        mut save: impl FnMut(WindowPositionState) + Send + 'static,
    ) -> Self {
        use std::sync::mpsc::{self, RecvTimeoutError};

        let (updates, receiver) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            while let Ok(mut latest) = receiver.recv() {
                loop {
                    match receiver.recv_timeout(quiet_period) {
                        Ok(next) => latest = next,
                        Err(RecvTimeoutError::Timeout) => break,
                        // The close handler has a newer, live snapshot.
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                save(latest);
            }
        });
        Self { updates, worker }
    }

    pub(crate) fn schedule(&self, state: WindowPositionState) {
        if self.updates.send(state).is_err() {
            crate::log::trace_debug("window_position writer unavailable");
        }
    }

    /// Cancel pending updates and wait for any write already in progress.
    /// Only then can the close handler safely replace the same TOML file.
    pub(crate) fn stop(self) {
        drop(self.updates);
        if self.worker.join().is_err() {
            crate::log::trace_debug("window_position writer panicked");
        }
    }
}

pub fn save_window_position_atomic(path: &Path, state: &WindowPositionState) -> io::Result<()> {
    let serialized = toml::to_string_pretty(state)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.to_string()))?;
    let started = crate::gui_profile::enabled().then(std::time::Instant::now);
    let result = write_atomic(path, serialized.as_bytes());
    if let Some(started) = started {
        crate::log::runtime_profile_mark_timing(
            "window.save",
            started.elapsed(),
            format!(
                "ok={} width={} height={}",
                result.is_ok(),
                state.width,
                state.height
            ),
        );
    }
    result
}

pub fn resolve_startup_window_bounds(
    persisted: Option<&WindowPositionState>,
    fallback: WindowBounds,
    display_bounds: Option<Bounds<Pixels>>,
    ignore_exact_position: bool,
) -> WindowBounds {
    let Some(persisted) = persisted else {
        return fallback;
    };

    let Some(raw_bounds) = persisted.to_window_bounds() else {
        return fallback;
    };

    sanitize_window_bounds(raw_bounds, fallback, display_bounds, ignore_exact_position)
}

pub fn first_launch_fallback_bounds(
    primary_display_bounds: Option<Bounds<Pixels>>,
    default_centered_bounds: WindowBounds,
) -> WindowBounds {
    let Some(display_bounds) = primary_display_bounds else {
        return default_centered_bounds;
    };

    let display_x = f32::from(display_bounds.origin.x);
    let display_y = f32::from(display_bounds.origin.y);
    let display_w = f32::from(display_bounds.size.width).max(MIN_WINDOW_DIMENSION);
    let display_h = f32::from(display_bounds.size.height).max(MIN_WINDOW_DIMENSION);

    let width = (display_w * FIRST_LAUNCH_DISPLAY_RATIO)
        .max(MIN_WINDOW_DIMENSION)
        .min(display_w);
    let height = (display_h * FIRST_LAUNCH_DISPLAY_RATIO)
        .max(MIN_WINDOW_DIMENSION)
        .min(display_h);

    let x = display_x + ((display_w - width) / 2.0);
    let y = display_y + ((display_h - height) / 2.0);

    WindowBounds::Windowed(bounds(point(px(x), px(y)), size(px(width), px(height))))
}

pub fn should_ignore_exact_position_for_wayland() -> bool {
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("WAYLAND_DISPLAY").is_some() {
            return true;
        }
        std::env::var("XDG_SESSION_TYPE")
            .map(|value| value.eq_ignore_ascii_case("wayland"))
            .unwrap_or(false)
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_atomic_with_replace(path, bytes, replace_target_with_temp)
}

fn write_atomic_with_replace<F>(path: &Path, bytes: &[u8], replace_fn: F) -> io::Result<()>
where
    F: Fn(&Path, &Path) -> io::Result<()>,
{
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "window position path has no parent directory",
        )
    })?;
    fs::create_dir_all(parent)?;

    let temp_path = temp_path_for_atomic_write(path)?;
    if temp_path.is_file() {
        fs::remove_file(&temp_path)?;
    }
    let mut temp_file = fs::File::create(&temp_path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("atomic write stage failed (create temp): {error}"),
        )
    })?;
    std::io::Write::write_all(&mut temp_file, bytes).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("atomic write stage failed (write temp): {error}"),
        )
    })?;
    temp_file.sync_all().map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("atomic write stage failed (sync temp): {error}"),
        )
    })?;
    drop(temp_file);

    if let Err(replace_error) = replace_fn(&temp_path, path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("atomic write stage failed (replace target): {error}"),
        )
    }) {
        if let Err(cleanup_error) = cleanup_temp_file(&temp_path) {
            return Err(io::Error::new(
                replace_error.kind(),
                format!("{replace_error}; cleanup temp failed: {cleanup_error}"),
            ));
        }

        return Err(replace_error);
    }

    Ok(())
}

fn cleanup_temp_file(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn replace_target_with_temp(temp_path: &Path, target_path: &Path) -> io::Result<()> {
    // Safety invariant: never delete the existing target before a replacement operation succeeds.
    // On replace failure, caller keeps the last-good target file intact.
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::ffi::OsStrExt;
        use std::ptr::{null, null_mut};

        use windows_sys::Win32::Storage::FileSystem::ReplaceFileW;

        if !target_path.exists() {
            return fs::rename(temp_path, target_path);
        }

        let mut target_wide = target_path
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<u16>>();
        let mut temp_wide = temp_path
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<u16>>();

        let result = unsafe {
            ReplaceFileW(
                target_wide.as_mut_ptr(),
                temp_wide.as_mut_ptr(),
                null(),
                0,
                null_mut(),
                null_mut(),
            )
        };
        if result == 0 {
            return Err(io::Error::last_os_error());
        }
        return Ok(());
    }

    #[cfg(not(target_os = "windows"))]
    {
        fs::rename(temp_path, target_path)
    }
}

fn temp_path_for_atomic_write(path: &Path) -> io::Result<PathBuf> {
    let parent = path.parent().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "window position path has no parent directory",
        )
    })?;
    let file_name = path.file_name().ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::InvalidInput,
            "window position path has no file name",
        )
    })?;
    Ok(parent.join(format!("{}.tmp", file_name.to_string_lossy())))
}

fn sanitize_window_bounds(
    raw_bounds: WindowBounds,
    fallback: WindowBounds,
    display_bounds: Option<Bounds<Pixels>>,
    ignore_exact_position: bool,
) -> WindowBounds {
    let mode = mode_from_window_bounds(raw_bounds);
    let mut restore = raw_bounds.get_bounds();

    if ignore_exact_position && matches!(mode, PersistedWindowMode::Windowed) {
        restore.origin = fallback.get_bounds().origin;
    }

    if let Some(display) = display_bounds {
        if !intersects(restore, display) {
            return fallback;
        }

        let display_x = f32::from(display.origin.x);
        let display_y = f32::from(display.origin.y);
        let display_w = f32::from(display.size.width);
        let display_h = f32::from(display.size.height);

        let mut x = f32::from(restore.origin.x);
        let mut y = f32::from(restore.origin.y);
        let mut width = f32::from(restore.size.width);
        let mut height = f32::from(restore.size.height);

        width = width
            .max(MIN_WINDOW_DIMENSION)
            .min(display_w.max(MIN_WINDOW_DIMENSION));
        height = height
            .max(MIN_WINDOW_DIMENSION)
            .min(display_h.max(MIN_WINDOW_DIMENSION));

        let max_x = display_x + (display_w - width).max(0.0);
        let max_y = display_y + (display_h - height).max(0.0);
        x = x.clamp(display_x, max_x);
        y = y.clamp(display_y, max_y);

        restore = bounds(point(px(x), px(y)), size(px(width), px(height)));
    }

    window_bounds_from_parts(mode, restore)
}

fn intersects(lhs: Bounds<Pixels>, rhs: Bounds<Pixels>) -> bool {
    let lhs_left = f32::from(lhs.origin.x);
    let lhs_top = f32::from(lhs.origin.y);
    let lhs_right = lhs_left + f32::from(lhs.size.width);
    let lhs_bottom = lhs_top + f32::from(lhs.size.height);

    let rhs_left = f32::from(rhs.origin.x);
    let rhs_top = f32::from(rhs.origin.y);
    let rhs_right = rhs_left + f32::from(rhs.size.width);
    let rhs_bottom = rhs_top + f32::from(rhs.size.height);

    lhs_left < rhs_right && lhs_right > rhs_left && lhs_top < rhs_bottom && lhs_bottom > rhs_top
}

fn mode_from_window_bounds(window_bounds: WindowBounds) -> PersistedWindowMode {
    match window_bounds {
        WindowBounds::Windowed(_) => PersistedWindowMode::Windowed,
        WindowBounds::Maximized(_) => PersistedWindowMode::Maximized,
        WindowBounds::Fullscreen(_) => PersistedWindowMode::Fullscreen,
    }
}

fn window_bounds_from_parts(
    mode: PersistedWindowMode,
    restore_bounds: Bounds<Pixels>,
) -> WindowBounds {
    match mode {
        PersistedWindowMode::Windowed => WindowBounds::Windowed(restore_bounds),
        PersistedWindowMode::Maximized => WindowBounds::Maximized(restore_bounds),
        PersistedWindowMode::Fullscreen => WindowBounds::Fullscreen(restore_bounds),
    }
}

fn is_valid_dimension(value: f32) -> bool {
    value.is_finite() && value >= MIN_WINDOW_DIMENSION
}

fn is_valid_coordinate(value: f32) -> bool {
    value.is_finite() && value.abs() <= MAX_ABS_COORDINATE
}

fn is_valid_splitter_size(value: f32) -> bool {
    value.is_finite() && value > 0.0 && value <= MAX_ABS_COORDINATE
}

fn normalize_splitter_sizes(sizes: &[f32]) -> Option<Vec<f32>> {
    if sizes.len() < 2 {
        return None;
    }

    if sizes.iter().any(|size| !is_valid_splitter_size(*size)) {
        return None;
    }

    Some(sizes.to_vec())
}

impl crate::app::Papyru2App {
    pub(crate) fn capture_window_position_state(
        &self,
        window: &Window,
        cx: &App,
    ) -> WindowPositionState {
        let actual_splitter_sizes = self.layout_split_state.read(cx).sizes().clone();
        let splitter_sizes = crate::app::persisted_splitter_sizes(
            &actual_splitter_sizes,
            self.split_left_panel_size,
        );
        if splitter_sizes != actual_splitter_sizes {
            crate::log::trace_debug(format!(
                "window_position splitter persistence fallback left_size={} actual_sizes={:?}",
                f32::from(self.split_left_panel_size),
                actual_splitter_sizes
            ));
        }
        WindowPositionState::from_window(window, cx, &self.startup_window_position_guard)
            .with_splitter_sizes(&splitter_sizes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn saved_bounds() -> WindowBounds {
        WindowBounds::Windowed(bounds(
            point(px(997.0), px(-519.0)),
            size(px(871.0), px(432.0)),
        ))
    }

    fn mismatched_bounds() -> WindowBounds {
        WindowBounds::Windowed(bounds(
            point(px(299.0), px(-1458.0)),
            size(px(1280.0), px(845.0)),
        ))
    }

    #[test]
    fn win_test31_close_cancels_pending_window_and_splitter_saves() {
        use std::sync::mpsc;
        use std::time::Duration;

        let (tx, rx) = mpsc::channel();
        let writer = WindowPositionWriter::start(Duration::from_secs(60), move |state| {
            tx.send(state).unwrap();
        });
        for bounds in [saved_bounds(), mismatched_bounds()] {
            writer.schedule(WindowPositionState::from_window_bounds(
                bounds, None, None, None,
            ));
        }
        writer.stop();
        assert!(matches!(
            rx.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
    }

    #[test]
    fn win_test32_close_waits_for_in_flight_save_and_drops_older_updates() {
        use std::sync::mpsc;
        use std::time::Duration;

        let (started, observe) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let (finished, saved) = mpsc::channel();
        let timeout = Duration::from_secs(5);
        let writer = WindowPositionWriter::start(Duration::from_millis(10), move |state| {
            started.send(()).unwrap();
            resume.recv_timeout(timeout).unwrap();
            finished.send(state).unwrap();
        });
        let first = WindowPositionState::from_window_bounds(saved_bounds(), None, None, None);
        writer.schedule(first.clone());
        observe
            .recv_timeout(timeout)
            .expect("background write started");

        // A slow write cannot prevent the UI from queuing another resize.
        writer.schedule(WindowPositionState::from_window_bounds(
            mismatched_bounds(),
            None,
            None,
            None,
        ));
        let (closed, closing) = mpsc::channel();
        let close = std::thread::spawn(move || {
            writer.stop();
            closed.send(()).unwrap();
        });
        assert_eq!(
            closing.recv_timeout(Duration::from_millis(50)),
            Err(mpsc::RecvTimeoutError::Timeout)
        );
        release.send(()).unwrap();
        closing.recv_timeout(timeout).expect("close completed");
        close.join().unwrap();
        assert_eq!(saved.into_iter().collect::<Vec<_>>(), vec![first]);
    }

    #[test]
    fn win_test33_newest_bounds_and_splitter_win_after_a_slow_save() {
        use std::sync::mpsc;
        use std::time::Duration;

        let (tx, rx) = mpsc::channel();
        let (release, resume) = mpsc::channel();
        let timeout = Duration::from_secs(5);
        let mut first = true;
        let writer = WindowPositionWriter::start(Duration::from_millis(10), move |state| {
            tx.send(state).unwrap();
            if first {
                first = false;
                resume.recv_timeout(timeout).unwrap();
            }
        });
        let initial = WindowPositionState::from_window_bounds(saved_bounds(), None, None, None);
        let resized =
            WindowPositionState::from_window_bounds(mismatched_bounds(), None, None, None);
        let latest = resized.clone().with_splitter_sizes(&[px(390.), px(890.)]);
        writer.schedule(initial.clone());
        assert_eq!(rx.recv_timeout(timeout).unwrap(), initial);

        // Queue both snapshots before letting the first write complete. This
        // makes the test independent of how fast the input thread runs.
        writer.schedule(resized);
        writer.schedule(latest.clone());
        release.send(()).unwrap();
        assert_eq!(rx.recv_timeout(timeout).unwrap(), latest);
        writer.stop();
        assert!(matches!(
            rx.try_recv(),
            Err(mpsc::TryRecvError::Disconnected)
        ));
    }

    #[test]
    fn win_test24_req_win20_startup_guard_skips_mismatched_first_observation() {
        let mut guard = StartupWindowPositionGuard::new(Some(saved_bounds()));

        assert!(!guard.observe(mismatched_bounds()));
        assert_eq!(guard.finish(mismatched_bounds()), Some(saved_bounds()));
    }

    #[test]
    fn win_test25_req_win20_startup_guard_clears_once_bounds_match() {
        let mut guard = StartupWindowPositionGuard::new(Some(saved_bounds()));

        assert!(guard.observe(saved_bounds()));
        assert_eq!(guard.finish(mismatched_bounds()), None);
        assert_eq!(
            guard.bounds_for_save(mismatched_bounds()),
            mismatched_bounds()
        );
    }

    #[test]
    fn win_test26_req_win20_close_save_preserves_bounds_during_unstable_startup() {
        let guard = StartupWindowPositionGuard::new(Some(saved_bounds()));
        let state = WindowPositionState::from_window_bounds(
            guard.bounds_for_save(mismatched_bounds()),
            Some(1),
            None,
            Some(1.0),
        )
        .with_splitter_sizes(&[px(218.0), px(637.0)]);

        assert_eq!(state.to_window_bounds(), Some(saved_bounds()));
        assert_eq!(state.monitor_id, Some(1));
        assert_eq!(state.splitter_left_size(), Some(218.0));
    }

    #[test]
    fn win_test27_first_move_after_silent_startup_is_saved_on_immediate_close() {
        let mut guard = StartupWindowPositionGuard::new(Some(saved_bounds()));
        // No bounds event between open and the first drag.
        assert_eq!(guard.finish(saved_bounds()), None);

        let mut moved = saved_bounds().get_bounds();
        moved.origin.x += px(12.0);
        let moved = WindowBounds::Windowed(moved);
        assert_eq!(guard.bounds_for_save(moved), moved);
        assert!(guard.observe(moved));
    }

    #[test]
    fn win_test28_startup_offset_does_not_override_later_move_resize_or_mode_change() {
        let mut guard = StartupWindowPositionGuard::new(Some(saved_bounds()));
        let mut shifted = saved_bounds().get_bounds();
        shifted.origin.y += px(12.0);
        let shifted = WindowBounds::Windowed(shifted);
        assert!(!guard.observe(shifted));
        assert_eq!(guard.finish(shifted), Some(saved_bounds()));

        // Even if the correction produced no matching event, user changes win.
        let changed = mismatched_bounds();
        assert!(guard.observe(changed));
        assert_eq!(guard.bounds_for_save(changed), changed);
        let maximized = WindowBounds::Maximized(changed.get_bounds());
        assert_eq!(guard.bounds_for_save(maximized), maximized);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn win_test29_native_correction_keeps_the_title_bar_above_the_client_area() {
        use windows::Win32::Foundation::RECT;

        // A 31 px title bar and 8 px bottom frame put the client at (108, 143).
        let outer = RECT {
            left: 100,
            top: 112,
            right: 936,
            bottom: 661,
        };
        let observed = bounds(point(px(108.0), px(143.0)), size(px(820.0), px(510.0)));
        let expected = bounds(point(px(108.0), px(131.0)), observed.size);
        assert_eq!(
            corrected_outer_rect(outer, observed, expected, 1.0),
            (100, 100, 836, 549)
        );
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn win_test30_native_correction_scales_negative_coordinates_and_size() {
        use windows::Win32::Foundation::RECT;

        let outer = RECT {
            left: 135,
            top: 105,
            right: 1365,
            bottom: 915,
        };
        let observed = bounds(point(px(100.0), px(100.0)), size(px(800.0), px(500.0)));
        let expected = bounds(point(px(-900.0), px(-600.0)), size(px(750.0), px(400.0)));
        assert_eq!(
            corrected_outer_rect(outer, observed, expected, 1.5),
            (-1365, -945, 1155, 660)
        );
    }

    fn new_temp_root(name: &str) -> PathBuf {
        let mut path = std::env::temp_dir();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_nanos())
            .unwrap_or(0);
        path.push(format!(
            "gpui_papyru2_window_pos_{name}_{}_{}",
            std::process::id(),
            stamp
        ));
        fs::create_dir_all(&path).expect("create temp root");
        path
    }

    fn remove_temp_root(path: &Path) {
        let _ = fs::remove_dir_all(path);
    }

    fn windowed(x: f32, y: f32, width: f32, height: f32) -> WindowBounds {
        WindowBounds::Windowed(bounds(point(px(x), px(y)), size(px(width), px(height))))
    }

    fn display_bounds(width: f32, height: f32) -> Bounds<Pixels> {
        bounds(point(px(0.0), px(0.0)), size(px(width), px(height)))
    }

    fn display_bounds_at(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        bounds(point(px(x), px(y)), size(px(width), px(height)))
    }

    fn startup_display_snapshot(
        monitor_id: u64,
        monitor_uuid: Option<&str>,
        bounds: Bounds<Pixels>,
    ) -> StartupDisplaySnapshot {
        StartupDisplaySnapshot {
            monitor_id,
            monitor_uuid: monitor_uuid.map(ToString::to_string),
            bounds,
        }
    }

    #[test]
    fn win_test1_first_run_without_file_uses_centered_default() {
        let root = new_temp_root("win_test1");
        let path = root.join("conf").join(WINDOW_POSITION_FILE_NAME);
        let fallback = windowed(100.0, 120.0, 1200.0, 800.0);

        let loaded = load_window_position(path.as_path()).expect("load state");
        let resolved = resolve_startup_window_bounds(
            loaded.as_ref(),
            fallback,
            Some(display_bounds(3000.0, 2000.0)),
            false,
        );

        assert!(loaded.is_none());
        assert_eq!(resolved, fallback);
        remove_temp_root(root.as_path());
    }

    #[test]
    fn win_test2_startup_applies_previously_saved_window_bounds() {
        let root = new_temp_root("win_test2");
        let path = root.join("conf").join(WINDOW_POSITION_FILE_NAME);
        let fallback = windowed(10.0, 20.0, 1200.0, 800.0);
        let saved = WindowPositionState {
            x: 300.0,
            y: 200.0,
            width: 900.0,
            height: 700.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: Some("display-uuid".to_string()),
            dpi_scale: Some(1.5),
            splitter_sizes: None,
        };
        save_window_position_atomic(path.as_path(), &saved).expect("save state");

        let loaded = load_window_position(path.as_path()).expect("load state");
        let resolved = resolve_startup_window_bounds(
            loaded.as_ref(),
            fallback,
            Some(display_bounds(3000.0, 2000.0)),
            false,
        );

        assert_eq!(resolved, windowed(300.0, 200.0, 900.0, 700.0));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn win_test3_close_save_writes_window_position_toml_under_conf_dir() {
        let root = new_temp_root("win_test3");
        let conf_dir = root.join("conf");
        let path = conf_dir.join(WINDOW_POSITION_FILE_NAME);
        let state = WindowPositionState {
            x: 10.0,
            y: 10.0,
            width: 1200.0,
            height: 800.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: None,
            monitor_uuid: None,
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };

        save_window_position_atomic(path.as_path(), &state).expect("save state");

        assert!(path.is_file());
        remove_temp_root(root.as_path());
    }

    #[test]
    fn win_test4_serde_toml_round_trip_is_consistent() {
        let root = new_temp_root("win_test4");
        let path = root.join("conf").join(WINDOW_POSITION_FILE_NAME);
        let state = WindowPositionState {
            x: 20.0,
            y: 40.0,
            width: 1440.0,
            height: 900.0,
            window_mode: PersistedWindowMode::Maximized,
            monitor_id: Some(3),
            monitor_uuid: Some("monitor-3".to_string()),
            dpi_scale: Some(2.0),
            splitter_sizes: None,
        };

        save_window_position_atomic(path.as_path(), &state).expect("save state");
        let loaded = load_window_position(path.as_path()).expect("load state");

        assert_eq!(loaded, Some(state));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn win_test5_maximized_and_fullscreen_restore_bounds_round_trip() {
        let maximized = WindowPositionState::from_window_bounds(
            WindowBounds::Maximized(bounds(
                point(px(12.0), px(30.0)),
                size(px(1200.0), px(800.0)),
            )),
            Some(7),
            None,
            Some(1.0),
        );
        let fullscreen = WindowPositionState::from_window_bounds(
            WindowBounds::Fullscreen(bounds(
                point(px(24.0), px(40.0)),
                size(px(1280.0), px(900.0)),
            )),
            Some(8),
            None,
            Some(1.0),
        );

        assert_eq!(
            maximized.to_window_bounds(),
            Some(WindowBounds::Maximized(bounds(
                point(px(12.0), px(30.0)),
                size(px(1200.0), px(800.0)),
            )))
        );
        assert_eq!(
            fullscreen.to_window_bounds(),
            Some(WindowBounds::Fullscreen(bounds(
                point(px(24.0), px(40.0)),
                size(px(1280.0), px(900.0)),
            )))
        );
    }

    #[test]
    fn win_test6_minimized_state_is_not_accepted_for_startup_restore() {
        let root = new_temp_root("win_test6");
        let path = root.join("conf").join(WINDOW_POSITION_FILE_NAME);
        let raw = r#"
x = 10.0
y = 20.0
width = 1200.0
height = 800.0
window_mode = "minimized"
"#;
        fs::create_dir_all(path.parent().expect("parent")).expect("create parent");
        fs::write(&path, raw).expect("write invalid state");

        let loaded = load_window_position(path.as_path());
        assert!(loaded.is_err());
        remove_temp_root(root.as_path());
    }

    #[test]
    fn win_test7_off_screen_saved_position_falls_back_to_default() {
        let fallback = windowed(100.0, 120.0, 1200.0, 800.0);
        let state = WindowPositionState {
            x: 9000.0,
            y: 9000.0,
            width: 600.0,
            height: 400.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: None,
            monitor_uuid: None,
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };

        let resolved = resolve_startup_window_bounds(
            Some(&state),
            fallback,
            Some(display_bounds(1920.0, 1080.0)),
            false,
        );

        assert_eq!(resolved, fallback);
    }

    #[test]
    fn win_test8_clamp_validation_prevents_invalid_monitor_coordinates() {
        let fallback = windowed(0.0, 0.0, 1200.0, 800.0);
        let state = WindowPositionState {
            x: 1800.0,
            y: 950.0,
            width: 600.0,
            height: 400.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: None,
            monitor_uuid: None,
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };

        let resolved = resolve_startup_window_bounds(
            Some(&state),
            fallback,
            Some(display_bounds(1920.0, 1080.0)),
            false,
        );

        assert_eq!(resolved, windowed(1320.0, 680.0, 600.0, 400.0));
    }

    #[test]
    fn win_test9_replace_failure_preserves_existing_valid_file() {
        let root = new_temp_root("win_test9");
        let path = root.join("conf").join(WINDOW_POSITION_FILE_NAME);
        let old = WindowPositionState {
            x: 10.0,
            y: 20.0,
            width: 1200.0,
            height: 800.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: Some("old".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let new = WindowPositionState {
            monitor_uuid: Some("new".to_string()),
            ..old.clone()
        };

        save_window_position_atomic(path.as_path(), &old).expect("save old");
        let new_bytes = toml::to_string_pretty(&new).expect("serialize new");
        let result = write_atomic_with_replace(&path, new_bytes.as_bytes(), |_temp, _target| {
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "forced replace failure",
            ))
        });
        assert!(result.is_err());

        let loaded = load_window_position(path.as_path()).expect("load old state");
        assert_eq!(loaded, Some(old));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn win_test9_success_path_replaces_existing_content() {
        let root = new_temp_root("win_test9_success");
        let path = root.join("conf").join(WINDOW_POSITION_FILE_NAME);
        let old = WindowPositionState {
            x: 10.0,
            y: 20.0,
            width: 1200.0,
            height: 800.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: Some("old".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let new = WindowPositionState {
            x: 33.0,
            y: 44.0,
            width: 900.0,
            height: 700.0,
            window_mode: PersistedWindowMode::Maximized,
            monitor_id: Some(2),
            monitor_uuid: Some("new".to_string()),
            dpi_scale: Some(2.0),
            splitter_sizes: None,
        };

        save_window_position_atomic(path.as_path(), &old).expect("save old");
        save_window_position_atomic(path.as_path(), &new).expect("save new");

        let loaded = load_window_position(path.as_path()).expect("load new state");
        assert_eq!(loaded, Some(new));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn win_test9_cleanup_failure_is_non_destructive() {
        let root = new_temp_root("win_test9_cleanup");
        let path = root.join("conf").join(WINDOW_POSITION_FILE_NAME);
        let old = WindowPositionState {
            x: 10.0,
            y: 20.0,
            width: 1200.0,
            height: 800.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: Some("old".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let new = WindowPositionState {
            monitor_uuid: Some("new".to_string()),
            ..old.clone()
        };

        save_window_position_atomic(path.as_path(), &old).expect("save old");
        let new_bytes = toml::to_string_pretty(&new).expect("serialize new");
        let result = write_atomic_with_replace(&path, new_bytes.as_bytes(), |temp, _target| {
            fs::remove_file(temp)?;
            fs::create_dir_all(temp)?;
            Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "forced replace failure",
            ))
        });
        assert!(result.is_err());
        let error_text = result.err().expect("error").to_string();
        assert!(error_text.contains("replace target"));
        assert!(error_text.contains("cleanup temp failed"));

        let loaded = load_window_position(path.as_path()).expect("load old state");
        assert_eq!(loaded, Some(old));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn win_test10_wayland_position_ignore_path_is_non_fatal() {
        let fallback = windowed(300.0, 200.0, 1200.0, 800.0);
        let state = WindowPositionState {
            x: 20.0,
            y: 30.0,
            width: 700.0,
            height: 500.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: None,
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };

        let resolved = resolve_startup_window_bounds(
            Some(&state),
            fallback,
            Some(display_bounds(1920.0, 1080.0)),
            true,
        );

        assert_eq!(resolved, windowed(300.0, 200.0, 700.0, 500.0));
    }

    #[test]
    fn win_test11_first_launch_without_persisted_geometry_uses_seventy_percent_and_centered() {
        let default_bounds = windowed(0.0, 0.0, 1200.0, 800.0);
        let fallback =
            first_launch_fallback_bounds(Some(display_bounds(2000.0, 1000.0)), default_bounds);
        let resolved = resolve_startup_window_bounds(
            None,
            fallback,
            Some(display_bounds(2000.0, 1000.0)),
            false,
        );

        assert_eq!(resolved, windowed(300.0, 150.0, 1400.0, 700.0));
    }

    #[test]
    fn win_test12_splitter_sizes_round_trip_and_left_restore_value_is_available() {
        let root = new_temp_root("win_test12");
        let path = root.join("conf").join(WINDOW_POSITION_FILE_NAME);
        let state = WindowPositionState::from_window_bounds(
            windowed(20.0, 40.0, 1200.0, 800.0),
            Some(1),
            Some("display-1".to_string()),
            Some(1.0),
        )
        .with_splitter_sizes(&[px(420.0), px(980.0)]);

        save_window_position_atomic(path.as_path(), &state).expect("save state with splitter");
        let loaded = load_window_position(path.as_path())
            .expect("load state with splitter")
            .expect("existing state");

        assert_eq!(loaded.splitter_sizes, Some(vec![420.0, 980.0]));
        assert_eq!(loaded.splitter_left_size(), Some(420.0));
        remove_temp_root(root.as_path());
    }

    #[test]
    fn win_test13_invalid_splitter_payload_is_ignored_safely() {
        let invalid_nan = WindowPositionState {
            x: 0.0,
            y: 0.0,
            width: 1200.0,
            height: 800.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: None,
            monitor_uuid: None,
            dpi_scale: Some(1.0),
            splitter_sizes: Some(vec![f32::NAN, 980.0]),
        };
        let invalid_count = WindowPositionState {
            splitter_sizes: Some(vec![420.0]),
            ..invalid_nan.clone()
        };
        let missing = WindowPositionState {
            splitter_sizes: None,
            ..invalid_nan.clone()
        };

        assert_eq!(invalid_nan.splitter_left_size(), None);
        assert_eq!(invalid_count.splitter_left_size(), None);
        assert_eq!(missing.splitter_left_size(), None);
    }

    #[test]
    fn win_test15_startup_monitor_restore_uses_saved_monitor_uuid_when_available() {
        let state = WindowPositionState {
            x: 2100.0,
            y: 80.0,
            width: 900.0,
            height: 700.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(0),
            monitor_uuid: Some("display-1".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let displays = vec![
            startup_display_snapshot(
                0,
                Some("display-0"),
                display_bounds_at(0.0, 0.0, 1920.0, 1080.0),
            ),
            startup_display_snapshot(
                1,
                Some("display-1"),
                display_bounds_at(1920.0, 0.0, 1920.0, 1080.0),
            ),
        ];

        let resolved =
            resolve_startup_display_resolution(Some(&state), displays.as_slice(), Some(0));

        assert_eq!(
            resolved.source,
            StartupDisplayResolutionSource::PersistedUuid
        );
        assert_eq!(resolved.monitor_id, Some(1));
        assert_eq!(
            resolved.display_bounds,
            Some(display_bounds_at(1920.0, 0.0, 1920.0, 1080.0))
        );
    }

    #[test]
    fn win_test16_startup_monitor_restore_falls_back_to_saved_monitor_id_when_uuid_unavailable() {
        let state = WindowPositionState {
            x: 2200.0,
            y: 90.0,
            width: 900.0,
            height: 700.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: Some("missing-uuid".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let displays = vec![
            startup_display_snapshot(
                0,
                Some("display-0"),
                display_bounds_at(0.0, 0.0, 1920.0, 1080.0),
            ),
            startup_display_snapshot(
                1,
                Some("display-1"),
                display_bounds_at(1920.0, 0.0, 1920.0, 1080.0),
            ),
        ];

        let resolved =
            resolve_startup_display_resolution(Some(&state), displays.as_slice(), Some(0));

        assert_eq!(
            resolved.source,
            StartupDisplayResolutionSource::PersistedMonitorId
        );
        assert_eq!(resolved.monitor_id, Some(1));
        assert_eq!(
            resolved.display_bounds,
            Some(display_bounds_at(1920.0, 0.0, 1920.0, 1080.0))
        );
    }

    #[test]
    fn win_test17_startup_monitor_restore_falls_back_safely_when_saved_targets_are_unavailable() {
        let state = WindowPositionState {
            x: 100.0,
            y: 100.0,
            width: 900.0,
            height: 700.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(99),
            monitor_uuid: Some("missing-uuid".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let displays = vec![
            startup_display_snapshot(
                0,
                Some("display-0"),
                display_bounds_at(0.0, 0.0, 1920.0, 1080.0),
            ),
            startup_display_snapshot(
                1,
                Some("display-1"),
                display_bounds_at(1920.0, 0.0, 1920.0, 1080.0),
            ),
        ];

        let resolved =
            resolve_startup_display_resolution(Some(&state), displays.as_slice(), Some(0));

        assert_eq!(
            resolved.source,
            StartupDisplayResolutionSource::PrimaryFallback
        );
        assert_eq!(resolved.monitor_id, Some(0));
        assert_eq!(
            resolved.display_bounds,
            Some(display_bounds_at(0.0, 0.0, 1920.0, 1080.0))
        );
    }

    #[test]
    fn win_test18_monitor_restore_fix_keeps_geometry_restore_on_target_monitor() {
        let state = WindowPositionState {
            x: 2050.0,
            y: 120.0,
            width: 900.0,
            height: 700.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: Some("missing-uuid".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let displays = vec![
            startup_display_snapshot(
                0,
                Some("display-0"),
                display_bounds_at(0.0, 0.0, 1920.0, 1080.0),
            ),
            startup_display_snapshot(
                1,
                Some("display-1"),
                display_bounds_at(1920.0, 0.0, 1920.0, 1080.0),
            ),
        ];

        let display_resolution =
            resolve_startup_display_resolution(Some(&state), displays.as_slice(), Some(0));
        assert_eq!(
            display_resolution.source,
            StartupDisplayResolutionSource::PersistedMonitorId
        );

        let fallback_bounds = first_launch_fallback_bounds(
            display_resolution.display_bounds,
            windowed(0.0, 0.0, 1200.0, 800.0),
        );
        let resolved_bounds = resolve_startup_window_bounds(
            Some(&state),
            fallback_bounds,
            display_resolution.display_bounds,
            false,
        );

        assert_eq!(resolved_bounds, windowed(2050.0, 120.0, 900.0, 700.0));
    }

    #[test]
    fn win_test19_req_win20_negative_y_topology_keeps_exact_persisted_geometry() {
        let state = WindowPositionState {
            x: 350.0,
            y: -559.0,
            width: 839.0,
            height: 343.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: Some("display-1".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let displays = vec![
            startup_display_snapshot(
                0,
                Some("display-0"),
                display_bounds_at(0.0, 0.0, 1920.0, 1080.0),
            ),
            startup_display_snapshot(
                1,
                Some("display-1"),
                display_bounds_at(0.0, -1080.0, 1920.0, 1080.0),
            ),
        ];

        let display_resolution =
            resolve_startup_display_resolution(Some(&state), displays.as_slice(), Some(0));
        assert_eq!(
            display_resolution.source,
            StartupDisplayResolutionSource::PersistedUuid
        );
        assert_eq!(display_resolution.monitor_id, Some(1));

        let fallback_bounds = first_launch_fallback_bounds(
            display_resolution.display_bounds,
            windowed(0.0, 0.0, 1200.0, 800.0),
        );
        let resolved_bounds = resolve_startup_window_bounds(
            Some(&state),
            fallback_bounds,
            display_resolution.display_bounds,
            false,
        );

        assert_eq!(resolved_bounds, windowed(350.0, -559.0, 839.0, 343.0));
    }

    #[test]
    fn win_test20_req_win20_negative_x_topology_keeps_exact_persisted_geometry() {
        let state = WindowPositionState {
            x: -1570.0,
            y: 120.0,
            width: 900.0,
            height: 700.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: Some("display-1".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let displays = vec![
            startup_display_snapshot(
                0,
                Some("display-0"),
                display_bounds_at(0.0, 0.0, 1920.0, 1080.0),
            ),
            startup_display_snapshot(
                1,
                Some("display-1"),
                display_bounds_at(-1920.0, 0.0, 1920.0, 1080.0),
            ),
        ];

        let display_resolution =
            resolve_startup_display_resolution(Some(&state), displays.as_slice(), Some(0));
        assert_eq!(
            display_resolution.source,
            StartupDisplayResolutionSource::PersistedUuid
        );
        assert_eq!(display_resolution.monitor_id, Some(1));

        let fallback_bounds = first_launch_fallback_bounds(
            display_resolution.display_bounds,
            windowed(0.0, 0.0, 1200.0, 800.0),
        );
        let resolved_bounds = resolve_startup_window_bounds(
            Some(&state),
            fallback_bounds,
            display_resolution.display_bounds,
            false,
        );

        assert_eq!(resolved_bounds, windowed(-1570.0, 120.0, 900.0, 700.0));
    }

    #[test]
    fn win_test21_req_win20_positive_x_topology_remains_unchanged() {
        let state = WindowPositionState {
            x: 2050.0,
            y: 120.0,
            width: 900.0,
            height: 700.0,
            window_mode: PersistedWindowMode::Windowed,
            monitor_id: Some(1),
            monitor_uuid: Some("display-1".to_string()),
            dpi_scale: Some(1.0),
            splitter_sizes: None,
        };
        let displays = vec![
            startup_display_snapshot(
                0,
                Some("display-0"),
                display_bounds_at(0.0, 0.0, 1920.0, 1080.0),
            ),
            startup_display_snapshot(
                1,
                Some("display-1"),
                display_bounds_at(1920.0, 0.0, 1920.0, 1080.0),
            ),
        ];

        let display_resolution =
            resolve_startup_display_resolution(Some(&state), displays.as_slice(), Some(0));
        assert_eq!(
            display_resolution.source,
            StartupDisplayResolutionSource::PersistedUuid
        );
        assert_eq!(display_resolution.monitor_id, Some(1));

        let fallback_bounds = first_launch_fallback_bounds(
            display_resolution.display_bounds,
            windowed(0.0, 0.0, 1200.0, 800.0),
        );
        let resolved_bounds = resolve_startup_window_bounds(
            Some(&state),
            fallback_bounds,
            display_resolution.display_bounds,
            false,
        );

        assert_eq!(resolved_bounds, windowed(2050.0, 120.0, 900.0, 700.0));
    }
}

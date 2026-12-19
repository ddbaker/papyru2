# Testing the Windows desktop with Computer Use

**Every full test includes all Computer Use regression cases.** Run both workloads below alongside the existing full Rust suite. Report each workload's measurements and failures. If any required case is skipped or blocked, mark the full test incomplete and explain why.

Run this check on a Windows desktop before a release or after a GPUI upgrade. The Rust tests launch the real release executable, collect measurements and check the results. Computer Use supplies the mouse and keyboard actions. These tests need an interactive session and are separate from unattended Cargo tests.

## Setup

Use the Computer Use skill. Close other instances of papyru2 first. Work from the repository root with an unlocked desktop, Windows keyboard input in English and at least 1100 × 800 usable logical pixels. Keep other programs from taking focus during the exercise.

Build the app and check the test harness.

~~~powershell
rtk cargo build --release --locked --offline --bin papyru2
rtk cargo test --manifest-path tools/gui_performance/Cargo.toml --locked --offline --target-dir target/gui-performance
~~~

The second command runs the checks on the measurement code. Use the following commands **one at a time** for the interactive tests. Leave the test process running while driving the window. Each launch allows 15 minutes. The timeout reports the child PID and leaves the window for a normal close.

~~~powershell
rtk cargo test --manifest-path tools/gui_performance/Cargo.toml --locked --offline --target-dir target/gui-performance desktop_current -- --ignored --nocapture
rtk cargo test --manifest-path tools/gui_performance/Cargo.toml --locked --offline --target-dir target/gui-performance desktop_eventual -- --ignored --nocapture
~~~

The tests use the two documented homes under `target-codex/boot_profile_workloads`.

| Case | Fixture | Minimum directories | Minimum files |
| --- | --- | ---: | ---: |
| desktop_current | `current_1000d_5000f_20260425_222457` | 1,000 | 5,000 |
| desktop_eventual | `eventual_3500d_50000f_20260425_222457` | 3,500 | 50,000 |

Each run creates a fresh `PAPYRU2_HOME` under `target-codex/gui-runs`. A Windows directory junction exposes the fixture's actual `data/user_document` as a single collapsed folder named `workload`. This adds one directory level. The application scans it in the background. Do not browse or edit files in the junction. The new note, configuration, window state and logs are separate from the original fixture. Runs are retained.

## Computer Use procedure

1. Select the one window owned by this checkout's `target/release/papyru2.exe`. Stop if selection is ambiguous. Use fresh screenshots for every click or drag. Check today's day folder appears first and that the tree finishes loading. The `workload` row appears after the full scan. If measuring startup, let the app paint before capturing it.
2. Click the blank subject field and verify focus. Press **g** once. Check for `g.txt` in today's folder. Allow time for a background scan. If the subject changed and the editor is enabled but the row stays missing, record the failure and continue in the same editor without retrying the subject key.
3. Click inside the editor below the subject and check the caret. Press **a**, **b**, **c** separately. Press **Left**, **d**, **Right**. The text should be `abdc`.
4. Press **Left**, **Right**, **e**, **Left**, **Right**, **f**. Check that the editor reads `abdcef`. Use individual key presses. Allow at least one six-second autosave to finish before the final edits and another after them. Wait at least 15 seconds after the final key to let the scheduled save and background scan complete. If a scan took longer during startup, allow extra time. The Rust checks require at least two separate saves followed by an unchanged-tree refresh.
5. Drag the right border inward by about 80 px. Drag the title bar about 110 px right and 80 px down. If the edge drag misses, use **Alt+Space** and select **Size** in the system menu. Press **Left** to select the left edge, **Right** several times to shrink the window by at least 20 logical pixels, then **Enter**. Move the window using its title bar. Avoid snapping or maximizing. Close normally with **Alt+F4**.
6. The test relaunches automatically. Select the new window from the window list. Check its size and position, wait for today's folder, the saved note and the `workload` row, then close with **Alt+F4**. Inspect the test result and measurements. Do not launch a third instance.

## What the measurements mean

`edit.log` and `restart.log` contain separate runtime events for the two processes. `measurements.txt` holds the summary. Times come from the app and test launcher, so time spent reading a screenshot or waiting between Computer Use calls does not add to the recorded input-to-paint interval. The app only enables these extra probes when both `PAPYRU2_RUNTIME_PROFILE=1` and `PAPYRU2_GUI_PROFILE=1`. The runner also enables the existing boot profile. The GUI profiler buffers runtime events until normal close or a 256 KiB batch. Review the logs after closing. An interrupted process can lose the final batch. The test rejects incomplete or corrupt measurements and lists each missed timing limit in the summary.

| Measurement | Start and end | Initial regression limit |
| --- | --- | ---: |
| First editor paint | Process launch to the first visible editor paint callback | 3 s |
| Full tree | Process launch to the first visible non-padding row after the full scan, on each launch | 20 s |
| Create file | First subject change to successful exclusive creation of the empty file | < 250 ms |
| Show title | First subject change to visible subject paint | < 250 ms |
| Editor change | User buffer change to the next visible editor paint | 175 ms |
| Cursor movement | Left or right action to a visible editor paint with a changed cursor position | 175 ms |
| UI delay | Extra time beyond a 50 ms foreground timer while editing, reported as one-second maxima | 175 ms |

On Windows, the worker creates the file before reporting success. The empty file handle closes in the background. Compare `file.create_handle_closed` in the runtime log with the creation and subject paint times. The handle close is timed separately and can finish after the first paint.

See the [Windows performance investigation](new_note_creation_performance.md) for the timing evidence and changes. If a foreground delay coincides with a move or resize, compare the timestamps with `window.save` in the session logs. The final save completes before the close event is recorded.

These are local regression budgets. The 175 ms limit targets the 180–240 ms stalls previously observed when unchanged trees were rebuilt. The original investigation is in the local project notes at `_spec/editor_autosave_lag_mitigation_plan_2026-04-26.md`. Retain the cold run and compare it with a warm run if the first scan is slow. A GPUI paint callback measures application rendering. The interval excludes keyboard hardware, input queues before dispatch and monitor presentation. The timer can also detect OS scheduling delays. Computer Use sends individual keys with pauses between actions. This measures distinct edits and cursor moves across autosave cycles. It does not simulate sustained fast typing. Inspect the autosave, watcher and input timestamps together before attributing a delay to the application.

The placement check compares the original 900 × 550 client area at (128, 140), the live bounds before close, `conf/window_position.toml`, and the actual reopened bounds. It requires both a move and a resize of at least 20 logical pixels and allows 2 pixels of rounding. The test requires six edit paints, six cursor paints and at least ten one-second UI samples. It also checks scheduled autosaves, the exact saved text and a restart scan with one extra file and no directory read errors.

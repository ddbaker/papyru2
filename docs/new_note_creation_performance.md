# Windows performance investigation for new notes and window saves

December 19, 2026 · papyru2 0.75.0 · Windows release build

## Symptom

Typing the first character of a note's subject sometimes left the subject blank for more than half a second. With 50,006 files, one run took 922 ms to return the new note's path and 927 ms to paint the subject. A similar delay occurred with 5,002 files. Other launches were fast, so a single run could miss the problem.

## What the timing log showed

The slow 50,006-file run recorded the following sequence. Times begin at the first subject change.

| Elapsed | Event |
| ---: | --- |
| 0 ms | The file watcher reported creation in the same millisecond as the subject change. |
| 205 ms | The watcher finished debouncing the event. |
| 922 ms | The file worker returned the new path. |
| 923 ms | The application requested a background tree refresh. |
| 927 ms | GPUI painted the subject. |

The refresh request came after the long wait. To isolate the wait, a small Rust probe measured exclusive open, handle close and read separately. Closing the handle was the most variable step. A later run of the instrumented application measured **751 ms inside the Windows handle close**. That run painted the subject in **5 ms**.

## Change

1. In [`file_update_handler.rs`](../src/file_update_handler.rs), the file worker still creates the daily directory, resolves name collisions and opens the new file with `create_new(true)`. A failed creation still returns an error and rolls the workflow back to neutral.
2. After the operating system creates the empty file, the worker schedules the Windows handle close on the blocking pool. The UI and the serialized file worker can both continue. The background task owns only the open handle. It never writes to a path that might have been renamed.
3. The [editor](../src/editor.rs) installs the known empty contents without reading the file back. Existing notes still load their text from disk. Both paths share the same highlighter, cursor and programmatic-change handling.

This preserves the ordering of creation, rename and autosave. The file exists before the app switches to editing. Autosave still uses the existing atomic write and sync path. Only Windows defers the handle close.

## Regression checks

Follow the [Computer Use procedure](gui_performance.md) with a fresh test home for each run. Run both workloads, keep slow results, and compare first launches with repeats. The measurements use the app's event timestamps, excluding time between Computer Use actions.

- Measure `subject.first_edit` to `file.create` and to `subject.first_edit_painted`. Each must be **under 250 ms**. The harness tests both sides of this boundary.
- Inspect `file.create_handle_closed` in `edit.log` for the background close time. It may finish after the first paint. A 0 ms result for creation means the two timestamps fell in the same millisecond.
- Verify the note appears, accepts edits, survives autosave and reopens with the expected contents. Check the live bounds before close against the saved TOML and the reopened window.
- Keep the foreground timer check separate. If it fails, compare the spike with edit, watcher, autosave and window events before assigning a cause.

## Measurements

| Windows run | File creation | First subject paint |
| --- | ---: | ---: |
| Earlier slow run, 5,002 files | 607 ms | 610 ms |
| Earlier slow run, 50,006 files | 922 ms | 927 ms |
| After the change, 50,006 files with a 751 ms handle close | 0 ms | 5 ms |

## A separate delay during window movement

The full desktop test caught another delay after editing. With 5,002 files, the foreground timer reported 642 ms during a drag, about nine seconds after the last watcher refresh. The next diagnostic build recorded the duration of each atomic settings write in `window.save`. With 50,006 files it produced these pairs.

| Action | Time spent saving window settings | Excess delay on the foreground timer |
| --- | ---: | ---: |
| First edge drag | 730 ms | 723 ms |
| Second edge drag | 730 ms | 705 ms |
| Keyboard resize | 777 ms | 785 ms |
| Title-bar move | 799 ms | 781 ms |

The foreground timer samples a 50 ms interval. Its excess delay depends on when the operation starts relative to that interval. The old code saved immediately in the bounds callback and then suppressed updates for a second. The splitter callback also wrote directly. Synchronizing the temporary file and replacing `conf/window_position.toml` could therefore block the application during a drag.

The UI still captures the window bounds, monitor and splitter sizes together. A single [background writer](../src/window_position.rs) waits for one second of quiet before saving the latest snapshot. The atomic write and replacement logic is unchanged. On normal close, the app first flushes the editor. If that succeeds, it discards pending position updates and waits for any write already in progress. It then captures and saves the live final bounds. This ordering prevents a delayed resize from overwriting the final position or competing for the same temporary file.

The writer tests cover a pending save, a write in progress and a burst of window and splitter updates. The desktop regression compares the actual pre-close bounds, saved TOML and reopened window. Keep checking the 175 ms foreground timer limit during resize and movement as well as during editing.

## Verification on the final Windows release build

All 490 Rust tests passed, including the three Windows package checks. The three GUI harness unit tests and both desktop cases also passed. Each desktop case used a fresh home, a real release process and a second launch after normal close.

| Files | First paint | Full tree | New file | First subject paint | Slowest edit paint | Slowest caret paint | Largest foreground delay |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 5,002 | 456 ms | 630 ms | 0 ms | 2 ms | 2.533 ms | 2.573 ms | 15.785 ms |
| 50,006 | 167 ms | 2,399 ms | 0 ms | 5 ms | 5.134 ms | 5.496 ms | 18.904 ms |

The first two columns of timings start at launch. New file and first subject paint start at the first subject change. Each workload included six individual edits and six caret movements. In both cases, reopening `g.txt` showed `abdcef`, including the character inserted in the middle. The saved position and size matched the live window before close and after restart.

In the 50,006-file run the close of the new file handle took 716 ms. A settings write during keyboard resizing took 861 ms. Both ran in the background. Normal exit still waits for the final settings save, which took 876 ms on this run.

The local runs are `5000-1797688676231` and `50000-1797689073609` under `target-codex/gui-runs/`. See each run's `measurements.txt`, `edit.log` and `restart.log`. These observations cover Windows only. Full tree loading varies between launches and has its own timing budget.

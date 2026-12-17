# Windows frame scheduling in papyru2 0.74.0

The `[patch.crates-io]` entry in [Cargo.toml](../Cargo.toml) keeps GPUI Fast enabled and replaces just its Windows backend. The local copy is [gpui-fast-windows 0.1.23](https://crates.io/crates/gpui-fast-windows/0.1.23) with [upstream pull request 268](https://github.com/longbridge/gpui-fast/pull/268) applied. The original [Apache 2.0 license](gpui-fast-windows/LICENSE) is included.

The first frame request can arrive while Windows still has the window hidden. In 0.1.23 the worker can skip that frame while leaving the request pending. Later edits then fail to wake it. A single forced paint displays the tree but leaves the next edit waiting. The upstream change restores frame delivery when the window becomes visible.

## Source and verification

- The registry archive has SHA-256 `990758fb623aff96f8d097d103cd41e6ad1c6538ae9399c8d3346b0b99a703ab`. Its normalized manifest, build script, sources, resources, README and license are included.
- The [backport](https://github.com/longbridge/gpui-fast/commit/6b5c9c0518f538cc9694e17607761141287e37fb) changes `src/fast/frame_schedule.rs`, `src/fast/minimize_restore.rs`, `src/platform.rs` and `src/window.rs`. The upstream diff applies with `git apply -p3 --directory=vendor/gpui-fast-windows` from the project root.
- Once a published GPUI Fast release includes the fix, switch the manifest and lockfile back to the registry backend. Run the [Windows release tests](../docs/release_packaging_with_icons.md) against a fresh package. The initial tree and the first subject edit must paint without a window drag or a forced repaint.

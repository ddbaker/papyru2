# Third-Party Notices

This file records third-party components redistributed with papyru2 release
packages.

## GPUI Fast for Windows

The Windows executables use [gpui-fast-windows 0.1.23](https://crates.io/crates/gpui-fast-windows/0.1.23)
with the [frame scheduling fix from Longbridge](https://github.com/longbridge/gpui-fast/pull/268)
backported to the Windows backend.

Copyright 2022 - 2025 Zed Industries, Inc.

Copyright 2026 Longbridge.

The source and Apache License, Version 2.0 are included in the source tree
under `vendor/gpui-fast-windows`. Portable packages include the Apache License
text in `licenses/harper/LICENSE-Apache-2.0.txt`.

## Harper / harper-ls

- Component: Harper language server (`harper-ls`, `harper-ls.exe`)
- Upstream: https://github.com/Automattic/harper
- Version included: 2.1.0
- License: Apache License, Version 2.0
- Packaged location: `bin/harper-ls` or `bin/harper-ls.exe`
- Modifications: None

The Apache License, Version 2.0 text for Harper is included in the source tree
at `licenses/harper/LICENSE-Apache-2.0.txt` and in portable release archives at
`licenses/harper/LICENSE-Apache-2.0.txt`.

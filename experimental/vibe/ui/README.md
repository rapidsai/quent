<!-- SPDX-FileCopyrightText: Copyright (c) 2026 NVIDIA CORPORATION & AFFILIATES. All rights reserved. -->
<!-- SPDX-License-Identifier: Apache-2.0 -->

# Experimental Schema Explorer workspace

This is a self-contained pnpm workspace. It does not register
packages, scripts, catalogs, or dependencies in the repository's main `ui`
workspace and does not add features to existing Rust crates.

The workspace consumes existing code through dependencies:

- `schema-viewer` inspects schemas through `@quent/schema`.
- `schema-explorer` opens YAML models with the same WASM package.
- `schema-explorer` depends on the local `schema-viewer` package.

From the repository root:

```sh
pixi run --frozen pnpm --dir experimental/vibe/ui install --frozen-lockfile
pixi run --frozen pnpm --dir experimental/vibe/ui schema:ci
pixi run --frozen pnpm --dir experimental/vibe/ui explorer
```

The explorer is normally available at `http://localhost:5173`.

## Editor setup

This workspace uses Oxlint and Oxfmt through Vite+. For editor diagnostics and
formatting, open `experimental/vibe/ui` as the workspace root and select the
[Oxc extension] instead of ESLint and Prettier. The command-line equivalents,
from the repository root, are:

```sh
pixi run --frozen pnpm --dir experimental/vibe/ui lint
pixi run --frozen pnpm --dir experimental/vibe/ui format
```

[Oxc extension]: https://marketplace.visualstudio.com/items?itemName=oxc.oxc-vscode

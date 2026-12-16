// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

#[cfg(feature = "ui")]
const UI_BUILD_INPUTS: &[&str] = &[
    "src",
    "public",
    "index.html",
    "package.json",
    "pnpm-lock.yaml",
    "pnpm-workspace.yaml",
    "scripts/format-bindings.ts",
    "tsconfig.base.json",
    "tsconfig.json",
    "tsconfig.node.json",
    "tsr.config.json",
    "vite.config.ts",
];

#[cfg(feature = "ui")]
const UI_PACKAGES: &[&str] = &["client", "components", "hooks", "query-analysis", "utils"];

#[cfg(feature = "ui")]
const UI_PACKAGE_INPUTS: &[&str] = &["src", "package.json", "tsconfig.json", "vite.config.ts"];

// The UI bundles the schema WASM, so changes to the inspector or its Rust
// dependencies must trigger a rebuild of the embedded assets.
#[cfg(feature = "ui")]
const SCHEMA_BUILD_INPUTS: &[&str] = &[
    "Cargo.lock",
    "Cargo.toml",
    "crates/schema/src",
    "crates/schema/Cargo.toml",
    "crates/schema/ts/src",
    "crates/schema/ts/build-wasm.mjs",
    "crates/schema/ts/package.json",
    "crates/schema/ts/tsconfig.json",
    "crates/schema/wasm/src",
    "crates/schema/wasm/Cargo.toml",
    "crates/constraints",
    "crates/dag",
    "crates/fsm",
    "crates/log",
    "crates/metric",
    "crates/os",
    "crates/ref-target",
    "crates/ref-tree",
    "crates/resource",
    "crates/yaml",
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(feature = "ui")]
    build_ui()?;

    Ok(())
}

#[cfg(feature = "ui")]
fn build_ui() -> Result<(), Box<dyn std::error::Error>> {
    let ui_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../ui");
    let bindings_dir = ui_dir.join("generated/ts-bindings");
    let rerun_if_changed = |path: &std::path::Path| {
        println!("cargo:rerun-if-changed={}", path.display());
    };
    for path in UI_BUILD_INPUTS {
        rerun_if_changed(&ui_dir.join(path));
    }
    for package in UI_PACKAGES {
        let package_dir = ui_dir.join("packages/@quent").join(package);
        for path in UI_PACKAGE_INPUTS {
            rerun_if_changed(&package_dir.join(path));
        }
    }

    let workspace_dir = ui_dir.join("..");
    for path in SCHEMA_BUILD_INPUTS {
        rerun_if_changed(&workspace_dir.join(path));
    }

    // The schema WASM build needs its own target directory while the outer Cargo build holds its lock.
    let wasm_target_dir =
        std::path::PathBuf::from(std::env::var_os("OUT_DIR").ok_or("missing OUT_DIR")?)
            .join("schema-wasm-target");
    let run_pnpm = |args: &[&str]| -> Result<(), Box<dyn std::error::Error>> {
        let output = std::process::Command::new("pnpm")
            .args(args)
            .env("CARGO_TARGET_DIR", &wasm_target_dir)
            .current_dir(&ui_dir)
            .output()?;
        let stderr = String::from_utf8_lossy(&output.stderr);
        // Vite prefixes warnings with "(!)".
        let has_warnings = stderr
            .lines()
            .any(|line| line.trim_start().starts_with("(!)"));
        if !output.status.success() || has_warnings {
            for line in String::from_utf8_lossy(&output.stdout).lines() {
                println!("cargo:warning=pnpm: {line}");
            }
            for line in stderr.lines() {
                println!("cargo:warning=pnpm: {line}");
            }
        }
        if !output.status.success() {
            return Err(format!("pnpm {} failed", args.join(" ")).into());
        }
        Ok(())
    };

    quent_query_engine_ui_bindings::generate(&bindings_dir)?;
    run_pnpm(&["install", "--frozen-lockfile"])?;
    run_pnpm(&["bindings:format"])?;
    run_pnpm(&["build:embedded"])?;

    Ok(())
}

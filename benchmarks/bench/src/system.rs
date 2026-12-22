// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{
    path::{Path, PathBuf},
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

use serde::Serialize;
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

use crate::BenchResult;

#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ExportStorage {
    RamBacked,
    Unspecified,
}

/// Describes the machine, toolchain, and source state recorded with a run.
///
/// Optional fields are `None` when their values could not be obtained.
#[derive(Serialize)]
pub(crate) struct SystemProperties {
    /// Time of collection, in seconds since the Unix epoch.
    pub(crate) captured_at_unix_seconds: u64,
    /// Operating system for which `quent-bench` was compiled.
    pub(crate) os: &'static str,
    /// Operating system version reported by the host.
    pub(crate) os_version: Option<String>,
    /// Kernel version reported by the host.
    pub(crate) kernel_version: Option<String>,
    /// Architecture for which `quent-bench` was compiled.
    pub(crate) architecture: &'static str,
    /// Brand of the first CPU reported by the host.
    pub(crate) cpu_model: Option<String>,
    /// Number of logical CPUs reported by the host.
    pub(crate) logical_cpu_count: Option<usize>,
    /// Number of physical CPU cores reported by the host.
    pub(crate) physical_core_count: Option<usize>,
    /// Parallelism available to this process, which may reflect resource limits.
    pub(crate) available_cpu_count: Option<usize>,
    /// Total RAM reported by the host, in bytes.
    pub(crate) total_memory_bytes: Option<u64>,
    /// Storage selected for event files, or `None` if no file exporter ran.
    pub(crate) export_storage: Option<ExportStorage>,
    /// Output of `rustc --version` at collection time.
    pub(crate) rustc_version: Option<String>,
    /// Host triple reported by `rustc -vV` at collection time.
    pub(crate) target_triple: Option<String>,
    /// Build profile used for Rust implementation binaries.
    pub(crate) build_profile: Option<&'static str>,
    /// Git commit at `HEAD` in the repository containing `quent-bench`.
    pub(crate) git_commit: Option<String>,
    /// Whether Git reports tracked or untracked changes in that repository.
    pub(crate) git_dirty: Option<bool>,
}

pub(crate) fn properties(export_storage: Option<ExportStorage>) -> BenchResult<SystemProperties> {
    let root = env!("CARGO_MANIFEST_DIR");
    let git_commit = Command::new("git")
        .args(["rev-parse", "HEAD"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .and_then(|output| String::from_utf8(output.stdout).ok())
        .map(|value| value.trim().to_owned());
    let git_dirty = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| !output.stdout.is_empty());
    let system = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::everything())
            .with_memory(MemoryRefreshKind::nothing().with_ram()),
    )
    .ok();

    Ok(SystemProperties {
        captured_at_unix_seconds: SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs(),
        os: std::env::consts::OS,
        os_version: System::long_os_version().ok(),
        kernel_version: System::kernel_version().ok(),
        architecture: std::env::consts::ARCH,
        cpu_model: system
            .as_ref()
            .and_then(|system| system.cpus().first())
            .map(|cpu| cpu.brand().to_owned())
            .filter(|brand| !brand.is_empty()),
        logical_cpu_count: system
            .as_ref()
            .and_then(|system| (!system.cpus().is_empty()).then_some(system.cpus().len())),
        physical_core_count: System::physical_core_count().ok(),
        available_cpu_count: std::thread::available_parallelism().ok().map(usize::from),
        total_memory_bytes: system
            .as_ref()
            .and_then(|system| (system.total_memory() > 0).then_some(system.total_memory())),
        export_storage,
        rustc_version: command_output("rustc", &["--version"]),
        target_triple: command_output("rustc", &["-vV"]).and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("host: "))
                .map(str::to_owned)
        }),
        build_profile: Some("release"),
        git_commit,
        git_dirty,
    })
}

/// Verifies the RAM-backed default and checks that the destination is writable.
pub(crate) fn export_directory(requested: Option<&Path>) -> BenchResult<(PathBuf, ExportStorage)> {
    let (directory, storage) = if let Some(path) = requested {
        (path, ExportStorage::Unspecified)
    } else {
        const DEFAULT: &str = "/dev/shm";
        if !cfg!(target_os = "linux")
            || command_output("findmnt", &["-n", "-o", "FSTYPE", "-T", DEFAULT]).as_deref()
                != Some("tmpfs")
        {
            return Err(
                "cannot verify /dev/shm as tmpfs on this system; specify --export-dir PATH".into(),
            );
        }
        (Path::new(DEFAULT), ExportStorage::RamBacked)
    };
    // Fail before building the implementations if the destination isn't writable.
    tempfile::tempdir_in(directory).map_err(|error| {
        format!("cannot create temporary event directories under {}: {error}. Specify --export-dir PATH", directory.display())
    })?;
    Ok((directory.to_path_buf(), storage))
}

fn command_output(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    Some(String::from_utf8(output.stdout).ok()?.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn explicit_directory_leaves_storage_unspecified() {
        let parent = tempfile::tempdir().unwrap();
        let (directory, storage) = export_directory(Some(parent.path())).unwrap();
        assert_eq!(directory, parent.path());
        assert!(matches!(storage, ExportStorage::Unspecified));
    }
}

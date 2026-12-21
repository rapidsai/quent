// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::{
    fs::File,
    io::{BufRead, BufReader, Read},
    path::Path,
};

use quent_instrumentation::Uuid;

use crate::BenchResult;
use quent_bench_types::frameworks::quent::Exporter;

pub fn verify_output(
    exporter: Exporter,
    export_root: Option<&Path>,
    context_id: Uuid,
    total: u64,
) -> BenchResult<(u64, u64)> {
    let (extension, count_file): (&str, fn(File) -> BenchResult<u64>) = match exporter {
        Exporter::Noop => return Ok((total, 0)),
        Exporter::Ndjson => ("ndjson", count_ndjson_records),
        Exporter::Msgpack => ("msgpack", count_framed_records),
        Exporter::Postcard => ("postcard", count_framed_records),
    };
    let root = export_root.ok_or("filesystem export root is missing")?;
    let (retained, bytes) =
        count_records(&root.join(context_id.to_string()), extension, count_file)?;
    let discarded = total
        .checked_sub(retained)
        .ok_or_else(|| format!("{extension} event count exceeds attempted call count"))?;
    Ok((discarded, bytes))
}

fn count_records(
    root: &Path,
    extension: &str,
    count_file: fn(File) -> BenchResult<u64>,
) -> BenchResult<(u64, u64)> {
    let mut count = 0;
    let mut bytes = 0;
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in std::fs::read_dir(directory)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|value| value == extension) {
                let file = File::open(path)?;
                bytes += file.metadata()?.len();
                count += count_file(file)?;
            }
        }
    }
    Ok((count, bytes))
}

fn count_ndjson_records(file: File) -> BenchResult<u64> {
    let mut reader = BufReader::new(file);
    let mut line = String::new();
    let mut count = 0;
    while reader.read_line(&mut line)? != 0 {
        if !line.ends_with('\n') {
            return Err("truncated NDJSON record".into());
        }
        count += 1;
        line.clear();
    }
    Ok(count)
}

fn count_framed_records(file: File) -> BenchResult<u64> {
    let mut reader = BufReader::new(file);
    let mut count = 0;
    loop {
        let mut length = [0; 4];
        if reader.read(&mut length[..1])? == 0 {
            break;
        }
        reader.read_exact(&mut length[1..])?;
        let length = u32::from_be_bytes(length) as u64;
        if std::io::copy(&mut reader.by_ref().take(length), &mut std::io::sink())? != length {
            return Err("truncated framed record".into());
        }
        count += 1;
    }
    Ok(count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn ndjson_requires_a_newline_after_the_last_record() {
        let mut file = tempfile::NamedTempFile::new().unwrap();
        file.write_all(b"{}\n{}\n").unwrap();
        assert_eq!(count_ndjson_records(file.reopen().unwrap()).unwrap(), 2);

        file.write_all(b"{").unwrap();
        assert!(count_ndjson_records(file.reopen().unwrap()).is_err());
    }
}

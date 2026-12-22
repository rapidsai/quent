// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

use std::num::NonZeroU64;

use quent_bench_rust_common::{latency, throughput};
use quent_bench_types::{
    BenchmarkArgs, Burst, EventShape, Implementation, Language, Latency, Measurement,
    MeasurementArgs, Throughput,
    frameworks::quent::{Channel, Clock, Exporter},
};
use quent_instrumentation::{
    Context, EventModel, ExporterOptions, FileSystemExporterOptions, FileSystemFormat, HandleError,
    InstrumentedEntity, InstrumentedModel, Noop, ObserverBuilder, ObserverProvider,
    build_info::ModelSource,
};

use crate::{Args, BenchResult, CaseResult, models, verify};

fn file_format(exporter: Exporter) -> Option<FileSystemFormat> {
    match exporter {
        Exporter::Noop => None,
        Exporter::Ndjson => Some(FileSystemFormat::Ndjson),
        Exporter::Msgpack => Some(FileSystemFormat::Msgpack),
        Exporter::Postcard => Some(FileSystemFormat::Postcard),
    }
}

pub fn run_case(args: &Args) -> BenchResult<CaseResult> {
    let Args {
        exporter,
        event_shape: shape,
        threads,
        benchmark,
        ..
    } = *args;
    if matches!(benchmark, BenchmarkArgs::Throughput(_)) && exporter == Exporter::Noop {
        return Err("throughput requires a file exporter".into());
    }
    let measurement = match shape {
        EventShape::Empty => {
            run_typed::<models::empty::LatencyEmpty, models::empty::Entity, _, _, _>(
                args,
                |_| (),
                |handle, ()| handle.instr_call(),
            )?
        }
        EventShape::U8 => run_typed::<models::u8::LatencyU8, models::u8::Entity, _, _, _>(
            args,
            |index| index as u8,
            |handle, value| handle.instr_call(value),
        )?,
        EventShape::U64 => run_typed::<models::u64::LatencyU64, models::u64::Entity, _, _, _>(
            args,
            |index| index,
            |handle, value| handle.instr_call(value),
        )?,
        EventShape::ShortString => {
            run_typed::<
                models::short_string::LatencyShortString,
                models::short_string::Entity,
                _,
                _,
                _,
            >(args, short_string, |handle, value| handle.instr_call(value))?
        }
        EventShape::LongString => {
            run_typed::<models::long_string::LatencyLongString, models::long_string::Entity, _, _, _>(
                args,
                long_string,
                |handle, value| handle.instr_call(value),
            )?
        }
        EventShape::All => run_typed::<models::all::LatencyAll, models::all::Entity, _, _, _>(
            args,
            |index| (index as u8, index, short_string(index), long_string(index)),
            |handle, (small, large, short, long)| handle.instr_call(small, large, short, long),
        )?,
    };
    let channel = if cfg!(feature = "channel-per-thread") {
        Channel::PerThread
    } else {
        Channel::Tokio
    };
    let clock = if cfg!(feature = "clock-quanta") {
        Clock::Quanta
    } else {
        Clock::Std
    };
    Ok(CaseResult {
        implementation: Implementation::Quent(channel, clock),
        language: Language::Rust,
        exporter: Some(exporter),
        event_shape: Some(shape),
        threads: threads.get(),
        child_pid: std::process::id(),
        measurement,
    })
}

fn short_string(index: u64) -> String {
    "s".repeat(8 + (index % 9) as usize)
}

fn long_string(index: u64) -> String {
    "l".repeat(128 + (index % 129) as usize)
}

fn run_typed<M, E, P, PrepareFn, EmitFn>(
    args: &Args,
    prepare: PrepareFn,
    emit: EmitFn,
) -> BenchResult<Measurement>
where
    M: EventModel
        + InstrumentedModel
        + ModelSource
        + ObserverBuilder<Noop>
        + ObserverBuilder<ExporterOptions>,
    M::Observers: ObserverProvider<E>,
    E: InstrumentedEntity<Context = Context<M>>,
    E::Handle: Send + 'static,
    P: Send + 'static,
    PrepareFn: Fn(u64) -> P + Copy + Send + 'static,
    EmitFn: Fn(&E::Handle, P) -> Result<(), HandleError> + Copy + Send + 'static,
{
    let Args {
        exporter,
        threads,
        benchmark,
        ..
    } = *args;
    let new_context = || -> BenchResult<_> {
        Ok(match file_format(exporter) {
            Some(format) => {
                let parent = args
                    .export_dir
                    .as_deref()
                    .ok_or("file exporters require --export-dir")?;
                let directory = tempfile::tempdir_in(parent)?;
                let options =
                    FileSystemExporterOptions::new(format, directory.path().to_path_buf());
                (
                    Context::<M>::try_new(ExporterOptions::FileSystem(options))?,
                    Some(directory),
                )
            }
            None => (Context::<M>::try_new(Noop)?, None),
        })
    };
    match benchmark {
        BenchmarkArgs::Latency(batch) => {
            let (context, directory) = new_context()?;
            let root = directory.as_ref().map(|directory| directory.path());
            let context_id = context.id();
            let observer = context.observer::<E>();
            let workload = MeasurementArgs { threads, batch };
            let total = workload
                .total_call_count()
                .ok_or("total call count overflows u64")?;
            let durations =
                latency::measure_threads(workload, || observer.handle(), prepare, emit)?;
            let forwarded = observer.num_events_forwarded_to_exporter();
            drop(observer);
            drop(context);
            if exporter != Exporter::Noop {
                let outstanding = total.saturating_sub(forwarded);
                eprintln!(
                    "Backlog before shutdown: {outstanding} of {total} events ({:.1}%).",
                    100.0 * outstanding as f64 / total as f64
                );
            }
            let (discarded, _) = verify::verify_output(exporter, root, context_id, total)?;
            Ok(Measurement::Latency(Latency::try_new(
                workload,
                durations,
                Some(discarded),
            )?))
        }
        BenchmarkArgs::Throughput(throughput) => {
            let events_per_thread = throughput.events;
            let events = u64::try_from(threads.get())?
                .checked_mul(events_per_thread.get())
                .ok_or("throughput event count overflow")?;
            let mut bursts = Vec::new();
            for index in 0..throughput.bursts.get() {
                let (context, directory) = new_context()?;
                let root = directory.as_ref().map(|directory| directory.path());
                let context_id = context.id();
                let observer = context.observer::<E>();
                let start = throughput::emit_burst(
                    threads,
                    events_per_thread,
                    || observer.handle(),
                    prepare,
                    emit,
                )?;
                drop(observer);
                drop(context);
                let elapsed_ns = NonZeroU64::new(start.elapsed().as_nanos().try_into()?)
                    .ok_or("throughput measurement elapsed time was zero")?;

                let (discarded, bytes) = verify::verify_output(exporter, root, context_id, events)?;
                if discarded != 0 {
                    return Err(format!(
                        "throughput burst {} lost {discarded} of {events} events",
                        index + 1
                    )
                    .into());
                }
                bursts.push(Burst { bytes, elapsed_ns });
            }
            Ok(Measurement::Throughput(Throughput { events, bursts }))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use quent_bench_types::ThroughputArgs;
    use std::num::NonZeroUsize;

    #[test]
    fn throughput_counts_each_burst_for_each_file_exporter() {
        let throughput = ThroughputArgs {
            bursts: NonZeroUsize::new(3).unwrap(),
            events: NonZeroU64::new(17).unwrap(),
        };
        for exporter in [Exporter::Ndjson, Exporter::Msgpack, Exporter::Postcard] {
            let parent = tempfile::tempdir().unwrap();
            let result = run_case(&Args {
                exporter,
                event_shape: EventShape::U64,
                threads: NonZeroUsize::MIN,
                benchmark: BenchmarkArgs::Throughput(throughput),
                export_dir: Some(parent.path().to_path_buf()),
            })
            .unwrap();
            assert!(parent.path().read_dir().unwrap().next().is_none());
            let Measurement::Throughput(output) = result.measurement else {
                panic!("expected throughput")
            };
            assert_eq!(output.events, 17);
            assert_eq!(output.bursts.len(), 3);
            assert!(output.bursts.iter().all(|burst| burst.bytes > 0));
        }
    }
}

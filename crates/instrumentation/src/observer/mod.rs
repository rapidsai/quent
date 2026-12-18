// SPDX-FileCopyrightText: Copyright (c) 2026, NVIDIA CORPORATION & AFFILIATES. All rights reserved.
// SPDX-License-Identifier: Apache-2.0

//! Shared event forwarding state for entity observers.

#[cfg(feature = "channel-per-thread-indexed")]
pub mod indexed;

use crate::context::Runtime;
use quent_events::{Event, EventPayload};
use quent_io::Exporter;
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
#[cfg(feature = "channel-per-thread")]
use std::time::Duration;
#[cfg(not(feature = "channel-per-thread"))]
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::task::JoinHandle;
#[cfg(feature = "channel-per-thread")]
use tokio::time::{MissedTickBehavior, interval};
use tokio_util::sync::CancellationToken;
use tracing::warn;

#[cfg(not(feature = "channel-per-thread"))]
type TransportSender<T> = UnboundedSender<Event<T>>;

#[cfg(all(
    feature = "channel-per-thread",
    not(feature = "channel-per-thread-indexed")
))]
type TransportSender<T> = quent_channel::mpsc::Sender<Event<T>>;

#[cfg(feature = "channel-per-thread-indexed")]
use indexed::Sender as TransportSender;

/// Backs an entity observer with event forwarding and exporter lifecycle management.
///
/// A context creates one instance per entity type and shares it among that
/// entity's observer and handles. Dropping the final shared owner cancels the
/// forwarder and flushes the exporter.
///
/// Hidden because generated `Observer<E>` and `Handle<E>` types expose this
/// lifecycle.
#[doc(hidden)]
pub struct ObserverInner<T: 'static> {
    /// Queues events for export, or discards them for a no-op observer.
    tx: Option<TransportSender<T>>,
    /// Suppresses repeated send errors across all handles.
    disable_error_log: AtomicBool,
    /// Counts events forwarded to the exporter, including failed attempts.
    ///
    /// Absent for a no-op observer.
    forwarded: Option<Arc<AtomicU64>>,
    /// Signals the forwarder to drain queued events and shut down the exporter.
    cancellation_token: CancellationToken,
    /// Joined on drop to wait for export and shutdown.
    ///
    /// Absent for a no-op observer.
    forwarder_handle: Option<JoinHandle<()>>,
    /// Keeps the asynchronous runtime alive until flushing completes.
    ///
    /// Absent for a no-op observer.
    runtime: Option<Arc<Runtime>>,
}

impl<T: 'static> ObserverInner<T> {
    pub(crate) fn num_events_forwarded_to_exporter(&self) -> u64 {
        self.forwarded
            .as_ref()
            .map_or(0, |count| count.load(Ordering::Relaxed))
    }

    /// Construct a no-op pipeline that discards events and holds no runtime
    /// resources whatsoever.
    pub fn noop() -> Self {
        Self {
            tx: None,
            forwarded: None,
            disable_error_log: AtomicBool::new(true),
            cancellation_token: CancellationToken::new(),
            forwarder_handle: None,
            runtime: None,
        }
    }
}

impl<T: Send + 'static> ObserverInner<T> {
    /// Send a pre-built event into this stream.
    pub fn send(&self, event: Event<T>) {
        self.send_with(event, std::convert::identity);
    }

    /// Calls `make_event` once and sends the result unless this observer is a no-op.
    pub fn send_with<P>(&self, payload: P, make_event: impl FnOnce(P) -> Event<T>) {
        if let Some(tx) = &self.tx {
            self.send_active(tx, payload, make_event);
        }
    }

    // Keep register saves and stack setup for channel submission off the no-op path.
    #[inline(never)]
    fn send_active<P>(
        &self,
        tx: &TransportSender<T>,
        payload: P,
        make_event: impl FnOnce(P) -> Event<T>,
    ) {
        let event = make_event(payload);
        let result = tx.send(event);
        if result.is_err() && !self.disable_error_log.swap(true, Ordering::Relaxed) {
            tracing::error!("unable to send event, suppressing further errors");
        }
    }
}

impl<T> Drop for ObserverInner<T> {
    fn drop(&mut self) {
        self.cancellation_token.cancel();

        let (Some(runtime), Some(forwarder_handle)) = (&self.runtime, self.forwarder_handle.take())
        else {
            return;
        };

        // The forwarder drains remaining events and flushes the exporter on
        // cancellation. Joining waits for that to finish. `block_on` blocks here
        // whether dropped off a runtime or on a multi-threaded worker.
        if let Err(e) = runtime.block_on(forwarder_handle) {
            warn!("forwarder task failed: {e}");
        }
    }
}

/// Spawn the forwarder task for `exporter` on `runtime` and wrap it in an
/// [`ObserverInner`].
///
/// The task drains and flushes the exporter on cancellation.
pub(crate) fn spawn_forwarder<T>(
    runtime: &Arc<Runtime>,
    mut exporter: Box<dyn Exporter<T>>,
    #[cfg(feature = "channel-per-thread-indexed")] index: indexed::Index<T>,
) -> ObserverInner<T>
where
    T: Send + EventPayload + 'static,
{
    #[cfg(feature = "channel-per-thread")]
    let ticker = {
        let _guard = runtime.handle().enter();
        interval(Duration::from_millis(1))
    };
    let cancellation_token = CancellationToken::new();
    let cloned_token = cancellation_token.clone();
    #[cfg(not(feature = "channel-per-thread"))]
    let (events_sender, mut events_receiver) = unbounded_channel();
    #[cfg(feature = "channel-per-thread")]
    let (events_sender, mut events_receiver) = quent_channel::mpsc::unbounded_channel();

    #[cfg(feature = "channel-per-thread-indexed")]
    let events_sender = indexed::Sender {
        tx: events_sender,
        index,
    };

    // Each active observer has one forwarder task, so it can publish its
    // local count with a store instead of an atomic read-modify-write.
    let forwarded = Arc::new(AtomicU64::new(0));
    let progress = Arc::clone(&forwarded);
    let forwarder_handle = runtime.handle().spawn(async move {
        #[cfg(not(feature = "channel-per-thread"))]
        forward_tokio(
            &mut events_receiver,
            &mut exporter,
            &progress,
            &cloned_token,
        )
        .await;
        #[cfg(feature = "channel-per-thread")]
        forward_spsc(
            &mut events_receiver,
            &mut exporter,
            &progress,
            &cloned_token,
            ticker,
        )
        .await;
        // Tear down once, however the loop exited.
        if let Err(e) = exporter.shutdown().await {
            warn!("failed to shut down exporter: {e}");
        }
    });

    ObserverInner {
        tx: Some(events_sender),
        forwarded: Some(forwarded),
        disable_error_log: AtomicBool::new(false),
        cancellation_token,
        forwarder_handle: Some(forwarder_handle),
        runtime: Some(Arc::clone(runtime)),
    }
}

async fn export_buffer<T: Send + 'static>(
    exporter: &mut Box<dyn Exporter<T>>,
    buffer: &mut Vec<Event<T>>,
) {
    if let Err(e) = exporter.drain_events(buffer).await {
        warn!("unable to export events: {e}");
    }
    debug_assert!(
        buffer.is_empty(),
        "drain_events must leave the buffer empty"
    );
}

#[cfg(not(feature = "channel-per-thread"))]
async fn forward_tokio<T: Send + 'static>(
    receiver: &mut UnboundedReceiver<Event<T>>,
    exporter: &mut Box<dyn Exporter<T>>,
    forwarded: &AtomicU64,
    cancellation: &CancellationToken,
) {
    let mut buffer = Vec::new();
    let mut total = 0u64;
    loop {
        let limit = exporter.batch_size_hint().get();
        buffer.reserve(limit);
        tokio::select! {
            // Cancellation leaves `buffer` untouched; the shutdown branch
            // drains it.
            n = receiver.recv_many(&mut buffer, limit) => {
                if n == 0 {
                    break;
                }
                total += buffer.len() as u64;
                export_buffer(exporter, &mut buffer).await;
                forwarded.store(total, Ordering::Relaxed);
            },
            () = cancellation.cancelled() => {
                receiver.close();
                loop {
                    let limit = exporter.batch_size_hint().get();
                    buffer.reserve(limit);
                    if receiver.recv_many(&mut buffer, limit).await == 0 {
                        break;
                    }
                    total += buffer.len() as u64;
                    export_buffer(exporter, &mut buffer).await;
                    forwarded.store(total, Ordering::Relaxed);
                }
                break;
            },
        }
    }
}

#[cfg(feature = "channel-per-thread")]
async fn forward_spsc<T: Send + 'static>(
    receiver: &mut quent_channel::mpsc::Receiver<Event<T>>,
    exporter: &mut Box<dyn Exporter<T>>,
    forwarded: &AtomicU64,
    cancellation: &CancellationToken,
    mut ticker: tokio::time::Interval,
) {
    let mut buffer = Vec::new();
    let mut total = 0u64;
    // Idle polling leaves the producer's ordinary push path free of wake-ups.
    // TODO(johanpel): Consider adaptive polling to reduce idle wakeups, trading
    // off event delivery delay.
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);
    loop {
        if cancellation.is_cancelled() {
            break;
        }
        let limit = exporter.batch_size_hint();
        buffer.reserve(limit.get());
        if receiver.drain_into(&mut buffer, limit) != 0 {
            total += buffer.len() as u64;
            export_buffer(exporter, &mut buffer).await;
            forwarded.store(total, Ordering::Relaxed);
            tokio::task::yield_now().await;
            continue;
        }
        tokio::select! {
            () = cancellation.cancelled() => break,
            _ = ticker.tick() => {},
        }
    }

    // Closure fixes each queue's drain budget so concurrent sends cannot keep
    // shutdown draining indefinitely.
    receiver.close();
    loop {
        let limit = exporter.batch_size_hint();
        buffer.reserve(limit.get());
        if receiver.drain_into(&mut buffer, limit) == 0 {
            break;
        }
        total += buffer.len() as u64;
        export_buffer(exporter, &mut buffer).await;
        forwarded.store(total, Ordering::Relaxed);
        tokio::task::yield_now().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    use quent_io::{ExporterProvider, ExporterResult};
    use quent_time::TimeUnixNanoSec;
    use uuid::Uuid;

    struct TestEvent;
    impl EventPayload for TestEvent {
        const NAME: &'static str = "TestEvent";
    }

    #[test]
    fn noop_observer_holds_no_sender_and_discards_events() {
        let observer = ObserverInner::<TestEvent>::noop();
        assert!(observer.tx.is_none());
        observer.send_with(TestEvent, |_| panic!("no-op observer constructed an event"));
        assert_eq!(observer.num_events_forwarded_to_exporter(), 0);
    }

    struct SequenceEvent(usize);

    impl EventPayload for SequenceEvent {
        const NAME: &'static str = "SequenceEvent";
    }

    #[derive(Default)]
    struct Recording {
        values: Vec<usize>,
        counts_at_shutdown: Vec<usize>,
        fail_push: Option<std::sync::mpsc::Sender<tokio::sync::oneshot::Sender<()>>>,
        pause_until_shutdown: Option<(std::sync::mpsc::Sender<()>, CancellationToken)>,
    }

    struct RecordingProvider(Arc<Mutex<Recording>>);

    struct RecordingExporter(Arc<Mutex<Recording>>);

    #[async_trait::async_trait]
    impl ExporterProvider<SequenceEvent> for RecordingProvider {
        async fn create_exporter(
            &self,
            _context_id: Uuid,
        ) -> ExporterResult<Box<dyn Exporter<SequenceEvent>>> {
            Ok(Box::new(RecordingExporter(Arc::clone(&self.0))))
        }
    }

    #[async_trait::async_trait]
    impl Exporter<SequenceEvent> for RecordingExporter {
        async fn push(&mut self, event: Event<SequenceEvent>) -> ExporterResult<()> {
            let fail_push = self.0.lock().unwrap().fail_push.clone();
            if let Some(started) = fail_push {
                let (resume, wait) = tokio::sync::oneshot::channel();
                let _ = started.send(resume);
                let _ = wait.await;
                return Err(std::io::Error::other("push failed").into());
            }
            let pause = self.0.lock().unwrap().pause_until_shutdown.take();
            if let Some((started, shutdown)) = pause {
                let _ = started.send(());
                shutdown.cancelled().await;
            }
            self.0.lock().unwrap().values.push(event.data.0);
            Ok(())
        }

        async fn shutdown(self: Box<Self>) -> ExporterResult<()> {
            tokio::task::yield_now().await;
            let mut recording = self.0.lock().unwrap();
            let count = recording.values.len();
            recording.counts_at_shutdown.push(count);
            Ok(())
        }
    }

    struct TimestampRecordingProvider(Arc<Mutex<Vec<TimeUnixNanoSec>>>);

    struct TimestampRecordingExporter(Arc<Mutex<Vec<TimeUnixNanoSec>>>);

    #[async_trait::async_trait]
    impl ExporterProvider<TestEvent> for TimestampRecordingProvider {
        async fn create_exporter(
            &self,
            _context_id: Uuid,
        ) -> ExporterResult<Box<dyn Exporter<TestEvent>>> {
            Ok(Box::new(TimestampRecordingExporter(Arc::clone(&self.0))))
        }
    }

    #[async_trait::async_trait]
    impl Exporter<TestEvent> for TimestampRecordingExporter {
        async fn push(&mut self, event: Event<TestEvent>) -> ExporterResult<()> {
            self.0.lock().unwrap().push(event.timestamp);
            Ok(())
        }

        async fn shutdown(self: Box<Self>) -> ExporterResult<()> {
            Ok(())
        }
    }

    #[test]
    fn send_with_preserves_caller_supplied_timestamp() {
        let recorded = Arc::new(Mutex::new(Vec::new()));
        let provider = TimestampRecordingProvider(Arc::clone(&recorded));
        let context = crate::ContextInner::try_new(Uuid::now_v7()).unwrap();
        let observer = context
            .block_on(crate::entity_observer!(TestEvent, context, &provider))
            .unwrap();

        observer.send_with(TestEvent, |event| {
            Event::new(Uuid::now_v7(), 123_456_789, event)
        });
        drop(observer);

        assert_eq!(*recorded.lock().unwrap(), vec![123_456_789]);
    }

    /// Checks that immediately completing exports let another task run before
    /// normal or shutdown draining finishes.
    #[cfg(feature = "channel-per-thread")]
    #[test]
    fn per_thread_forwarder_yields_between_batches() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        for shutting_down in [false, true] {
            runtime.block_on(async {
                const EVENTS: usize = 1_024;
                let (sender, mut receiver) = quent_channel::mpsc::unbounded_channel();
                for sequence in 0..EVENTS {
                    assert!(
                        sender
                            .send(Event::new_now(Uuid::nil(), SequenceEvent(sequence)))
                            .is_ok()
                    );
                }
                let recorded = Arc::new(Mutex::new(Recording::default()));
                let mut exporter: Box<dyn Exporter<SequenceEvent>> =
                    Box::new(RecordingExporter(Arc::clone(&recorded)));
                let cancellation = CancellationToken::new();
                if shutting_down {
                    cancellation.cancel();
                }
                let competing_task = tokio::spawn({
                    let recorded = Arc::clone(&recorded);
                    let cancellation = cancellation.clone();
                    async move {
                        let exported = recorded.lock().unwrap().values.len();
                        cancellation.cancel();
                        exported
                    }
                });
                forward_spsc(
                    &mut receiver,
                    &mut exporter,
                    &AtomicU64::new(0),
                    &cancellation,
                    interval(Duration::from_millis(1)),
                )
                .await;
                let observed = competing_task.await.unwrap();
                assert!(
                    observed > 0 && observed < EVENTS,
                    "other task ran after {observed} events"
                );
                assert_eq!(
                    recorded.lock().unwrap().values,
                    (0..EVENTS).collect::<Vec<_>>()
                );
            });
        }
    }

    #[test]
    fn forwarded_count_includes_failed_pushes_only_after_the_batch_returns() {
        let recorded = Arc::new(Mutex::new(Recording::default()));
        let provider = RecordingProvider(Arc::clone(&recorded));
        let context = crate::ContextInner::try_new(Uuid::now_v7()).unwrap();
        let observer = context
            .block_on(async { context.observer::<SequenceEvent>(&provider).await })
            .unwrap();
        let (started, pushes) = std::sync::mpsc::channel();
        recorded.lock().unwrap().fail_push = Some(started);
        let next_push = || {
            pushes
                .recv_timeout(std::time::Duration::from_secs(5))
                .unwrap()
        };
        let send = |n| observer.send(Event::new_now(Uuid::nil(), SequenceEvent(n)));

        // Hold the first push so the next two events enter the same batch.
        send(0);
        let first = next_push();
        send(1);
        send(2);
        first.send(()).unwrap();
        next_push().send(()).unwrap();
        let third = next_push();
        assert_eq!(observer.num_events_forwarded_to_exporter(), 1);

        // Entering another batch proves the previous one has returned.
        send(3);
        third.send(()).unwrap();
        let fourth = next_push();
        assert_eq!(observer.num_events_forwarded_to_exporter(), 3);
        fourth.send(()).unwrap();
    }

    #[test]
    fn final_owner_drop_drains_events_queued_behind_a_blocked_export() {
        const EVENTS: usize = 1_000;
        let recorded = Arc::new(Mutex::new(Recording::default()));
        let provider = RecordingProvider(Arc::clone(&recorded));
        let context = crate::ContextInner::try_new(Uuid::now_v7()).unwrap();
        let observer = context
            .block_on(crate::entity_observer!(SequenceEvent, context, &provider))
            .unwrap();

        // Wait for the first export so the forwarder cannot prefetch the remaining
        // events into its batch before dropping the observer signals shutdown.
        let (started, ready) = std::sync::mpsc::channel();
        recorded.lock().unwrap().pause_until_shutdown =
            Some((started, observer.cancellation_token.clone()));
        observer.send(Event::new_now(Uuid::nil(), SequenceEvent(0)));
        ready
            .recv_timeout(std::time::Duration::from_secs(5))
            .unwrap();
        assert_eq!(observer.num_events_forwarded_to_exporter(), 0);
        let forwarded = Arc::clone(observer.forwarded.as_ref().unwrap());
        for index in 1..EVENTS {
            observer.send(Event::new_now(Uuid::nil(), SequenceEvent(index)));
        }
        drop(observer);

        assert_eq!(forwarded.load(Ordering::Relaxed), EVENTS as u64);
        let recording = recorded.lock().unwrap();
        assert_eq!(recording.counts_at_shutdown, [EVENTS]);
        assert_eq!(recording.values, (0..EVENTS).collect::<Vec<_>>());
    }

    #[test]
    fn final_owner_drop_drains_all_events_then_finishes_shutdown_once() {
        const THREADS: usize = 4;
        const PER_THREAD: usize = 1_000;

        let recorded = Arc::new(Mutex::new(Recording::default()));
        let provider = RecordingProvider(Arc::clone(&recorded));
        let context = crate::ContextInner::try_new(Uuid::now_v7()).unwrap();
        let observer = context
            .block_on(crate::entity_observer!(SequenceEvent, context, &provider))
            .unwrap();
        let sender = observer.tx.as_ref().unwrap();
        #[cfg(feature = "channel-per-thread-indexed")]
        let sender = &sender.tx;
        let sender = sender.clone();
        std::thread::scope(|scope| {
            let observer = &observer;
            for thread in 0..THREADS {
                scope.spawn(move || {
                    for index in 0..PER_THREAD {
                        observer.send(Event::new_now(
                            Uuid::nil(),
                            SequenceEvent(thread * PER_THREAD + index),
                        ));
                    }
                });
            }
        });
        assert!(recorded.lock().unwrap().counts_at_shutdown.is_empty());
        drop(observer);

        {
            let mut recording = recorded.lock().unwrap();
            assert_eq!(recording.counts_at_shutdown, [THREADS * PER_THREAD]);
            recording.values.sort_unstable();
            assert_eq!(
                recording.values,
                (0..THREADS * PER_THREAD).collect::<Vec<_>>()
            );
        }
        let _ = sender.send(Event::new_now(Uuid::nil(), SequenceEvent(usize::MAX)));
        assert_eq!(recorded.lock().unwrap().values.len(), THREADS * PER_THREAD);
    }
}

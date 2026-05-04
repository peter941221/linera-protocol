// Copyright (c) Zefchain Labs, Inc.
// SPDX-License-Identifier: Apache-2.0

//! Loom pilots for the dual-channel service-runtime topology used by
//! `ServiceRuntimeActor::spawn`.
//!
//! These tests reuse the same topology builder as the production path, but
//! instantiate it with loom channels so the ordering rules can be explored
//! exhaustively without rewriting the production actor around generic channel
//! traits.

use loom::{
    model::Builder,
    sync::{
        atomic::{AtomicUsize, Ordering},
        mpsc, Arc,
    },
    thread,
};

use super::handle::build_service_runtime_channels;

fn check_model(f: impl Fn() + Sync + Send + 'static) {
    let mut builder = Builder::new();
    builder.max_branches = 32;
    builder.max_permutations = Some(1024);
    builder.preemption_bound = Some(2);
    builder.check(f);
}

#[test]
fn loom_service_runtime_query_drains_execution_requests_before_completion() {
    check_model(|| {
        let topology = build_service_runtime_channels(
            || mpsc::channel::<()>(),
            || mpsc::channel::<(mpsc::Sender<()>, mpsc::Sender<()>)>(),
        );
        let observed_execution_requests = Arc::new(AtomicUsize::new(0));
        let completed_queries = Arc::new(AtomicUsize::new(0));

        let runtime_completion_counter = Arc::clone(&completed_queries);
        let runtime = thread::spawn(move || {
            let (execution_ack_sender, outcome_sender) = topology
                .runtime_request_receiver
                .recv()
                .expect("runtime should receive exactly one query request");

            topology
                .execution_state_sender
                .send(())
                .expect("runtime should be able to emit an execution request");
            execution_ack_sender
                .send(())
                .expect("runtime should acknowledge that the execution request was emitted");
            outcome_sender
                .send(())
                .expect("runtime should complete the query");

            runtime_completion_counter.fetch_add(1, Ordering::SeqCst);
        });

        let caller_execution_counter = Arc::clone(&observed_execution_requests);
        let caller = thread::spawn(move || {
            let (execution_ack_sender, execution_ack_receiver) = mpsc::channel();
            let (outcome_sender, outcome_receiver) = mpsc::channel();

            topology
                .runtime_request_sender
                .send((execution_ack_sender, outcome_sender))
                .expect("caller should be able to enqueue a query");

            topology
                .incoming_execution_requests
                .recv()
                .expect("caller should observe the execution request before returning");
            caller_execution_counter.fetch_add(1, Ordering::SeqCst);

            execution_ack_receiver
                .recv()
                .expect("caller should observe the runtime ack");
            outcome_receiver
                .recv()
                .expect("caller should receive the query outcome");
        });

        caller.join().unwrap();
        runtime.join().unwrap();

        assert_eq!(observed_execution_requests.load(Ordering::SeqCst), 1);
        assert_eq!(completed_queries.load(Ordering::SeqCst), 1);
    });
}

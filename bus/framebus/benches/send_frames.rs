#![allow(clippy::type_complexity)]

mod general;

use std::time::Duration;

use criterion::{Criterion, criterion_group, criterion_main};

mod single {
    use criterion::{BatchSize, Criterion};
    use framebus::define_bus;
    use framebus_core::UntypedFrame;

    use crate::general::init_bus_custom;

    define_bus! {
        max_frames: 1024,
        max_protocols: 64,
        max_subscribers: 32,
    }

    fn send_single(_indices: &[u8], out: &mut OutBuf) {
        assert!(out.send_many_iter_exact(std::iter::once(UntypedFrame {
            destination: 2,
            protocol: 1,
            sender: 0,
            kind: 0,
            payload: [0; 28],
        })));
    }

    pub fn send_single_frame(c: &mut Criterion) {
        c.bench_function("send_single_frame", |b| {
            b.iter_batched_ref(
                || {
                    init_bus_custom::<_, MAX_FRAMES, MAX_PROTOCOLS, MAX_SUBSCRIBERS>(
                        vec![2],
                        send_single,
                        1,
                    )
                    .unwrap()
                },
                |bus| {
                    bus.tick();
                    bus.tick();
                },
                BatchSize::PerIteration,
            );
        });
    }
}

mod multiple {
    use criterion::{BatchSize, Criterion};
    use framebus::define_bus;
    use framebus_core::UntypedFrame;

    use crate::general::init_bus_custom;

    define_bus! {
        max_frames: 1024,
        max_protocols: 64,
        max_subscribers: 32,
    }

    fn send_multiple(indices: &[u8], out: &mut OutBuf) {
        let total_count: usize = indices.iter().map(|&d| d as usize).sum();
        let iter = indices.iter().flat_map(|&destination| {
            let msg = UntypedFrame {
                payload: [0; 28],
                kind: 0,
                protocol: 1,
                sender: 0,
                destination,
            };
            std::iter::repeat_n(msg, destination as usize)
        });

        assert!(
            out.send_many_iter_with_count(iter, total_count),
            "Available capacity: {MAX_FRAMES}",
        );
    }

    pub fn send_multiple_ordered(c: &mut Criterion) {
        c.bench_function("send_multiple_ordered", |b| {
            b.iter_batched_ref(
                || {
                    init_bus_custom::<_, MAX_FRAMES, MAX_PROTOCOLS, MAX_SUBSCRIBERS>(
                        vec![2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17],
                        send_multiple,
                        16,
                    )
                    .unwrap()
                },
                |bus| {
                    bus.tick();
                    bus.tick();
                },
                BatchSize::PerIteration,
            );
        });
    }
}

mod _4k {
    use criterion::{BatchSize, Criterion};
    use framebus::define_bus;
    use framebus_core::UntypedFrame;

    use crate::general::init_bus_custom;

    define_bus! {
        max_frames: 16000,
        max_protocols: 128,
        max_subscribers: 32,
    }

    fn send_single_4k_sender(_indices: &[u8], out: &mut OutBuf) {
        let iter = std::iter::repeat_n(
            UntypedFrame {
                payload: [0; 28],
                kind: 0,
                protocol: 1,
                sender: 0,
                destination: 2,
            },
            4096,
        );

        assert!(out.send_many_iter_exact(iter));
    }

    pub fn send_single_4k(c: &mut Criterion) {
        c.bench_function("send_single_4k", |b| {
            b.iter_batched_ref(
                || {
                    init_bus_custom::<_, MAX_FRAMES, MAX_PROTOCOLS, MAX_SUBSCRIBERS>(
                        vec![2],
                        send_single_4k_sender,
                        1,
                    )
                    .unwrap()
                },
                |bus| {
                    bus.tick();
                    bus.tick();
                },
                BatchSize::PerIteration,
            );
        });
    }
}

mod _65k {
    use criterion::{BatchSize, Criterion};
    use framebus::define_bus;
    use framebus_core::UntypedFrame;

    use crate::general::init_bus_custom;

    define_bus! {
        max_frames: 65535,
        max_protocols: 128,
        max_subscribers: 32,
    }

    fn send_mutlitple_65k_sender(indices: &[u8], out: &mut OutBuf) {
        let total_count = indices.len() * 4095;
        let iter = indices.iter().flat_map(|&destination| {
            let msg = UntypedFrame {
                payload: [0; 28],
                kind: 0,
                protocol: 1,
                sender: 0,
                destination,
            };
            std::iter::repeat_n(msg, 4095)
        });

        assert!(out.send_many_iter_with_count(iter, total_count));
    }

    pub fn send_multiple_65k(c: &mut Criterion) {
        c.bench_function("send_multiple_65k", |b| {
            b.iter_batched_ref(
                || {
                    init_bus_custom::<_, MAX_FRAMES, MAX_PROTOCOLS, MAX_SUBSCRIBERS>(
                        vec![2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17],
                        send_mutlitple_65k_sender,
                        16,
                    )
                    .unwrap()
                },
                |bus| {
                    bus.tick();
                    bus.tick();
                },
                BatchSize::PerIteration,
            );
        });
    }
}

criterion_group! {
    name = benches;
    config = custom_criterion();
    targets =
        single::send_single_frame,
        multiple::send_multiple_ordered,
        _4k::send_single_4k,
        _65k::send_multiple_65k,
}
criterion_main!(benches);

fn custom_criterion() -> Criterion {
    Criterion::default()
        .warm_up_time(Duration::from_secs(4))
        .measurement_time(Duration::from_secs(8))
        .noise_threshold(0.05)
}

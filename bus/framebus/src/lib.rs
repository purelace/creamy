#![cfg_attr(coverage_nightly, feature(coverage_attribute))]
#![no_std]
#![deny(warnings)]
#![deny(clippy::all)]
#![deny(clippy::todo)]
#![deny(clippy::pedantic)]
#![deny(clippy::panic)]
#![deny(clippy::unwrap_used)]
#![deny(clippy::expect_used)]
#![deny(clippy::unreachable)]
#![allow(clippy::needless_pass_by_value)]
#![allow(clippy::inline_always)]
#![allow(clippy::cast_ptr_alignment)]

extern crate alloc;

mod bus;
mod cpu;
mod error;
pub mod key;
pub mod permissions;
mod sys;

pub mod core {
    pub use framebus_core::*;
}

pub use bus::{AllocatedId, FrameBus};
pub use error::BusError;

#[macro_export]
macro_rules! define_bus {
    (
        max_frames: $mf: expr,
        max_protocols: $mp: expr,
        max_subscribers: $ms: expr,
    ) => {
        extern crate alloc;
        pub const MAX_FRAMES: usize = $mf;
        pub const MAX_PROTOCOLS: usize = $mp;
        pub const MAX_SUBSCRIBERS: usize = $ms;
        pub type IncBuf = $crate::core::buffer::IncBuf<$mf>;
        pub type OutBuf = $crate::core::buffer::OutBuf<$mf>;
        pub type FrameBus<S = alloc::boxed::Box<dyn $crate::core::Subscriber>> =
            $crate::FrameBus<$mf, $mp, $ms, S>;
    };
}

/*
 TODO: Проблема диапазона
 TODO: Обрабатывать возможное переполнение
*/

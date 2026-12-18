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
        max_messages: $mm: expr,
        max_protocols: $mg: expr,
        max_subscribers: $ms: expr,
    ) => {
        extern crate alloc;
        pub const MAX_MESSAGES: usize = $mm;
        pub const MAX_PROTOCOLS: usize = $mg;
        pub const MAX_SUBSCRIBERS: usize = $ms;
        pub type IncBuf = $crate::core::buffer::IncBuf<$mm>;
        pub type OutBuf = $crate::core::buffer::OutBuf<$mm>;
        pub type FrameBus<S = alloc::boxed::Box<dyn $crate::core::Subscriber>> =
            $crate::FrameBus<$mm, $mg, $ms, S>;
    };
}

/*
 TODO: Проблема диапазона
 TODO: Обрабатывать возможное переполнение
*/

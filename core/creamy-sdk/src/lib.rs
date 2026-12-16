#![cfg_attr(coverage_nightly, feature(coverage_attribute))]
#![no_std]
#![allow(clippy::inline_always)]

#[cfg(not(any(target_pointer_width = "32", target_pointer_width = "64")))]
compile_error!("creamy-sdk supports only 32-bit and 64-bit targets");

include!(concat!(env!("OUT_DIR"), "/system.rs"));

extern crate alloc;
pub mod api;
pub mod message;
mod sender;
pub mod state;
pub mod stream;
mod table;

pub mod binary {
    pub use creamy_binary::*;
}

pub use framebus_core::{ProtocolId, SubscriberId};
pub mod defines {
    pub use framebus_core::defines::*;
}

pub mod system {
    pub use crate::generated::system::*;
}

pub use framebus_core::impl_typed_message;
pub use sender::Sender;

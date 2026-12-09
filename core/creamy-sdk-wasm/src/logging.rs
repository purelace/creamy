use alloc::string::ToString;
use core::fmt::Arguments;

use cbus_core::SubscriberId;
use creamy_sdk::{
    stream::{Array, StreamId},
    system::{LogType, log::Log},
};

use crate::get_outgoing;

const SYSTEM: SubscriberId = SubscriberId::new_u8(1).unwrap();
const ZERO: StreamId = StreamId::try_new(0).unwrap();

static mut ID_GENERATOR: StreamId = StreamId::try_new(0).unwrap();

// TODO: fix allocations
#[doc(hidden)]
pub fn send_log(string: Arguments, log_type: LogType) {
    let current = unsafe {
        let current = ID_GENERATOR;
        ID_GENERATOR = StreamId::try_new(current.value() + 1).unwrap_or(ZERO);
        current
    };

    let mut stream = creamy_sdk::stream::StreamWriter::<Log>::new(get_outgoing(), SYSTEM, current);
    let result = if let Some(string) = string.as_str() {
        Array::try_from(string.as_bytes())
    } else {
        Array::try_from(string.to_string().as_bytes())
    };

    // Unreachable in wasm32 (>4 GiB limit);
    if let Ok(data) = result {
        // We ignore any result because if the overflow handler is set to
        // - Panic:  'sender.send' panics internally.
        // - Cache:  the message is queued and delivered later.
        // - Ignore: dropping logs on overflow is the explicitly requested behavior.
        let _ = stream.send(&Log::new(log_type, data));
    }
}

#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {
        $crate::logging::send_log(
            format_args!($($arg)*),
            $crate::sdk::system::LogType::Debug
        )
    };
}

#[macro_export]
macro_rules! info {
    ($($arg:tt)*) => {
        $crate::logging::send_log(
            format_args!($($arg)*),
            $crate::sdk::system::LogType::Info
        )
    };
}

#[macro_export]
macro_rules! warn {
    ($($arg:tt)*) => {
        $crate::logging::send_log(
            format_args!($($arg)*),
            $crate::sdk::system::LogType::Warning
        )
    };
}

#[macro_export]
macro_rules! error {
    ($($arg:tt)*) => {
        $crate::logging::send_log(
            format_args!($($arg)*),
            $crate::sdk::system::LogType::Error
        )
    };
}

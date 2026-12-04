use alloc::string::ToString;
use core::fmt::Arguments;

use cbus_core::SubscriberId;
use creamy_sdk::{
    stream::{Array, StreamId},
    system::{LogType, log::Log},
};

use crate::get_outgoing;

const SYSTEM: SubscriberId = SubscriberId::new_u8(1).unwrap();
const ID: StreamId = StreamId::try_new(0).unwrap();

pub fn send_log(string: Arguments, log_type: LogType) {
    // TODO: fix allocations
    // TODO: implement dynamic stream id
    let mut stream = creamy_sdk::stream::StreamWriter::<Log>::new(get_outgoing(), SYSTEM, ID);
    let result = if let Some(string) = string.as_str() {
        Array::try_from(string.as_bytes())
    } else {
        Array::try_from(string.to_string().as_bytes())
    };

    match result {
        Ok(data) => {
            stream.send(&Log::new(log_type, data)).unwrap();
        }
        Err(_) => todo!(),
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

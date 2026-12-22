use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusError {
    #[error("Subscriber pool is full. Max number of subscribers: {max}")]
    SubscriberPoolExhausted { max: u8 },
    #[error("Protocol pool is full. Max number of protocols: {max}")]
    ProtocolPoolExhausted { max: u8 },
}

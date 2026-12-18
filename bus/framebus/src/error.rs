use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BusError {
    #[error("Cannot allocate buffer. Pool is full. Possible count of subscribers: {max}")]
    PoolExhausted { max: u8 },
}

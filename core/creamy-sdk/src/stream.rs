mod message;
mod reader;
mod writer;

use core::fmt::Display;

use cbus_core::{ProtocolId, SubscriberId};
use creamy_binary::BinaryWriter;
pub use reader::{ReaderError, StreamPool, StreamReader};
pub use writer::StreamWriter;

pub const MAX_STREAM_PAYLOAD: usize = 27;
pub const STREAM_TYPE_MASK: u8 = 0b_1000_0000;
pub const STREAM_ID_MASK: u8 = 0b_0111_1111;

#[derive(Clone, Copy)]
pub struct Array(u32);
impl Array {
    #[must_use]
    pub const fn count(self) -> u32 {
        self.0
    }
}

pub trait StreamLightweightContent: Sized {
    /// Creates a reference to `Self` by casting a raw byte slice to the target type.
    ///
    /// # Safety
    ///
    /// This method **is not intended for manual invocation** by end-users. Safety is
    /// guaranteed exclusively for code generated automatically.
    unsafe fn new(data: &mut [u8]) -> &Self;
}

pub trait StreamMessage: BinaryWriter {
    const PROTOCOL: ProtocolId;
    const KIND: u8;

    type Lightweight: StreamLightweightContent;
    fn additional_data(&self) -> u32;
}

#[repr(C, packed)]
pub struct StreamInformation {
    additional_size: u32,
    _padding: [u8; 23],
}

impl StreamInformation {
    #[must_use]
    pub const fn new(additional_size: u32) -> Self {
        Self {
            additional_size,
            _padding: [0; 23],
        }
    }

    #[must_use]
    pub const fn additional_size(&self) -> u32 {
        self.additional_size
    }
}

#[repr(u8)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StreamType {
    Information = 0,
    Chunk = 1,
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamId(u8);
impl StreamId {
    const MAX_VALUES: u8 = 128;

    #[must_use]
    pub const fn new(id: u8) -> Self {
        assert!(id <= Self::MAX_VALUES);
        Self(id)
    }

    #[must_use]
    pub const fn new_trim(id: u8) -> Self {
        Self(id & STREAM_ID_MASK)
    }

    #[must_use]
    pub const fn safe_new(id: u8) -> Option<Self> {
        if id > Self::MAX_VALUES {
            return None;
        }

        Some(Self(id))
    }

    #[must_use]
    pub const fn value(&self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn is_broken(&self) -> bool {
        self.0 > Self::MAX_VALUES
    }
}

impl Display for StreamId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(f, "{}", self.value())
    }
}

/*
#[derive(Error, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamReaderError {
    #[error("stream {stream_id} timed out while waiting for {expected:?} chunk")]
    Timeout {
        stream_id: StreamId,
        expected: StreamType,
    },

    #[error("stream {stream_id} expected {expected:?} chunk, got {got:?}")]
    UnexpectedDiscriminant {
        stream_id: StreamId,
        expected: StreamType,
        got: StreamType,
    },

    #[error("stream {stream_id} is already closed")]
    StreamAlreadyClosed { stream_id: StreamId },
}
*/
#[derive(Debug, Clone, Copy)]
pub struct Header {
    pub dst: SubscriberId,
    pub protocol: ProtocolId,
    pub src: SubscriberId,
    pub kind: u8,
}

mod array;
mod message;
mod pool;
mod reader;
mod writer;

use alloc::vec::Vec;
use core::fmt::Display;

pub use array::Array;
use cbus_core::{ProtocolId, SubscriberId};
use creamy_binary::{BinaryReader, BinaryWriter};
pub use pool::StreamPool;
pub use reader::ReaderError;
pub use writer::StreamWriter;

pub const MAX_STREAM_PAYLOAD: usize = 27;

pub trait StreamMessage: BinaryWriter + BinaryReader {
    const PROTOCOL: ProtocolId;
    const KIND: u8;

    /// Calculates the size of messsage in `bytes`.
    ///
    /// Returns `None` if `size > u32`
    fn size_in_bytes(&self) -> Option<u32>;
}

#[repr(u8)]
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChunkType {
    Handshake = 0,
    Chunk = 1,
    KeepAlive = 2,
    Close = 3,
    Broken = 4,
}

impl ChunkType {
    #[must_use]
    pub const fn from_byte(value: u8) -> Self {
        match value {
            0 => Self::Handshake,
            1 => Self::Chunk,
            2 => Self::KeepAlive,
            3 => Self::Close,
            _ => Self::Broken,
        }
    }

    #[must_use]
    pub const fn to_byte(self) -> u8 {
        match self {
            ChunkType::Handshake => 0,
            ChunkType::Chunk => 1,
            ChunkType::KeepAlive => 2,
            ChunkType::Close => 3,
            ChunkType::Broken => 4,
        }
    }
}

#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StreamId(u8);
impl StreamId {
    const MAX_VALUES: u8 = 128;

    #[must_use]
    pub const fn try_new(id: u8) -> Option<Self> {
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

#[derive(Debug, Clone, Copy)]
pub struct Header {
    pub dst: SubscriberId,
    pub protocol: ProtocolId,
    pub src: SubscriberId,
    pub kind: u8,
}

// TODO: compile time map
#[derive(Default)]
pub struct StreamIdPool {
    inner: Vec<(u16, u8)>,
}

impl StreamIdPool {
    pub fn alloc_id(&mut self, protocol: ProtocolId, kind: u8) -> StreamId {
        let key = (u16::from(protocol.as_u8()) << 8) & u16::from(kind);
        let result = self.inner.binary_search_by_key(&key, |(k, _)| *k);

        match result {
            Ok(index) => {
                let value = &mut self.inner[index].1;
                if let Some(id) = StreamId::try_new(*value) {
                    id
                } else {
                    *value = 0;
                    StreamId(0)
                }
            }
            Err(index) => {
                self.inner.insert(index, (key, 0));
                StreamId(0)
            }
        }
    }
}

use framebus_core::{ProtocolId, SubscriberId, impl_typed_message};

use super::{ChunkType, StreamId};

impl_typed_message!(HandshakeStreamMessage {
    meta: u8,
    /* padding */
    timeout: u16,
    // Size of message in bytes
    size: u32,
    data: [u8; 20],
});

impl_typed_message!(UntypedStreamMessage {
    meta: u8,
    data: [u8; 27],
});

impl UntypedStreamMessage {
    pub const DEFAULT: Self = UntypedStreamMessage {
        dst: SubscriberId::new_u8(1).unwrap(),
        protocol: ProtocolId::new_u8(1).unwrap(),
        src: SubscriberId::new_u8(1).unwrap(),
        kind: 0,
        meta: 0,
        data: [0; 27],
    };

    const CHUNK_TYPE_MASK: u8 = 0b_0000_0111;
    const STREAM_ID_MASK: u8 = 0b_1111_1000;

    pub const fn with_stream_id(&mut self, value: StreamId) -> &mut Self {
        self.meta &= Self::CHUNK_TYPE_MASK;
        self.meta |= value.value() << Self::CHUNK_TYPE_MASK.count_ones();
        self
    }

    pub const fn stream_id(&self) -> StreamId {
        StreamId((self.meta & Self::STREAM_ID_MASK) >> 3)
    }

    pub const fn with_chunk_type(&mut self, value: ChunkType) -> &mut Self {
        self.meta &= Self::STREAM_ID_MASK;
        self.meta |= value.to_byte();
        self
    }

    pub const fn chunk_type(&self) -> ChunkType {
        ChunkType::from_byte(self.meta & Self::CHUNK_TYPE_MASK)
    }
}

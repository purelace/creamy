use cbus_core::{ProtocolId, SubscriberId, message::TypedMessage};

use super::{StreamId, StreamType};

#[derive(Debug, Clone, Copy)]
#[repr(C, align(32))]
pub struct UntypedStreamMessage {
    pub dst: SubscriberId,
    pub protocol: ProtocolId,
    pub src: SubscriberId,
    pub kind: u8,
    pub meta: u8,
    pub data: [u8; 27],
}

impl UntypedStreamMessage {
    pub const DEFAULT: Self = UntypedStreamMessage {
        dst: SubscriberId::new_u8(1).unwrap(),
        protocol: ProtocolId::new_u8(1).unwrap(),
        src: SubscriberId::new_u8(1).unwrap(),
        kind: 0,
        meta: 0,
        data: [0; 27],
    };

    pub const fn with_stream_id(&mut self, value: StreamId) -> &mut Self {
        self.meta &= 0b_0000_0001;
        self.meta |= value.value() << 1;
        self
    }

    pub const fn stream_id(&self) -> StreamId {
        StreamId::new((self.meta & 0b_1111_1110) >> 1)
    }

    pub const fn with_discriminant(&mut self, value: StreamType) -> &mut Self {
        self.meta &= 0b_1111_1110;
        let value = unsafe { core::mem::transmute::<StreamType, u8>(value) };
        self.meta |= value;
        self
    }

    pub const fn discriminant(&self) -> StreamType {
        unsafe {
            let value = self.meta & 0b_0000_0001;
            core::mem::transmute::<u8, StreamType>(value)
        }
    }
}

impl TypedMessage for UntypedStreamMessage {
    fn dst(&self) -> u8 {
        self.dst.as_u8()
    }

    fn with_dst(&mut self, value: SubscriberId) -> &mut Self {
        self.dst = value;
        self
    }

    fn src(&self) -> u8 {
        self.src.as_u8()
    }

    fn protocol(&self) -> u8 {
        self.protocol.as_u8()
    }

    fn with_protocol(&mut self, value: ProtocolId) -> &mut Self {
        self.protocol = value;
        self
    }

    fn kind(&self) -> u8 {
        self.kind
    }

    fn with_kind(&mut self, value: u8) -> &mut Self {
        self.kind = value;
        self
    }
}

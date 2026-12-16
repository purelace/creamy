use framebus_core::{ProtocolId, SubscriberId};
pub use framebus_core::{
    UntypedMessage,
    message::{InitPads, TypedMessage, Zeroed, cast_message},
};

use crate::{Sender, api::OverflowHandler, stream::StreamMessage};

pub trait AtomicMessage: Message {
    type Raw: TypedMessage;
    fn to_raw(self) -> Self::Raw;
}

pub trait Message: Sized {
    const PROTOCOL: ProtocolId;
    const KIND: u8;
    type Type: MessageType<Self>;
}

mod __private {
    pub trait Sealed {}
}

pub trait MessageType<M>: __private::Sealed {
    fn send<H: OverflowHandler>(sender: &mut Sender<H>, message: M);
    fn send_to<H: OverflowHandler>(sender: &mut Sender<H>, message: M, list: &[SubscriberId]);
}

pub struct Atomic;
impl __private::Sealed for Atomic {}
impl<M: AtomicMessage> MessageType<M> for Atomic {
    #[inline(always)]
    fn send<H: OverflowHandler>(sender: &mut Sender<H>, message: M) {
        sender.send_atomic(message);
    }

    #[inline(always)]
    fn send_to<H: OverflowHandler>(sender: &mut Sender<H>, message: M, list: &[SubscriberId]) {
        sender.send_atomic_to(message, list);
    }
}

pub struct Stream;
impl __private::Sealed for Stream {}
impl<M: StreamMessage> MessageType<M> for Stream {
    #[inline(always)]
    fn send<H: OverflowHandler>(sender: &mut Sender<H>, message: M) {
        sender.send_stream(&message);
    }

    #[inline(always)]
    fn send_to<H: OverflowHandler>(sender: &mut Sender<H>, message: M, list: &[SubscriberId]) {
        sender.send_stream_to(&message, list);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Metadata {
    pub dst: SubscriberId,
    pub protocol: ProtocolId,
    pub src: SubscriberId,
    pub kind: u8,
}

impl Metadata {
    pub const DEFAULT: Self = Self {
        dst: SubscriberId::new_u8(1).unwrap(),
        protocol: ProtocolId::new_u8(1).unwrap(),
        src: SubscriberId::new_u8(1).unwrap(),
        kind: 0,
    };
}

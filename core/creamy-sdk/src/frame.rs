use framebus_core::{ProtocolId, SubscriberId};
pub use framebus_core::{
    UntypedFrame,
    frame::{Frame, InitPads, Zeroed, cast_frame},
};

use crate::{Sender, api::OverflowHandler, stream::FrameStream};

pub trait AtomicFrame: FrameMetadata {
    type Raw: Frame;
    fn to_raw(self) -> Self::Raw;
}

pub trait FrameMetadata: Sized {
    const PROTOCOL: ProtocolId;
    const KIND: u8;
    type Type: FrameType<Self>;
}

mod __private {
    pub trait Sealed {}
}

pub trait FrameType<M>: __private::Sealed {
    fn send<H: OverflowHandler>(sender: &mut Sender<H>, frame: M);
    fn send_to<H: OverflowHandler>(sender: &mut Sender<H>, frame: M, list: &[SubscriberId]);
}

pub struct Atomic;
impl __private::Sealed for Atomic {}
impl<M: AtomicFrame> FrameType<M> for Atomic {
    #[inline(always)]
    fn send<H: OverflowHandler>(sender: &mut Sender<H>, frame: M) {
        sender.send_atomic(frame);
    }

    #[inline(always)]
    fn send_to<H: OverflowHandler>(sender: &mut Sender<H>, frame: M, list: &[SubscriberId]) {
        sender.send_atomic_to(frame, list);
    }
}

pub struct Stream;
impl __private::Sealed for Stream {}
impl<M: FrameStream> FrameType<M> for Stream {
    #[inline(always)]
    fn send<H: OverflowHandler>(sender: &mut Sender<H>, frame: M) {
        sender.send_stream(&frame);
    }

    #[inline(always)]
    fn send_to<H: OverflowHandler>(sender: &mut Sender<H>, frame: M, list: &[SubscriberId]) {
        sender.send_stream_to(&frame, list);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Metadata {
    pub destination: SubscriberId,
    pub protocol: ProtocolId,
    pub sender: SubscriberId,
    pub kind: u8,
}

impl Metadata {
    pub const DEFAULT: Self = Self {
        destination: SubscriberId::new_u8(1).unwrap(),
        protocol: ProtocolId::new_u8(1).unwrap(),
        sender: SubscriberId::new_u8(1).unwrap(),
        kind: 0,
    };
}

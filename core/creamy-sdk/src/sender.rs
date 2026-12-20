use framebus_core::{
    SubscriberId,
    buffer::DynOutBuf,
    frame::{Frame, cast_frame},
};

use crate::{
    api::OverflowHandler,
    frame::{AtomicFrame, FrameMetadata},
    stream::{FrameStream, StreamIdPool, StreamWriter},
    table::Table,
};

pub struct Sender<H: OverflowHandler> {
    buffer: DynOutBuf,
    table: *const Table,
    handler: H,
    pool: StreamIdPool,
}

impl<H: OverflowHandler> Sender<H> {
    pub(crate) fn new(buffer: DynOutBuf, table: *const Table, handler: H) -> Self {
        Self {
            buffer,
            table,
            handler,
            pool: StreamIdPool::default(),
        }
    }

    pub(crate) fn flush(&mut self) {
        self.handler.flush(&mut self.buffer);
    }

    #[inline(always)]
    fn get_table<'a>(ptr: *const Table) -> &'a Table {
        cfg_select! {
            debug_assertions => {#[allow(clippy::missing_panics_doc)]
            unsafe {
                ptr.as_ref().expect("cast pointer to shared reference bug")
            }}
            _ => {unsafe { ptr.as_ref_unchecked() }}
        }
    }

    pub(crate) fn send_atomic_to<T: AtomicFrame>(&mut self, frame: T, list: &[SubscriberId]) {
        let mut frame = frame.to_raw();
        for destination in list {
            frame.with_destination(*destination);
            frame.with_protocol(T::PROTOCOL);
            frame.with_kind(T::KIND);

            if !self.buffer.send(&frame) {
                self.handler.handle(cast_frame(frame));
            }
        }
    }

    #[inline(always)]
    pub(crate) fn send_atomic<T: AtomicFrame>(&mut self, frame: T) {
        let slice = Self::get_table(self.table).get(T::PROTOCOL);
        self.send_atomic_to(frame, slice);
    }

    #[inline(always)]
    pub(crate) fn send_stream_to<M: FrameStream>(
        &mut self,
        frame: &M,
        list: &[SubscriberId],
    ) -> bool {
        for destination in list {
            let mut writer = StreamWriter::<M>::new(
                self.buffer.clone(),
                *destination,
                self.pool.alloc_id(M::PROTOCOL, M::KIND),
            );
            writer.send(frame).unwrap();
        }

        true
    }

    #[inline(always)]
    pub(crate) fn send_stream<M: FrameStream>(&mut self, frame: &M) {
        let slice = Self::get_table(self.table).get(M::PROTOCOL);
        self.send_stream_to(frame, slice);
    }

    #[inline(always)]
    pub fn send<M: FrameMetadata>(&mut self, frame: M) {
        use crate::frame::FrameType;
        M::Type::send(self, frame);
    }

    #[inline(always)]
    pub fn send_to<M: FrameMetadata>(&mut self, frame: M, list: &[SubscriberId]) {
        use crate::frame::FrameType;
        M::Type::send_to(self, frame, list);
    }
}

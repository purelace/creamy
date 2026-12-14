use framebus_core::{
    SubscriberId,
    buffer::DynOutBuf,
    message::{TypedMessage, cast_message},
};

use crate::{
    api::OverflowHandler,
    message::{AtomicMessage, Message},
    stream::{StreamIdPool, StreamMessage, StreamWriter},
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

    pub(crate) fn send_atomic_to<T: AtomicMessage>(&mut self, message: T, list: &[SubscriberId]) {
        let mut message = message.to_raw();
        for dst in list {
            message.with_dst(*dst);
            message.with_protocol(T::PROTOCOL);
            message.with_kind(T::KIND);

            if !self.buffer.send(&message) {
                self.handler.handle(cast_message(message));
            }
        }
    }

    #[inline(always)]
    pub(crate) fn send_atomic<T: AtomicMessage>(&mut self, message: T) {
        let slice = Self::get_table(self.table).get(T::PROTOCOL);
        self.send_atomic_to(message, slice);
    }

    #[inline(always)]
    pub(crate) fn send_stream_to<M: StreamMessage>(
        &mut self,
        message: &M,
        list: &[SubscriberId],
    ) -> bool {
        for dst in list {
            let mut writer = StreamWriter::<M>::new(
                self.buffer.clone(),
                *dst,
                self.pool.alloc_id(M::PROTOCOL, M::KIND),
            );
            writer.send(message).unwrap();
        }

        true
    }

    #[inline(always)]
    pub(crate) fn send_stream<M: StreamMessage>(&mut self, message: &M) {
        let slice = Self::get_table(self.table).get(M::PROTOCOL);
        self.send_stream_to(message, slice);
    }

    #[inline(always)]
    pub fn send<M: Message>(&mut self, message: M) {
        use crate::message::MessageType;
        M::Type::send(self, message);
    }

    #[inline(always)]
    pub fn send_to<M: Message>(&mut self, message: M, list: &[SubscriberId]) {
        use crate::message::MessageType;
        M::Type::send_to(self, message, list);
    }
}

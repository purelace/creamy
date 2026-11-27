use cbus_core::{buffer::DynOutBuf, message::cast_message};

use crate::{
    api::OverflowHandler,
    message::Message,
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

    pub fn send<T: Message>(&mut self, mut message: T) {
        let slice = Self::get_table(self.table).get(T::PROTOCOL);
        for dst in slice {
            message.with_dst(*dst);
            message.with_protocol(T::PROTOCOL);
            message.with_kind(T::KIND);

            if !self.buffer.send(&message) {
                self.handler.handle(cast_message(message));
            }
        }
    }

    #[must_use]
    pub const fn send_to<T: Message>(&mut self, message: &T) -> bool {
        self.buffer.send(message)
    }

    pub fn send_stream<C>(&mut self, content: &C) -> bool
    where
        C: StreamMessage,
    {
        let slice = Self::get_table(self.table).get(C::PROTOCOL);
        if slice.is_empty() {
            return false;
        }

        for dst in slice {
            let mut writer = StreamWriter::<C>::new(
                self.buffer.clone(),
                *dst,
                self.pool.alloc_id(C::PROTOCOL, C::KIND),
            );
            writer.send(content);
        }

        true
    }
}

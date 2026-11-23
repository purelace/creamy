use core::marker::PhantomData;

use cbus_core::{SubscriberId, buffer::DynOutBuf};
use creamy_binary::{ErrorType, Write};

use super::{
    MAX_STREAM_PAYLOAD, StreamId, StreamMessage, StreamType, message::UntypedStreamMessage,
};

pub struct StreamWriter<W: StreamMessage> {
    buffer: DynOutBuf,
    message: UntypedStreamMessage,
    frame: u8,
    bytes_written: usize,
    _phantom: PhantomData<W>,
    //id: StreamId,
}

impl<W: StreamMessage> ErrorType for StreamWriter<W> {
    type Error = !;
}

impl<W: StreamMessage> StreamWriter<W> {
    #[must_use]
    pub const fn new(buffer: DynOutBuf, dst: SubscriberId, stream_id: StreamId) -> Self {
        let mut message = UntypedStreamMessage::DEFAULT;
        message.dst = dst;
        message.protocol = W::PROTOCOL;
        message.kind = W::KIND;
        message.with_stream_id(stream_id);
        Self {
            buffer,
            message,
            frame: 0,
            bytes_written: 0,
            _phantom: PhantomData,
        }
    }

    pub fn send(&mut self, content: &W) {
        self.message.with_discriminant(StreamType::Information);
        let bytes = content.additional_data().to_ne_bytes();
        let start = &mut self.message.data[..4];
        start.copy_from_slice(&bytes);
        self.send_message();

        content.write_ne(self).unwrap();
        self.flush_packet();
    }

    fn send_message(&mut self) {
        assert!(self.buffer.send(&self.message));
    }

    fn flush_packet(&mut self) {
        if self.bytes_written == 0 {
            return;
        }

        self.send_message();
        self.bytes_written = 0;
    }

    pub const fn tick(&mut self) {
        self.frame = self.frame.saturating_add(1);
    }

    //pub const fn is_timed_out(&self) -> bool {
    //    self.frame >= W::TIMEOUT
    //}

    pub const fn reset_frame_timer(&mut self) {
        self.frame = 0;
    }
}

impl<W: StreamMessage> Write for StreamWriter<W> {
    fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        self.message.with_discriminant(StreamType::Chunk);
        for &byte in buf {
            self.message.data[self.bytes_written] = byte;
            self.bytes_written += 1;

            if self.bytes_written == MAX_STREAM_PAYLOAD {
                self.send_message();
                self.bytes_written = 0;
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

use core::marker::PhantomData;

use creamy_binary::{ErrorType, Write, WriteError};
use framebus_core::{SubscriberId, buffer::DynOutBuf};

use super::{
    ChunkType, MAX_STREAM_PAYLOAD, StreamId, StreamMessage,
    message::{HandshakeStreamMessage, UntypedStreamMessage},
};

#[derive(Debug, thiserror::Error)]
pub enum WriterError {
    #[error("stream violation: too big message size")]
    TooBigMessageSize,
    #[error("{0}")]
    Write(#[from] WriteError<!>),
}

pub struct StreamWriter<W: StreamMessage> {
    buffer: DynOutBuf,
    message: UntypedStreamMessage,
    frame: u8,
    bytes_written: usize,
    _phantom: PhantomData<W>,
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

    fn send_handshake_message(&mut self, size: u32) {
        self.message.with_chunk_type(ChunkType::Handshake);
        let message = HandshakeStreamMessage {
            dst: self.message.dst,
            protocol: self.message.protocol,
            src: self.message.src,
            kind: self.message.kind,
            meta: self.message.meta,
            timeout: 4,
            size,
            data: [0; 20],
        };
        assert!(self.buffer.send(&message));
    }

    /// # Errors
    ///
    /// This function will return an error if
    /// - Message too big
    /// - The underlying writer fails to write data.
    /// - Can't write the specified type.
    pub fn send(&mut self, content: &W) -> Result<(), WriterError> {
        let Some(size) = content.size_in_bytes() else {
            return Err(WriterError::TooBigMessageSize);
        };
        self.send_handshake_message(size);

        content.write_ne(self)?;
        self.flush_packet();
        Ok(())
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
        self.message.with_chunk_type(ChunkType::Chunk);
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

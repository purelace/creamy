use core::marker::PhantomData;

use creamy_binary::{ErrorType, Write, WriteError};
use framebus_core::{SubscriberId, buffer::DynOutBuf};

use super::{
    ChunkType, FrameStream, MAX_STREAM_PAYLOAD, StreamId,
    frame::{HandshakeStreamFrame, UntypedStreamFrame},
};

#[derive(Debug, thiserror::Error)]
pub enum WriterError {
    #[error("stream violation: too big frame size")]
    TooBigFrameSize,
    #[error("{0}")]
    Write(#[from] WriteError<!>),
}

pub struct StreamWriter<W: FrameStream> {
    buffer: DynOutBuf,
    frame: UntypedStreamFrame,
    elapsed_frames: u8,
    bytes_written: usize,
    _phantom: PhantomData<W>,
}

impl<W: FrameStream> ErrorType for StreamWriter<W> {
    type Error = !;
}

impl<W: FrameStream> StreamWriter<W> {
    #[must_use]
    pub const fn new(buffer: DynOutBuf, destination: SubscriberId, stream_id: StreamId) -> Self {
        let mut frame = UntypedStreamFrame::DEFAULT;
        frame.destination = destination;
        frame.protocol = W::PROTOCOL;
        frame.kind = W::KIND;
        frame.with_stream_id(stream_id);
        Self {
            buffer,
            frame,
            elapsed_frames: 0,
            bytes_written: 0,
            _phantom: PhantomData,
        }
    }

    fn send_handshake_frame(&mut self, size: u32) {
        self.frame.with_chunk_type(ChunkType::Handshake);
        let frame = HandshakeStreamFrame {
            destination: self.frame.destination,
            protocol: self.frame.protocol,
            sender: self.frame.sender,
            kind: self.frame.kind,
            meta: self.frame.meta,
            timeout: 4,
            size,
            data: [0; 20],
        };
        assert!(self.buffer.send(&frame));
    }

    /// # Errors
    ///
    /// This function will return an error if
    /// - Frame too big
    /// - The underlying writer fails to write data.
    /// - Can't write the specified type.
    pub fn send(&mut self, content: &W) -> Result<(), WriterError> {
        let Some(size) = content.size_in_bytes() else {
            return Err(WriterError::TooBigFrameSize);
        };
        self.send_handshake_frame(size);

        content.write_ne(self)?;
        self.flush_packet();
        Ok(())
    }

    fn send_frame(&mut self) {
        assert!(self.buffer.send(&self.frame));
    }

    fn flush_packet(&mut self) {
        if self.bytes_written == 0 {
            return;
        }

        self.send_frame();
        self.bytes_written = 0;
    }

    pub const fn tick(&mut self) {
        self.elapsed_frames = self.elapsed_frames.saturating_add(1);
    }

    //pub const fn is_timed_out(&self) -> bool {
    //    self.frame >= W::TIMEOUT
    //}

    pub const fn reset_frame_timer(&mut self) {
        self.elapsed_frames = 0;
    }
}

impl<W: FrameStream> Write for StreamWriter<W> {
    fn write(&mut self, buf: &[u8]) -> Result<usize, Self::Error> {
        self.frame.with_chunk_type(ChunkType::Chunk);
        for &byte in buf {
            self.frame.data[self.bytes_written] = byte;
            self.bytes_written += 1;

            if self.bytes_written == MAX_STREAM_PAYLOAD {
                self.send_frame();
                self.bytes_written = 0;
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> Result<(), Self::Error> {
        Ok(())
    }
}

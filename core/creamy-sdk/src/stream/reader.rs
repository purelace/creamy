use alloc::vec::Vec;
use core::marker::PhantomData;

use cbus_core::message::cast_message_ref;
use creamy_binary::ReadError;

use super::{
    ChunkType, MAX_STREAM_PAYLOAD, StreamMessage,
    message::{HandshakeStreamMessage, UntypedStreamMessage},
};

#[derive(Debug, thiserror::Error)]
pub enum ReaderError {
    #[error("stream violation: invalid chunk order")]
    InvalidChunkOrder,
    #[error("stream violation: broken chunk")]
    BrokenChunk,
    #[error("stream violation: too big message size {0}")]
    TooBigMessageSize(usize),

    #[error("steram reader has finished reading")]
    ReadingFinished,
    #[error("stream has closed")]
    StreamHasClosed,

    #[error("{0}")]
    Read(#[from] ReadError<!>),
}

enum ReaderState {
    WaitHandshake,
    WaitChunks { buffer: Vec<u8> },
    Finished,
    Closed,
}

pub struct StreamReader<S: StreamMessage> {
    _phantom: PhantomData<S>,
    state: ReaderState,
}

impl<S: StreamMessage> Default for StreamReader<S> {
    fn default() -> Self {
        Self {
            _phantom: PhantomData,
            state: ReaderState::WaitHandshake,
        }
    }
}

impl<S: StreamMessage> StreamReader<S> {
    pub fn accept_message(
        &mut self,
        message: &UntypedStreamMessage,
    ) -> Option<Result<S, ReaderError>> {
        match &mut self.state {
            ReaderState::WaitHandshake => match message.chunk_type() {
                ChunkType::Handshake => {
                    let message: &HandshakeStreamMessage = cast_message_ref(message);

                    let mut capacity = message.size as usize;
                    capacity += (capacity % MAX_STREAM_PAYLOAD) % capacity;

                    self.state = ReaderState::WaitChunks {
                        buffer: Vec::with_capacity(capacity),
                    };
                }
                ChunkType::Chunk => return Some(Err(ReaderError::InvalidChunkOrder)),
                ChunkType::KeepAlive => {}
                ChunkType::Close => {
                    self.state = ReaderState::Closed;
                    return Some(Err(ReaderError::StreamHasClosed));
                }
                ChunkType::Broken => return Some(Err(ReaderError::BrokenChunk)),
            },
            ReaderState::WaitChunks { buffer } => match message.chunk_type() {
                ChunkType::Handshake => return Some(Err(ReaderError::InvalidChunkOrder)),
                ChunkType::Chunk => {
                    let empty_space = buffer.capacity() - buffer.len();
                    let to_write = empty_space.min(message.data.len());
                    let slice = &message.data[..to_write];
                    buffer.extend_from_slice(slice);

                    let expected_size = buffer.capacity();
                    if buffer.len() >= expected_size {
                        let result = S::read_ne(&mut buffer.as_slice()).ok();
                        self.state = ReaderState::Finished;
                        return Some(Ok(result?));
                    }
                }
                ChunkType::KeepAlive => {}
                ChunkType::Close => {
                    self.state = ReaderState::Closed;
                    return Some(Err(ReaderError::StreamHasClosed));
                }
                ChunkType::Broken => return Some(Err(ReaderError::BrokenChunk)),
            },
            ReaderState::Finished => return Some(Err(ReaderError::ReadingFinished)),
            ReaderState::Closed => return Some(Err(ReaderError::StreamHasClosed)),
        }

        None
    }
}

use alloc::{boxed::Box, vec::Vec};
use core::marker::PhantomData;

use cbus_core::message::cast_message_ref;

use super::{
    ChunkType, MAX_STREAM_PAYLOAD,
    message::{HandshakeStreamMessage, UntypedStreamMessage},
};
use crate::stream::StreamContentView;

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
}

enum ReaderState {
    WaitHandshake,
    WaitChunks { buffer: Vec<u8>, additional: usize },
    Finished,
    Closed,
}

pub struct StreamReader<S: StreamContentView> {
    _phantom: PhantomData<S>,
    state: ReaderState,
}

impl<S: StreamContentView> Default for StreamReader<S> {
    fn default() -> Self {
        Self {
            _phantom: PhantomData,
            state: ReaderState::WaitHandshake,
        }
    }
}

impl<S: StreamContentView> StreamReader<S> {
    pub fn accept_message(
        &mut self,
        message: &UntypedStreamMessage,
    ) -> Option<Result<Converter<S>, ReaderError>> {
        match &mut self.state {
            ReaderState::WaitHandshake => {
                match message.chunk_type() {
                    ChunkType::Handshake => {
                        let message: &HandshakeStreamMessage = cast_message_ref(message);

                        let mut capacity = size_of::<S>() + message.additional_size as usize;
                        capacity += (capacity % MAX_STREAM_PAYLOAD) % capacity;

                        self.state = ReaderState::WaitChunks {
                            // TODO: possible overflow
                            buffer: Vec::with_capacity(capacity),
                            additional: message.additional_size as usize,
                        };
                    }
                    ChunkType::Chunk => return Some(Err(ReaderError::InvalidChunkOrder)),
                    ChunkType::KeepAlive => {}
                    ChunkType::Close => {
                        self.state = ReaderState::Closed;
                        return Some(Err(ReaderError::StreamHasClosed));
                    }
                    ChunkType::Broken => return Some(Err(ReaderError::BrokenChunk)),
                }
            }
            ReaderState::WaitChunks { buffer, additional } => {
                match message.chunk_type() {
                    ChunkType::Handshake => return Some(Err(ReaderError::InvalidChunkOrder)),
                    ChunkType::Chunk => {
                        let empty_space = buffer.capacity() - buffer.len();
                        let to_write = empty_space.min(message.data.len());
                        let slice = &message.data[..to_write];
                        buffer.extend_from_slice(slice);

                        //TODO: possible overflow
                        let expected_size = size_of::<S>() + *additional;
                        if buffer.len() >= expected_size {
                            let buffer = core::mem::take(buffer).into_boxed_slice();
                            self.state = ReaderState::Finished;
                            return Some(Ok(Converter {
                                buffer,
                                _phantom: PhantomData,
                            }));
                        }
                    }
                    ChunkType::KeepAlive => {}
                    ChunkType::Close => {
                        self.state = ReaderState::Closed;
                        return Some(Err(ReaderError::StreamHasClosed));
                    }
                    ChunkType::Broken => return Some(Err(ReaderError::BrokenChunk)),
                }
            }
            ReaderState::Finished => return Some(Err(ReaderError::ReadingFinished)),
            ReaderState::Closed => return Some(Err(ReaderError::StreamHasClosed)),
        }

        None
    }
}

#[derive(Debug)]
pub struct Converter<S: StreamContentView> {
    buffer: Box<[u8]>,
    _phantom: PhantomData<S>,
}

impl<S: StreamContentView> Converter<S> {
    pub fn read(&self) -> &S {
        unsafe { S::new(&self.buffer) }
    }
}

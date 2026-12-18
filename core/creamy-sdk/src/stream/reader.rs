use alloc::vec::Vec;
use core::marker::PhantomData;

use creamy_binary::ReadError;
use framebus_core::frame::cast_frame_ref;

use super::{
    ChunkType, FrameStream,
    frame::{HandshakeStreamFrame, UntypedStreamFrame},
};

#[derive(Debug, thiserror::Error)]
pub enum ReaderError {
    #[error("stream violation: invalid chunk order")]
    InvalidChunkOrder,
    #[error("stream violation: broken chunk")]
    BrokenChunk,
    #[error("stream violation: too big frame size {0}")]
    TooBigFrameSize(usize),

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

pub struct StreamReader<S: FrameStream> {
    _phantom: PhantomData<S>,
    state: ReaderState,
}

impl<S: FrameStream> Default for StreamReader<S> {
    fn default() -> Self {
        Self {
            _phantom: PhantomData,
            state: ReaderState::WaitHandshake,
        }
    }
}

impl<S: FrameStream> StreamReader<S> {
    pub fn accept_frame(&mut self, frame: &UntypedStreamFrame) -> Option<Result<S, ReaderError>> {
        match &mut self.state {
            ReaderState::WaitHandshake => match frame.chunk_type() {
                ChunkType::Handshake => {
                    let frame: &HandshakeStreamFrame = cast_frame_ref(frame);
                    self.state = ReaderState::WaitChunks {
                        buffer: Vec::with_capacity(frame.size as usize),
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
            ReaderState::WaitChunks { buffer } => match frame.chunk_type() {
                ChunkType::Handshake => return Some(Err(ReaderError::InvalidChunkOrder)),
                ChunkType::Chunk => {
                    let empty_space = buffer.capacity() - buffer.len();
                    let to_write = empty_space.min(frame.data.len());
                    let slice = &frame.data[..to_write];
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

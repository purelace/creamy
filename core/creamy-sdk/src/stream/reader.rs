use alloc::{boxed::Box, vec::Vec};
use core::marker::PhantomData;

use super::{
    StreamInformation, StreamLightweightContent, StreamMessage, StreamType,
    message::UntypedStreamMessage,
};

#[derive(Debug, thiserror::Error)]
pub enum ReaderError {
    #[error("Invalid chunk order")]
    InvalidChunkOrder,
    #[error("The reader has finished reading")]
    ReadingFinished,
}

enum ReaderState {
    WaitInformation,
    WaitChunks { buffer: Vec<u8>, additional: usize },
    Finished,
}

pub struct StreamReader<W: StreamMessage> {
    _phantom: PhantomData<W>,
    state: ReaderState,
}

impl<W: StreamMessage> Default for StreamReader<W> {
    fn default() -> Self {
        Self {
            _phantom: PhantomData,
            state: ReaderState::WaitInformation,
        }
    }
}

impl<W: StreamMessage> StreamReader<W> {
    pub fn accept_message(
        &mut self,
        message: &UntypedStreamMessage,
    ) -> Option<Result<Converter<W>, ReaderError>> {
        match &mut self.state {
            ReaderState::WaitInformation => {
                let StreamType::Information = message.discriminant() else {
                    return Some(Err(ReaderError::InvalidChunkOrder));
                };

                let info =
                    unsafe { &*core::ptr::from_ref(&message.data).cast::<StreamInformation>() };

                self.state = ReaderState::WaitChunks {
                    // TODO: possible overflow
                    buffer: Vec::with_capacity(
                        core::mem::size_of::<W::Lightweight>() + info.additional_size as usize,
                    ),
                    additional: info.additional_size as usize,
                };
            }
            ReaderState::WaitChunks { buffer, additional } => {
                let StreamType::Chunk = message.discriminant() else {
                    return Some(Err(ReaderError::InvalidChunkOrder));
                };

                let empty_space = buffer.capacity() - buffer.len();
                let to_write = empty_space.min(message.data.len());
                let slice = &message.data[..to_write];
                buffer.extend_from_slice(slice);

                //TODO: possible overflow
                let expected_size = core::mem::size_of::<W::Lightweight>() + *additional;
                if buffer.len() >= expected_size {
                    let buffer = core::mem::take(buffer).into_boxed_slice();
                    self.state = ReaderState::Finished;
                    return Some(Ok(Converter {
                        buffer,
                        _phantom: PhantomData,
                    }));
                }
            }
            ReaderState::Finished => return Some(Err(ReaderError::ReadingFinished)),
        }

        None
    }
}

#[derive(Debug)]
pub struct Converter<W: StreamMessage> {
    buffer: Box<[u8]>,
    _phantom: PhantomData<W>,
}

impl<W: StreamMessage> Converter<W> {
    pub fn read(&mut self) -> &W::Lightweight {
        unsafe { W::Lightweight::new(&mut self.buffer) }
    }
}

pub struct StreamPool<S: StreamMessage> {
    inner: Vec<(u8, StreamReader<S>)>,
}

impl<S: StreamMessage> Default for StreamPool<S> {
    fn default() -> Self {
        Self { inner: Vec::new() }
    }
}

impl<S: StreamMessage> StreamPool<S> {
    pub fn accept_message(
        &mut self,
        message: &UntypedStreamMessage,
    ) -> Option<Result<Converter<S>, ReaderError>> {
        let result = self
            .inner
            .binary_search_by_key(&message.stream_id().0, |(id, _)| *id);

        let (index, reader) = match result {
            Ok(index) => (index, &mut self.inner[index].1),
            Err(index) => (
                index,
                &mut self
                    .inner
                    .insert_mut(index, (message.stream_id().0, StreamReader::default()))
                    .1,
            ),
        };

        if let Some(result) = reader.accept_message(message) {
            self.inner.remove(index);
            return Some(result);
        }

        None
    }
}

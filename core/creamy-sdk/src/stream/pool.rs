use alloc::vec::Vec;

use super::{FrameStream, ReaderError, frame::UntypedStreamFrame, reader::StreamReader};

pub struct StreamPool<S: FrameStream> {
    inner: Vec<(u8, StreamReader<S>)>,
}

impl<S: FrameStream> Default for StreamPool<S> {
    fn default() -> Self {
        Self { inner: Vec::new() }
    }
}

impl<S: FrameStream> StreamPool<S> {
    pub fn accept_frame(&mut self, frame: &UntypedStreamFrame) -> Option<Result<S, ReaderError>> {
        let result = self
            .inner
            .binary_search_by_key(&frame.stream_id().0, |(id, _)| *id);

        let (index, reader) = match result {
            Ok(index) => (index, &mut self.inner[index].1),
            Err(index) => (
                index,
                &mut self
                    .inner
                    .insert_mut(index, (frame.stream_id().0, StreamReader::default()))
                    .1,
            ),
        };

        if let Some(result) = reader.accept_frame(frame) {
            // TODO: handle errors
            self.inner.remove(index);
            return Some(result);
        }

        None
    }
}

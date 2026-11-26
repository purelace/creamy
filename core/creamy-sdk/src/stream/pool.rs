use alloc::vec::Vec;

use super::{
    ReaderError, StreamContentView,
    message::UntypedStreamMessage,
    reader::{Converter, StreamReader},
};

pub struct StreamPool<S: StreamContentView> {
    inner: Vec<(u8, StreamReader<S>)>,
}

impl<S: StreamContentView> Default for StreamPool<S> {
    fn default() -> Self {
        Self { inner: Vec::new() }
    }
}

impl<S: StreamContentView> StreamPool<S> {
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
            // TODO: handle errors
            self.inner.remove(index);
            return Some(result);
        }

        None
    }
}

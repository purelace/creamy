use alloc::{boxed::Box, vec};

use crate::core::UntypedMessage;

#[derive(Debug)]
pub struct MessagePool<const MM: usize, const MS: usize> {
    data: Box<[UntypedMessage]>,
    count: usize,
}

impl<const MM: usize, const MS: usize> MessagePool<MM, MS> {
    pub fn new() -> Self {
        let capacity = MM * MS;
        Self {
            data: vec![UntypedMessage::default(); capacity].into_boxed_slice(),
            count: 0,
        }
    }

    pub fn as_slice(&self) -> &[UntypedMessage] {
        &self.data[..self.count]
    }

    pub fn as_mut_slice(&mut self) -> &mut [UntypedMessage] {
        &mut self.data[..self.count]
    }

    pub fn reserve_slice(&mut self, count: usize) -> &mut [UntypedMessage] {
        let slice = &mut self.data[self.count..self.count + count];
        self.count += count;
        slice
    }

    pub const fn clear(&mut self) {
        self.count = 0;
    }

    pub fn slice(&mut self, len: u16, offset: u16) -> &[UntypedMessage] {
        &self.data[offset as usize..offset as usize + len as usize]
    }
}

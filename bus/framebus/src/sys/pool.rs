use alloc::{boxed::Box, vec};

use crate::core::UntypedFrame;

#[derive(Debug)]
pub struct FramePool<const MF: usize, const MS: usize> {
    data: Box<[UntypedFrame]>,
    count: usize,
}

impl<const MF: usize, const MS: usize> FramePool<MF, MS> {
    pub fn new() -> Self {
        let capacity = MF * MS;
        Self {
            data: vec![UntypedFrame::default(); capacity].into_boxed_slice(),
            count: 0,
        }
    }

    pub fn as_slice(&self) -> &[UntypedFrame] {
        &self.data[..self.count]
    }

    pub fn as_mut_slice(&mut self) -> &mut [UntypedFrame] {
        &mut self.data[..self.count]
    }

    pub fn reserve_slice(&mut self, count: usize) -> &mut [UntypedFrame] {
        let slice = &mut self.data[self.count..self.count + count];
        self.count += count;
        slice
    }

    pub const fn clear(&mut self) {
        self.count = 0;
    }

    pub fn slice(&mut self, len: u16, offset: u16) -> &[UntypedFrame] {
        &self.data[offset as usize..offset as usize + len as usize]
    }
}

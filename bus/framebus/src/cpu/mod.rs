use core::marker::PhantomData;

use as_guard::AsGuard;
use framebus_core::{Subscriber, buffer::reference::RefMutBuf};

use self::{batching::Batching, offsets::Offsets};
use crate::{
    bus::SubscriberData,
    permissions::PermissionTable,
    sys::{FramePool, SubscriberRange},
};

mod batch;
mod batching;
mod offsets;
mod runner;
mod set;

#[derive(Debug)]
struct PipelinePlan {
    offsets: Offsets,
    indices: [u8; 256],
}

impl PipelinePlan {
    pub fn new() -> Self {
        Self {
            offsets: Offsets::default(),
            indices: [0; 256],
        }
    }
}

impl PipelinePlan {
    #[inline(always)]
    fn prepare<S, const MF: usize, const MP: usize, const MS: usize>(
        &mut self,
        data: &PipelineData<S, MF, MP, MS>,
    ) where
        S: Subscriber,
    {
        self.offsets.reset();
        self.indices = [0; 256];

        for sender in data.subscriber_range {
            let sub_data = &data.memory.subscribers[sender.as_usize()];
            let count = sub_data.outgoing_ref().count();
            Batching::add_offset(&mut self.offsets, count as usize);
        }

        let mut write_ptr = Batching::get_write_ptr(self.offsets);

        for sender in data.subscriber_range {
            let sub_data = &data.memory.subscribers[sender.as_usize()];
            let count = sub_data.outgoing_ref().count();

            let bucket_idx = Batching::get_bucket_idx(count as usize);

            let pos = write_ptr[bucket_idx];
            self.indices[pos as usize] = sender.as_u8();
            write_ptr[bucket_idx] += 1;
        }
    }
}

#[derive(Default, Debug, Copy, Clone)]
struct Slice {
    pub count: u16,
    pub offset: u16,
}

#[derive(Debug)]
pub struct Pipeline<S: Subscriber, const MF: usize, const MP: usize, const MS: usize> {
    plan: PipelinePlan,
    batch: [Slice; MS],
    _phantom: PhantomData<S>,
}

impl<S, const MF: usize, const MP: usize, const MS: usize> Pipeline<S, MF, MP, MS>
where
    S: Subscriber,
{
    pub fn new() -> Self {
        Self {
            plan: PipelinePlan::new(),
            batch: [Slice::default(); MS],
            _phantom: PhantomData,
        }
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "bus::dispatch_frames", level = "trace")
    )]
    pub(crate) fn dispatch_frames(&mut self, data: &mut PipelineData<S, MF, MP, MS>) {
        self.plan.prepare::<S, MF, MP, MS>(data);
        Batching::run(self, data);
    }

    #[inline(always)]
    fn sort_frames(data: &mut PipelineData<S, MF, MP, MS>) {
        data.memory
            .frames
            .as_mut_slice()
            .sort_unstable_by_key(|m| m.destination);
    }

    #[inline(always)]
    pub(crate) fn batch_frames(&mut self, data: &mut PipelineData<S, MF, MP, MS>) {
        Self::sort_frames(data);
        let mut ptr_location = 0;
        let pool_slice = data.memory.frames.as_slice();

        // Находим индекс первого элемента, где destination != 0
        let start_index = pool_slice.partition_point(|x| x.destination == 0);
        let active_slice = &pool_slice[start_index..];

        // Обновляем начальный ptr_location, чтобы он соответствовал пропущенным данным
        ptr_location += start_index;

        active_slice
            .chunk_by(|a, b| a.destination == b.destination)
            .for_each(|slice| {
                let destination = slice[0].destination; // slice гарантированно не пустой
                self.batch[destination as usize] = Slice {
                    count: slice.len().safe_as(),
                    offset: ptr_location.safe_as(),
                };
                ptr_location += slice.len();
            });
    }
}

pub struct PipelineData<'a, S: Subscriber, const MF: usize, const MP: usize, const MS: usize> {
    pub(crate) permissions: &'a PermissionTable<MP, MS>,
    pub(crate) memory: MemoryPools<'a, S, MF, MS>,
    pub(crate) subscriber_range: SubscriberRange,
}

pub struct MemoryPools<'a, S: Subscriber, const MF: usize, const MS: usize> {
    pub(crate) subscribers: &'a mut [SubscriberData<S, MF>; MS],
    pub(crate) frames: &'a mut FramePool<MF, MS>,
}

impl<S: Subscriber, const MF: usize, const MS: usize> MemoryPools<'_, S, MF, MS> {
    /// Write
    pub const fn get_mut_inc_buf(&mut self, index: usize) -> RefMutBuf<'_, MF> {
        unsafe {
            let ptr = self.subscribers.as_mut_ptr().add(index);
            (*ptr).incoming_mut()
        }
    }

    /// Read
    pub const fn get_mut_out_buf<'a>(&mut self, index: u8) -> RefMutBuf<'a, MF> {
        unsafe {
            let ptr = self.subscribers.as_mut_ptr().add(index as usize);
            (*ptr).outgoing_mut()
        }
    }
}

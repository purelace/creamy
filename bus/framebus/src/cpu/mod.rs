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
    fn prepare<S, const MM: usize, const MG: usize, const MS: usize>(
        &mut self,
        data: &PipelineData<S, MM, MG, MS>,
    ) where
        S: Subscriber,
    {
        self.offsets.reset();
        self.indices = [0; 256];

        for src in data.subscriber_range {
            let sub_data = &data.memory.subscribers[src.as_usize()];
            let count = sub_data.outgoing_ref().count();
            Batching::add_offset(&mut self.offsets, count as usize);
        }

        let mut write_ptr = Batching::get_write_ptr(self.offsets);

        for src in data.subscriber_range {
            let sub_data = &data.memory.subscribers[src.as_usize()];
            let count = sub_data.outgoing_ref().count();

            let bucket_idx = Batching::get_bucket_idx(count as usize);

            let pos = write_ptr[bucket_idx];
            self.indices[pos as usize] = src.as_u8();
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
pub struct MessagePipeline<S: Subscriber, const MM: usize, const MG: usize, const MS: usize> {
    plan: PipelinePlan,
    batch: [Slice; MS],
    _phantom: PhantomData<S>,
}

impl<S, const MM: usize, const MG: usize, const MS: usize> MessagePipeline<S, MM, MG, MS>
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
        tracing::instrument(skip_all, name = "bus::dispatch_messages", level = "trace")
    )]
    pub(crate) fn dispatch_messages(&mut self, data: &mut PipelineData<S, MM, MG, MS>) {
        self.plan.prepare::<S, MM, MG, MS>(data);
        Batching::run(self, data);
    }

    #[inline(always)]
    fn sort_messages(data: &mut PipelineData<S, MM, MG, MS>) {
        data.memory
            .frames
            .as_mut_slice()
            .sort_unstable_by_key(|m| m.dst);
    }

    #[inline(always)]
    pub(crate) fn batch_messages(&mut self, data: &mut PipelineData<S, MM, MG, MS>) {
        Self::sort_messages(data);
        let mut ptr_location = 0;
        let pool_slice = data.memory.frames.as_slice();

        // Находим индекс первого элемента, где dst != 0
        let start_index = pool_slice.partition_point(|x| x.dst == 0);
        let active_slice = &pool_slice[start_index..];

        // Обновляем начальный ptr_location, чтобы он соответствовал пропущенным данным
        ptr_location += start_index;

        active_slice
            .chunk_by(|a, b| a.dst == b.dst)
            .for_each(|slice| {
                let dst = slice[0].dst; // slice гарантированно не пустой
                self.batch[dst as usize] = Slice {
                    count: slice.len().safe_as(),
                    offset: ptr_location.safe_as(),
                };
                ptr_location += slice.len();
            });
    }
}

pub struct PipelineData<'a, S: Subscriber, const MM: usize, const MG: usize, const MS: usize> {
    pub(crate) permissions: &'a PermissionTable<MG, MS>,
    pub(crate) memory: MemoryPools<'a, S, MM, MS>,
    pub(crate) subscriber_range: SubscriberRange,
}

pub struct MemoryPools<'a, S: Subscriber, const MM: usize, const MS: usize> {
    pub(crate) subscribers: &'a mut [SubscriberData<S, MM>; MS],
    pub(crate) frames: &'a mut FramePool<MM, MS>,
}

impl<S: Subscriber, const MM: usize, const MS: usize> MemoryPools<'_, S, MM, MS> {
    /// Write
    pub const fn get_mut_inc_buf(&mut self, index: usize) -> RefMutBuf<'_, MM> {
        unsafe {
            let ptr = self.subscribers.as_mut_ptr().add(index);
            (*ptr).incoming_mut()
        }
    }

    /// Read
    pub const fn get_mut_out_buf<'a>(&mut self, index: u8) -> RefMutBuf<'a, MM> {
        unsafe {
            let ptr = self.subscribers.as_mut_ptr().add(index as usize);
            (*ptr).outgoing_mut()
        }
    }
}

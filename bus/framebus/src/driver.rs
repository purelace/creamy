use core::marker::PhantomData;

use crate::{
    SubscriberLookupData,
    core::{Subscriber, SubscriberId},
    cpu::{MemoryPools, MessagePipeline, PipelineData},
    lookup::LookupTable,
    sys::SubscriberRange,
};

#[derive(Debug)]
pub struct Driver<S, const MM: usize, const MG: usize, const MS: usize>
where
    S: Subscriber,
{
    lookup_table: LookupTable<MG, MS>,
    pipeline: MessagePipeline<S, MM, MG, MS>,
    _phantom: PhantomData<S>,
}

impl<S, const MM: usize, const MG: usize, const MS: usize> Driver<S, MM, MG, MS>
where
    S: Subscriber,
{
    pub fn new() -> Self {
        Self {
            lookup_table: LookupTable::new(),
            pipeline: MessagePipeline::new(),
            _phantom: PhantomData,
        }
    }

    pub fn set_permissions<I>(&mut self, id: SubscriberId, iter: I)
    where
        I: IntoIterator<Item = SubscriberLookupData>,
    {
        self.lookup_table.add(id, iter);
    }

    pub fn unset_permissions(&mut self, id: SubscriberId) {
        self.lookup_table.zeroize(id);
    }

    pub fn process_messages(&mut self, memory: MemoryPools<S, MM, MS>, range: SubscriberRange) {
        let mut data = PipelineData {
            lookup_table: &self.lookup_table,
            memory,
            subscriber_range: range,
        };

        self.pipeline.dispatch_messages(&mut data);
    }
}

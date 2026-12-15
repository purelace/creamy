use crate::{
    SubscriberLookupData,
    core::{Subscriber, SubscriberId},
    cpu::{MemoryPools, MessagePipeline, PipelineData},
    permissions::PermissionTalbe,
    sys::SubscriberRange,
};

#[derive(Debug)]
pub struct Driver<S, const MM: usize, const MG: usize, const MS: usize>
where
    S: Subscriber,
{
    permissions: PermissionTalbe<MG, MS>,
    pipeline: MessagePipeline<S, MM, MG, MS>,
}

impl<S, const MM: usize, const MG: usize, const MS: usize> Driver<S, MM, MG, MS>
where
    S: Subscriber,
{
    pub fn new() -> Self {
        Self {
            permissions: PermissionTalbe::new(),
            pipeline: MessagePipeline::new(),
        }
    }

    pub fn set_permission(&mut self, permission: SubscriberLookupData) {
        self.permissions.set_permission(permission);
    }

    pub fn set_permissions<I>(&mut self, iter: I)
    where
        I: IntoIterator<Item = SubscriberLookupData>,
    {
        self.permissions.set_permissions(iter);
    }

    pub fn reset_permissions(&mut self, id: SubscriberId) {
        self.permissions.reset_permissions(id);
    }

    pub fn process_messages(&mut self, memory: MemoryPools<S, MM, MS>, range: SubscriberRange) {
        let mut data = PipelineData {
            permissions: &self.permissions,
            memory,
            subscriber_range: range,
        };

        self.pipeline.dispatch_messages(&mut data);
    }
}

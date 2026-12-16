use framebus_core::Subscriber;

use crate::cpu::{
    MessagePipeline, PipelineData,
    batch::Batch,
    offsets::{MAX_SLICE_SIZE, Offsets},
    runner::InstructionRunner,
    set::InstructionSet,
};

pub struct Batching;
impl Batching {
    #[inline(always)]
    pub fn add_offset(offsets: &mut Offsets, count: usize) {
        offsets.batch16 += u8::from(count >= 32);
        offsets.batch8 += u8::from((8..32).contains(&count));
        offsets.batch4 += u8::from((4..8).contains(&count));
        offsets.single += u8::from((1..4).contains(&count));
        offsets.ignore = u8::from(count == 0);
    }

    #[inline(always)]
    pub fn get_bucket_idx(count: usize) -> usize {
        usize::from(count < 32)
            + usize::from(count < 8)
            + usize::from(count < 4)
            + usize::from(count == 0)
    }

    #[inline(always)]
    pub const fn get_write_ptr(offsets: Offsets) -> [u8; MAX_SLICE_SIZE] {
        let mut ptrs = [0u8; MAX_SLICE_SIZE];
        let mut current = 0;
        current += offsets.batch16;
        let mut i = 1;
        ptrs[i] = current;
        current += offsets.batch8;
        i += 1;
        ptrs[i] = current;
        current += offsets.batch4;
        i += 1;
        ptrs[i] = current;
        current += offsets.single;
        i += 1;
        ptrs[i] = current;
        ptrs
    }

    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "bus::run", level = "trace")
    )]
    #[inline(always)]
    pub fn run<S: Subscriber, const MM: usize, const MG: usize, const MS: usize>(
        pipeline: &mut MessagePipeline<S, MM, MG, MS>,
        data: &mut PipelineData<S, MM, MG, MS>,
    ) {
        let mut total_offset = 0;
        macro_rules! slice {
            ($inner_field: ident) => {{
                let offset = pipeline.plan.offsets.$inner_field as usize;
                let indices_slice = &pipeline.plan.indices[total_offset..total_offset + offset];
                let indices_slice = unsafe { &*core::ptr::from_ref(indices_slice) };
                #[allow(unused_assignments)]
                {
                    total_offset += offset;
                }
                indices_slice
            }};
        }
        if pipeline.plan.offsets.batch16 != 0 {
            <Batch<16>>::prepare_batches(slice!(batch16), data);
            pipeline.batch_messages(data);
            <Batch<16>>::send_batches(pipeline, data);
            data.memory.frames.clear();
        }
        if pipeline.plan.offsets.batch8 != 0 {
            <Batch<8>>::prepare_and_send_direct_all(slice!(batch8), data);
        }
        if pipeline.plan.offsets.batch4 != 0 {
            <Batch<4>>::prepare_and_send_direct_all(slice!(batch4), data);
        }
        if pipeline.plan.offsets.single != 0 {
            <Batch<1>>::prepare_and_send_direct_all(slice!(single), data);
        }
    }
}

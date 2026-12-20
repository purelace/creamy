use framebus_core::Subscriber;

use crate::{
    core::UntypedFrame,
    cpu::{PipelineData, set::InstructionSet},
};

pub trait InstructionRunner<
    S,
    const MM: usize,
    const MG: usize,
    const MS: usize,
    const CHUNK_SIZE: usize,
>: InstructionSet<S, MM, MG, MS, CHUNK_SIZE> where
    S: Subscriber,
{
    fn prepare_and_send_chunk_to_unknown(
        data: &mut PipelineData<S, MM, MG, MS>,
        sender: u8,
        chunk: &mut [UntypedFrame; CHUNK_SIZE],
    );

    fn prepare_and_send_direct_slice(
        data: &mut PipelineData<S, MM, MG, MS>,
        sender: u8,
        frames: &mut [UntypedFrame],
    );

    fn prepare_and_send_direct_all(subscribers: &[u8], data: &mut PipelineData<S, MM, MG, MS>) {
        for sender in subscribers.iter().copied() {
            let mut buffer = data.memory.get_mut_out_buf(sender);
            let frames = buffer.read_slice_mut();

            Self::prepare_and_send_direct_slice(data, sender, frames);

            buffer.clear();
        }
    }
}

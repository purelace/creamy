use framebus_core::Subscriber;

use crate::{
    core::UntypedFrame,
    cpu::{PipelineData, runner::InstructionRunner, set::InstructionSet},
    permissions::PermissionTable,
    sys::SubscriberRange,
};

pub struct Batch<const C: usize>;
impl<const C: usize> Batch<C> {
    // Вносим правки в сообщение:
    // * Устанавливаем sender, тем самым убираем возможность подмены сообщений
    // * Проверяем права доступа и корректность destination, если он некорректный, то обнуляется
    #[inline(always)]
    pub fn prepare_single_frame<const MG: usize, const MS: usize>(
        permissions: &PermissionTable<MG, MS>,
        range: SubscriberRange,
        sender: u8,
        frame: &mut UntypedFrame,
    ) {
        let destination_in_valid_range = range.contains(frame.destination);
        let destination_not_equal_sender = frame.destination != sender;

        let sender_index = sender as usize * MG + frame.protocol as usize;
        let global_protocol = unsafe { *permissions.send().get_unchecked(sender_index) } as usize;

        let destination_index = (frame.destination as usize * MG + global_protocol)
            * usize::from(destination_in_valid_range);
        let destination_protocol =
            unsafe { *permissions.receive().get_unchecked(destination_index) };

        let provider = unsafe { *permissions.provider().get_unchecked(global_protocol) };
        let can_send = sender == provider || frame.destination == provider;

        let is_valid =
            u8::from(destination_protocol != 0 && destination_not_equal_sender && can_send);
        let final_destination = is_valid * frame.destination;

        // Устанавливаем актуальное значение
        frame.sender = sender;
        frame.destination = final_destination;
        frame.protocol = destination_protocol;
    }

    #[inline(always)]
    pub fn send_to(read: &[UntypedFrame], write: &mut [UntypedFrame]) {
        let len = core::cmp::min(read.len(), write.len());
        write[..len].clone_from_slice(&read[..len]);
    }

    #[inline(always)]
    pub fn prepare_and_send_to<const MG: usize, const MS: usize>(
        permissions: &PermissionTable<MG, MS>,
        range: SubscriberRange,
        sender: u8,
        read: &[UntypedFrame],
        write: &mut [UntypedFrame],
    ) {
        let len = core::cmp::min(read.len(), write.len());
        write[..len].clone_from_slice(&read[..len]);
        for frame in write {
            Self::prepare_single_frame(permissions, range, sender, frame);
        }
    }
}

impl<S, const MM: usize, const MG: usize, const MS: usize, const C: usize>
    InstructionSet<S, MM, MG, MS, C> for Batch<C>
where
    S: Subscriber,
{
    #[inline(always)]
    fn send_exactly(read: &[UntypedFrame; C], write: &mut [UntypedFrame; C]) {
        Self::send_to(read, write);
    }

    #[inline(always)]
    fn send_remainder(read: &[UntypedFrame], write: &mut [UntypedFrame]) {
        Self::send_to(read, write);
    }

    #[inline(always)]
    fn prepare_and_send_exactly(
        permissions: &PermissionTable<MG, MS>,
        range: SubscriberRange,
        sender: u8,
        read: &[UntypedFrame; C],
        write: &mut [UntypedFrame; C],
    ) {
        Self::prepare_and_send_to(permissions, range, sender, read, write);
    }

    #[inline(always)]
    fn prepare_and_send_remainder(
        permissions: &PermissionTable<MG, MS>,
        range: SubscriberRange,
        sender: u8,
        read: &[UntypedFrame],
        write: &mut [UntypedFrame],
    ) {
        Self::prepare_and_send_to(permissions, range, sender, read, write);
    }
}

impl<S, const MM: usize, const MG: usize, const MS: usize, const C: usize>
    InstructionRunner<S, MM, MG, MS, C> for Batch<C>
where
    S: Subscriber,
{
    #[inline(always)]
    fn prepare_and_send_chunk_to_unknown(
        data: &mut PipelineData<S, MM, MG, MS>,
        sender: u8,
        chunk: &mut [UntypedFrame; C],
    ) {
        for frame in chunk {
            Self::prepare_single_frame(data.permissions, data.subscriber_range, sender, frame);
            let mut buffer = data.memory.get_mut_inc_buf(frame.destination as usize);
            buffer.write_slice_mut(1)[0] = *frame;

            unsafe {
                // Инкрементируем count если destination не равен 0
                // Это нужно чтобы все сообщения с destination == 0 отправлялись в мусорку (/dev/null)
                buffer.add_count(u32::from(frame.destination != 0));
                //buffer.set_count((buffer.count() + 1) * u32::from(frame.destination != 0));
            }
        }
    }

    #[inline(always)]
    fn prepare_and_send_direct_slice(
        data: &mut PipelineData<S, MM, MG, MS>,
        sender: u8,
        frames: &mut [UntypedFrame],
    ) {
        let (chunks, remainder) = frames.as_chunks_mut::<C>();
        for chunk in chunks {
            Self::prepare_and_send_chunk_to_unknown(data, sender, chunk);
        }

        //TODO: fix
        for frame in remainder {
            Self::prepare_single_frame(data.permissions, data.subscriber_range, sender, frame);
            let mut buffer = data.memory.get_mut_inc_buf(frame.destination as usize);
            buffer.write_slice_mut(1)[0] = *frame;

            unsafe {
                // Инкрементируем count если destination не равен 0
                // Это нужно чтобы все сообщения с destination == 0 отправлялись в мусорку (/dev/null)
                buffer.add_count(u32::from(frame.destination != 0));
                //buffer.set_count((buffer.count() + 1) * u32::from(frame.destination != 0));
            }
        }
    }
}

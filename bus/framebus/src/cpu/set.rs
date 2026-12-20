use framebus_core::Subscriber;

use super::Slice;
use crate::{
    core::UntypedFrame,
    cpu::{Pipeline, PipelineData},
    permissions::PermissionTable,
    sys::SubscriberRange,
};

pub trait InstructionSet<
    S,
    const MM: usize,
    const MG: usize,
    const MS: usize,
    const CHUNK_SIZE: usize,
>: Sized where
    S: Subscriber,
{
    /// Пишет сообщения в слайс с заданным размером
    fn send_exactly(read: &[UntypedFrame; CHUNK_SIZE], write: &mut [UntypedFrame; CHUNK_SIZE]);

    /// Пишет остаток сообщений в указанный слайс
    fn send_remainder(read: &[UntypedFrame], write: &mut [UntypedFrame]);

    /// Подготавливает сообщения и пишет в слайс с заданным размером
    fn prepare_and_send_exactly(
        permissions: &PermissionTable<MG, MS>,
        range: SubscriberRange,
        sender: u8,
        read: &[UntypedFrame; CHUNK_SIZE],
        write: &mut [UntypedFrame; CHUNK_SIZE],
    );

    /// Подготавливает и пишет остаток сообщений в указанный слайс
    fn prepare_and_send_remainder(
        permissions: &PermissionTable<MG, MS>,
        range: SubscriberRange,
        sender: u8,
        read: &[UntypedFrame],
        write: &mut [UntypedFrame],
    );

    /// Подготавливает и пишет остаток сообщений в глобальный буфер
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "bus::prepare_batches", level = "trace")
    )]
    #[inline(always)]
    fn prepare_batches(subscribers: &[u8], data: &mut PipelineData<S, MM, MG, MS>) {
        for sender in subscribers.iter().copied() {
            let sub_data = &mut data.memory.subscribers[sender as usize];
            let mut buffer = sub_data.outgoing_mut();

            let write = data.memory.frames.reserve_slice(buffer.count() as usize);
            let read = buffer.read_slice();

            Self::slices_prepare_and_send(
                data.permissions,
                data.subscriber_range,
                sender,
                read,
                write,
            );

            buffer.clear();
        }
    }

    /// Читает сообщения из глобального буфера и пишет их в буферы подписчиков
    #[cfg_attr(
        feature = "tracing",
        tracing::instrument(skip_all, name = "bus::send_batches", level = "trace")
    )]
    #[inline(always)]
    fn send_batches(
        pipeline: &mut Pipeline<S, MM, MG, MS>,
        data: &mut PipelineData<S, MM, MG, MS>,
    ) {
        for id in data.subscriber_range {
            let Slice { count, offset } = pipeline.batch[id.as_usize()];
            pipeline.batch[id.as_usize()].count = 0;
            let read = data.memory.frames.slice(count, offset);
            let sub_data = &mut data.memory.subscribers[id.as_usize()];
            let mut buffer = sub_data.incoming_mut();
            let write = buffer.write_slice_mut(u32::from(count));
            Self::slices_send(read, write);
            // SAFETY: TODO
            unsafe {
                buffer.add_count(u32::from(count));
            }
        }
    }

    /// Делит оба слайса на равные чанки и передает их в `InstructionSet::send_exaclty`.
    /// Остаток предается в `InstructionSet::send_remainder`
    #[inline(always)]
    fn slices_send(read: &[UntypedFrame], write: &mut [UntypedFrame]) {
        let (read_chunks, read_remainder) = read.as_chunks::<CHUNK_SIZE>();
        let (write_chunks, write_remainder) = write.as_chunks_mut::<CHUNK_SIZE>();

        for (read_chunk, write_chunk) in read_chunks.iter().zip(write_chunks) {
            Self::send_exactly(read_chunk, write_chunk);
        }

        Self::send_remainder(read_remainder, write_remainder);
    }

    /// Делит оба слайса на равные чанки и передает их в `InstructionSet::prepare_and_send_exaclty`.
    /// Остаток предается в `InstructionSet::prepare_and_send_remainder`.
    #[inline(always)]
    fn slices_prepare_and_send(
        permissions: &PermissionTable<MG, MS>,
        range: SubscriberRange,
        sender: u8,
        read: &[UntypedFrame],
        write: &mut [UntypedFrame],
    ) {
        let (read_chunks, read_remainder) = read.as_chunks::<CHUNK_SIZE>();
        let (write_chunks, write_remainder) = write.as_chunks_mut::<CHUNK_SIZE>();

        for (read_chunk, write_chunk) in read_chunks.iter().zip(write_chunks) {
            Self::prepare_and_send_exactly(permissions, range, sender, read_chunk, write_chunk);
        }

        Self::prepare_and_send_remainder(
            permissions,
            range,
            sender,
            read_remainder,
            write_remainder,
        );
    }
}

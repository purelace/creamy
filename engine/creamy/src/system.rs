use alloc::boxed::Box;
use core::hint::unreachable_unchecked;

use creamy_engine_core::{
    Runtime,
    bus::core::{KeyName, SubscriberId, buffer::DynOutBuf},
    manifest::Package,
};
use creamy_sdk::{
    ProtocolId, Sender,
    api::{Panic, Plugin},
    frame::Metadata,
    state::PluginState,
    stream::ReaderError,
};
use smol_str::SmolStr;

use crate::{
    generated::{
        dispatcher::{Dispatcher, FrameHandler},
        system::{
            ConsumerAppeared, ConsumerDisappeared, Log, LogType, ProtocolDeclared,
            ProtocolUndeclared,
        },
    },
    plugin::{PluginData, PluginType},
};

impl<R: Runtime, P: Plugin, const MS: usize> KeyName<PluginData<R, P, MS>> for System<MS> {
    type Output = PluginState<System<MS>>;
    type Value = (Package, Self::Output);

    fn wrap(value: Self::Value) -> PluginData<R, P, MS> {
        PluginData {
            manifest: value.0,
            kind: PluginType::System(value.1),
        }
    }

    #[inline]
    unsafe fn extract(input: PluginData<R, P, MS>) -> Self::Output {
        unsafe {
            match input.kind {
                PluginType::System(system) => system,
                _ => unreachable_unchecked(),
            }
        }
    }

    #[inline]
    unsafe fn extract_ref(input: &PluginData<R, P, MS>) -> &Self::Output {
        unsafe {
            match &input.kind {
                PluginType::System(system) => system,
                _ => unreachable_unchecked(),
            }
        }
    }

    #[inline]
    unsafe fn extract_mut(input: &mut PluginData<R, P, MS>) -> &mut Self::Output {
        unsafe {
            match &mut input.kind {
                PluginType::System(system) => system,
                _ => unreachable_unchecked(),
            }
        }
    }
}

pub struct System<const MS: usize> {
    // TODO: Maybe don't using it?
    out: DynOutBuf,
    names: Box<[SmolStr; MS]>,
    plugins: u8,
    sender: Sender<Panic>,
    metadata: Metadata,
}

impl<const MS: usize> Plugin for System<MS> {
    type CustomData = DynOutBuf;
    type Delegate = Dispatcher<Self>;
    type OnOverflow = Panic;

    fn init(sender: Sender<Self::OnOverflow>, out: Self::CustomData) -> Option<Self> {
        let mut buffer: Box<[SmolStr; MS]> = unsafe { Box::new_zeroed().assume_init() };
        buffer.fill(SmolStr::default());

        Some(Self {
            out,
            names: buffer,
            plugins: 1, // System plugin itself
            sender,
            metadata: Metadata::DEFAULT,
        })
    }

    fn sender(&mut self) -> &mut Sender<Self::OnOverflow> {
        &mut self.sender
    }
}

impl<const MS: usize> System<MS> {
    const ARRAY_OFFSET: usize = 2;

    pub fn get_plugin_name(&self, id: SubscriberId) -> &str {
        self.names[id.as_usize() - Self::ARRAY_OFFSET].as_str()
    }

    pub fn add_plugin_name(&mut self, id: SubscriberId, name: impl Into<SmolStr>) {
        // Subtract 2 because 0 is invalid and we omit the system plugin itself.
        self.names[id.as_usize() - Self::ARRAY_OFFSET] = name.into();
        self.plugins += 1;
    }

    pub fn remove_plugin_name(&mut self, id: SubscriberId) {
        self.names[id.as_usize() - Self::ARRAY_OFFSET] = SmolStr::default();
        self.plugins -= 1;
    }

    pub fn send_protocol_declared(
        &mut self,
        provider: SubscriberId,
        protocol: ProtocolId,
        consumer: SubscriberId,
    ) {
        log::debug!(
            "Protocol `{protocol}` declared for `{}@{consumer}`",
            self.get_plugin_name(consumer),
        );

        assert!(
            self.out.send(
                &ProtocolDeclared::PREPARED
                    .with_destination(consumer)
                    .with_provider(provider.as_u8())
                    .with_protocol_id(protocol.as_u8())
            )
        );
    }

    pub fn send_protocol_undeclared(
        &mut self,
        provider: SubscriberId,
        protocol: ProtocolId,
        consumer: SubscriberId,
    ) {
        log::debug!("Protocol '{protocol}' undeclared");
        assert!(
            self.out.send(
                &ProtocolUndeclared::PREPARED
                    .with_destination(consumer)
                    .with_protocol_id(protocol.as_u8())
                    .with_provider(provider.as_u8())
            )
        );
    }

    pub fn send_consumer_appeared(
        &mut self,
        provider: SubscriberId,
        protocol: ProtocolId,
        consumer: SubscriberId,
    ) {
        log::debug!(
            "Consumer '{}@{consumer}' appeared",
            self.get_plugin_name(consumer)
        );

        assert!(
            self.out.send(
                &ConsumerAppeared::PREPARED
                    .with_destination(provider)
                    .with_protocol_id(protocol.as_u8())
                    .with_consumer_id(consumer.as_u8())
            )
        );
    }

    pub fn send_consumer_disappeared(
        &mut self,
        provider: SubscriberId,
        protocol: ProtocolId,
        consumer: SubscriberId,
    ) {
        log::debug!(
            "Consumer `{}@{consumer}` disappeared",
            self.get_plugin_name(consumer)
        );
        assert!(
            self.out.send(
                &ConsumerDisappeared::PREPARED
                    .with_destination(provider)
                    .with_protocol_id(protocol.as_u8())
                    .with_consumer_id(consumer.as_u8())
            )
        );
    }
}

impl<const MS: usize> FrameHandler for System<MS> {
    fn store_metadata(&mut self, metadata: Metadata) {
        self.metadata = metadata;
    }

    fn handle_log(&mut self, frame: Log) {
        let content = match str::from_utf8(frame.content.as_slice()) {
            Ok(str) => str,
            Err(error) => {
                log::error!("{error}");
                return;
            }
        };
        let target = &self.names[self.metadata.sender.as_usize() - Self::ARRAY_OFFSET];

        match frame.kind {
            LogType::Debug => log::debug!(target: target, "{content}"),
            LogType::Info => log::info!(target: target, "{content}"),
            LogType::Warning => log::warn!(target:target, "{content}"),
            LogType::Error => log::error!(target: target, "{content}"),
        }
    }

    fn handle_reader_error(&mut self, error: ReaderError) {
        //TODO: don't tick the stream if an error is happened
        log::error!("{error}");
    }
}

use alloc::boxed::Box;
use core::ops::{Deref, DerefMut};

use framebus_core::{
    Subscriber,
    buffer::{DynIncBuf, DynOutBuf},
};

use crate::{
    Sender,
    api::{DispatchDelegate, Plugin},
    generated::{
        dispatcher::{Dispatcher, MessageHandler},
        system::{ConsumerAppeared, ConsumerDisappeared},
    },
    message::UntypedMessage,
    system::{ProtocolDeclared, ProtocolUndeclared},
    table::Table,
};

pub struct PluginState<P: Plugin> {
    inc: DynIncBuf,
    table: Box<Table>,
    plugin: P,
    delegate: P::Delegate,
}

impl<P: Plugin> Deref for PluginState<P> {
    type Target = P;

    fn deref(&self) -> &Self::Target {
        &self.plugin
    }
}

impl<P: Plugin> DerefMut for PluginState<P> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.plugin
    }
}

impl<P: Plugin> Subscriber for PluginState<P> {
    fn notify(&mut self) {
        self.notify();
    }
}

impl<P: Plugin> PluginState<P> {
    #[must_use]
    pub fn new(inc: DynIncBuf, out: DynOutBuf, data: P::CustomData) -> Option<Self> {
        let table = Box::new(Table::EMPTY);
        let ptr = core::ptr::from_ref(table.as_ref());
        let handler = P::OnOverflow::default();
        let sender = Sender::new(out, ptr, handler);

        let plugin = P::init(sender, data)?;
        Some(Self {
            inc,
            table,
            plugin,
            delegate: P::Delegate::default(),
        })
    }

    pub fn notify(&mut self) {
        const HEADER_MASK: u32 = 0x00_FF_00_FF;
        self.plugin.sender().flush();
        while let Some(message) = self.inc.pop() {
            let dispatch_value = {
                let message: &UntypedMessage = &message;
                (u32::from(message.protocol) << 16 | u32::from(message.kind)) & HEADER_MASK
            };
            Dispatcher::dispatch_message(&mut Dispatcher::default(), dispatch_value, message, self);
        }
        self.plugin.notify();
    }
}

impl<P: Plugin> MessageHandler for PluginState<P> {
    fn handle_protocol_declared(&mut self, message: ProtocolDeclared) {
        self.table.add(message.protocol_id, message.provider);
        P::Delegate::handle_on_protocol_enabled_event(message.protocol_id, &mut self.plugin);
    }

    fn handle_protocol_undeclared(&mut self, message: ProtocolUndeclared) {
        self.table.remove(message.protocol_id, message.provider);
        P::Delegate::handle_on_protocol_disabled_event(message.protocol_id, &mut self.plugin);
    }

    fn handle_consumer_appeared(&mut self, message: ConsumerAppeared) {
        self.table.add(message.protocol_id, message.consumer_id);
    }

    fn handle_consumer_disappeared(&mut self, message: ConsumerDisappeared) {
        self.table.remove(message.protocol_id, message.consumer_id);
    }

    fn handle_unknown_message(&mut self, dispatch_value: u32, message: UntypedMessage) {
        self.delegate
            .dispatch_message(dispatch_value, message, &mut self.plugin);
    }
}

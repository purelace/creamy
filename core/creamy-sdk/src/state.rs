use alloc::boxed::Box;
use core::{
    cell::UnsafeCell,
    mem::ManuallyDrop,
    ops::{Deref, DerefMut},
    ptr::NonNull,
};

use framebus_core::{
    Subscriber,
    buffer::{DynIncBuf, DynOutBuf},
};

use crate::{
    Sender,
    api::{DispatchDelegate, Plugin},
    frame::UntypedFrame,
    generated::{
        dispatcher::{Dispatcher, FrameHandler},
        system::{ConsumerAppeared, ConsumerDisappeared},
    },
    system::{ProtocolDeclared, ProtocolUndeclared},
    table::Table,
};

pub struct PluginState<P: Plugin> {
    plugin: ManuallyDrop<P>,
    delegate: P::Delegate,
    inc: DynIncBuf,
    table: NonNull<UnsafeCell<Table>>,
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
        let table_ptr = Box::into_raw(Box::new(UnsafeCell::new(Table::EMPTY)));
        let handler = P::OnOverflow::default();
        let sender = Sender::new(out, UnsafeCell::raw_get(table_ptr.cast_const()), handler);

        let plugin = P::init(sender, data)?;
        Some(Self {
            plugin: ManuallyDrop::new(plugin),
            delegate: P::Delegate::default(),
            inc,
            table: unsafe { NonNull::new_unchecked(table_ptr) },
        })
    }

    pub fn notify(&mut self) {
        const HEADER_MASK: u32 = 0x00_FF_00_FF;
        self.plugin.sender().flush();
        while let Some(frame) = self.inc.pop() {
            let dispatch_value = {
                let frame: &UntypedFrame = &frame;
                (u32::from(frame.protocol) << 16 | u32::from(frame.kind)) & HEADER_MASK
            };
            Dispatcher::dispatch_frame(&mut Dispatcher::default(), dispatch_value, frame, self);
        }
        self.plugin.notify();
    }

    #[inline]
    const fn table(&mut self) -> &mut Table {
        unsafe { self.table.as_mut().get_mut() }
    }
}

impl<P: Plugin> FrameHandler for PluginState<P> {
    fn handle_protocol_declared(&mut self, frame: ProtocolDeclared) {
        self.table().add(frame.protocol_id, frame.provider);
        P::Delegate::handle_on_protocol_enabled_event(frame.protocol_id, &mut self.plugin);
    }

    fn handle_protocol_undeclared(&mut self, frame: ProtocolUndeclared) {
        self.table().remove(frame.protocol_id, frame.provider);
        P::Delegate::handle_on_protocol_disabled_event(frame.protocol_id, &mut self.plugin);
    }

    fn handle_consumer_appeared(&mut self, frame: ConsumerAppeared) {
        self.table().add(frame.protocol_id, frame.consumer_id);
    }

    fn handle_consumer_disappeared(&mut self, frame: ConsumerDisappeared) {
        self.table().remove(frame.protocol_id, frame.consumer_id);
    }

    fn handle_unknown_frame(&mut self, dispatch_value: u32, frame: UntypedFrame) {
        self.delegate
            .dispatch_frame(dispatch_value, frame, &mut self.plugin);
    }
}

impl<P: Plugin> Drop for PluginState<P> {
    fn drop(&mut self) {
        unsafe {
            ManuallyDrop::drop(&mut self.plugin);
            drop(Box::from_non_null(self.table));
        }
    }
}

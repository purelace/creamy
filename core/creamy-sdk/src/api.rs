use alloc::{boxed::Box, vec::Vec};

use framebus_core::{UntypedMessage, buffer::DynOutBuf};

use crate::Sender;

mod private {
    pub trait Sealed {}
}

pub trait OverflowHandler: private::Sealed + Default {
    fn flush(&mut self, out: &mut DynOutBuf);
    fn handle(&mut self, message: UntypedMessage);
}

#[derive(Default, Clone)]
pub struct Panic;
impl private::Sealed for Panic {}
impl OverflowHandler for Panic {
    fn flush(&mut self, _: &mut DynOutBuf) {}
    #[cold]
    #[inline(never)]
    fn handle(&mut self, _: UntypedMessage) {
        panic!("outgoing buffer overflow");
    }
}

#[derive(Default, Clone)]
pub struct Cache {
    inner: Vec<UntypedMessage>,
}

impl private::Sealed for Cache {}
impl OverflowHandler for Cache {
    fn flush(&mut self, out: &mut DynOutBuf) {
        self.inner.retain(|m| out.send(m));
    }

    fn handle(&mut self, message: UntypedMessage) {
        self.inner.push(message);
    }
}

#[derive(Default, Clone)]
pub struct Ignore;
impl private::Sealed for Ignore {}
impl OverflowHandler for Ignore {
    fn flush(&mut self, _: &mut DynOutBuf) {}
    fn handle(&mut self, _: UntypedMessage) {}
}

pub trait Plugin: Sized + 'static {
    type CustomData;
    type Delegate: DispatchDelegate<Handler = Self>;
    type OnOverflow: OverflowHandler;
    fn init(sender: Sender<Self::OnOverflow>, data: Self::CustomData) -> Option<Self>;
    fn sender(&mut self) -> &mut Sender<Self::OnOverflow>;
    fn notify(&mut self) {}
}

pub trait DispatchDelegate: Default {
    type Handler;
    fn dispatch_message(
        &mut self,
        dispatch_value: u32,
        message: UntypedMessage,
        handler: &mut Self::Handler,
    );
    fn handle_on_protocol_enabled_event(protocol_id: u8, handler: &mut Self::Handler);
    fn handle_on_protocol_disabled_event(protocol_id: u8, handler: &mut Self::Handler);
}

#[derive(Default)]
pub struct BoxDelegate<D>(pub D);
impl<T, D> DispatchDelegate for BoxDelegate<D>
where
    T: Plugin,
    D: DispatchDelegate<Handler = T>,
{
    type Handler = Box<T>;

    fn dispatch_message(
        &mut self,
        dispatch_value: u32,
        message: UntypedMessage,
        handler: &mut Self::Handler,
    ) {
        self.0
            .dispatch_message(dispatch_value, message, handler.as_mut());
    }

    fn handle_on_protocol_enabled_event(protocol_id: u8, handler: &mut Self::Handler) {
        D::handle_on_protocol_enabled_event(protocol_id, handler.as_mut());
    }

    fn handle_on_protocol_disabled_event(protocol_id: u8, handler: &mut Self::Handler) {
        D::handle_on_protocol_disabled_event(protocol_id, handler.as_mut());
    }
}

impl<T: Plugin> Plugin for Box<T> {
    type CustomData = T::CustomData;
    type Delegate = BoxDelegate<T::Delegate>;
    type OnOverflow = T::OnOverflow;

    fn init(sender: Sender<Self::OnOverflow>, data: Self::CustomData) -> Option<Self> {
        T::init(sender, data).map(Box::new)
    }

    fn sender(&mut self) -> &mut Sender<Self::OnOverflow> {
        self.as_mut().sender()
    }
}

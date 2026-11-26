#![no_std]

use creamy_sdk::{
    Sender,
    api::{Panic, Plugin},
};
use creamy_sdk_wasm::declare_plugin;

use self::generated::dispatcher::{Dispatcher, MessageHandler};

include!(concat!(env!("OUT_DIR"), "/empty_consumer.rs"));

declare_plugin!(EmptyPlugin);

struct EmptyPlugin(Sender<Panic>);

impl Plugin for EmptyPlugin {
    type CustomData = ();
    type Delegate = Dispatcher<Self>;
    type OnOverflow = Panic;
    fn init(sender: Sender<Self::OnOverflow>, _: Self::CustomData) -> Option<Self> {
        Some(Self(sender))
    }

    fn sender(&mut self) -> &mut Sender<Self::OnOverflow> {
        &mut self.0
    }
}

impl MessageHandler for EmptyPlugin {}

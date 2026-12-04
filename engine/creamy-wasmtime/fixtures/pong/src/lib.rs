#![no_std]

use creamy_sdk::{
    api::{Panic, Plugin},
    message::Metadata,
};
use creamy_sdk_wasm::declare_plugin;

use self::generated::{
    dispatcher::{Dispatcher, MessageHandler},
    ping::{Ping, Pong},
};

include!(concat!(env!("OUT_DIR"), "/pong.rs"));
declare_plugin!(PongPlugin);

type Sender = creamy_sdk::Sender<Panic>;

struct PongPlugin {
    sender: Sender,
    metadata: Metadata,
}

impl Plugin for PongPlugin {
    type CustomData = ();
    type Delegate = Dispatcher<Self>;
    type OnOverflow = Panic;

    fn init(sender: Sender, _: Self::CustomData) -> Option<Self> {
        Some(Self {
            sender,
            metadata: Metadata::DEFAULT,
        })
    }

    fn sender(&mut self) -> &mut Sender {
        &mut self.sender
    }
}

impl MessageHandler for PongPlugin {
    fn store_metadata(&mut self, metadata: Metadata) {
        self.metadata = metadata;
    }

    fn handle_ping(&mut self, message: Ping) {
        self.sender.send_to(
            Pong {
                serial: message.serial,
            },
            &[self.metadata.src],
        );
    }

    fn handle_pong(&mut self, message: Pong) {
        self.sender.send_to(
            Ping {
                serial: message.serial,
            },
            &[self.metadata.src],
        );
    }
}

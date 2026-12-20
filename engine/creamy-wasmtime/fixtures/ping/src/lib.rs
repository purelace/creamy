#![no_std]

include!(concat!(env!("OUT_DIR"), "/ping.rs"));

use creamy_sdk::{
    Sender,
    api::{Panic, Plugin},
    frame::Metadata,
};
use creamy_sdk_wasm::{declare_plugin, error, info, warn};

use self::generated::{
    dispatcher::{Dispatcher, FrameHandler},
    ping::{Ping, Pong},
};

declare_plugin!(PingPlugin);

struct PingPlugin {
    sender: Sender<Panic>,
    metadata: Metadata,
}

impl Plugin for PingPlugin {
    type CustomData = ();
    type Delegate = Dispatcher<Self>;
    type OnOverflow = Panic;

    fn init(sender: Sender<Panic>, _: Self::CustomData) -> Option<Self> {
        info!("Hello, World!");
        warn!("Дарова, заебал!");
        error!("Как дела?");
        Some(Self {
            sender,
            metadata: Metadata::DEFAULT,
        })
    }

    fn sender(&mut self) -> &mut Sender<Self::OnOverflow> {
        &mut self.sender
    }

    fn notify(&mut self) {
        info!("Йо-йо-йо 1-4-8-3 да 3-6-9, Альбукерке жжёт, чё-кого, сучара, жди сигнала");
    }
}

impl FrameHandler for PingPlugin {
    fn store_metadata(&mut self, metadata: Metadata) {
        self.metadata = metadata;
    }

    fn handle_ping(&mut self, frame: Ping) {
        self.sender.send_to(
            Pong {
                serial: frame.serial,
            },
            &[self.metadata.sender],
        );
    }

    fn handle_pong(&mut self, frame: Pong) {
        self.sender.send_to(
            Ping {
                serial: frame.serial,
            },
            &[self.metadata.sender],
        );
    }
}

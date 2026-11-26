#![no_std]

include!(concat!(env!("OUT_DIR"), "/ping.rs"));

use creamy_sdk::{
    Sender,
    api::{Panic, Plugin},
};
use creamy_sdk_wasm::{declare_plugin, error, info, warn};

use self::generated::{
    dispatcher::{Dispatcher, MessageHandler},
    ping::{Ping, Pong},
};

declare_plugin!(PingPlugin);

struct PingPlugin {
    sender: Sender<Panic>,
}

impl Plugin for PingPlugin {
    type CustomData = ();
    type Delegate = Dispatcher<Self>;
    type OnOverflow = Panic;

    fn init(sender: Sender<Panic>, _: Self::CustomData) -> Option<Self> {
        info!("Hello, World!");
        warn!("Дарова, заебал!");
        error!("Как дела?");
        Some(Self { sender })
    }

    fn sender(&mut self) -> &mut Sender<Self::OnOverflow> {
        &mut self.sender
    }

    fn notify(&mut self) {
        info!("Йо-йо-йо 1-4-8-3 да 3-6-9, Альбукерке жжёт, чё-кого, сучара, жди сигнала");
    }
}

impl MessageHandler for PingPlugin {
    fn handle_ping(&mut self, message: Ping) {
        assert!(
            self.sender.send_to(
                &Pong::PREPARED
                    .with_dst(message.src)
                    .with_serial(message.serial),
            )
        );
    }

    fn handle_pong(&mut self, message: Pong) {
        assert!(
            self.sender.send_to(
                &Ping::PREPARED
                    .with_dst(message.src)
                    .with_serial(message.serial),
            )
        );
    }
}

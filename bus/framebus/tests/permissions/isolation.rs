use framebus::{
    define_bus,
    permissions::{ProtocolConsumer, ProtocolDirection, ProvidedProtocol},
};
use framebus_core::{
    ProtocolId, Subscriber, SubscriberId, impl_typed_message, message::cast_message, subscribers,
};

define_bus! {
    max_messages: 1024,
    max_protocols: 32,
    max_subscribers: 32,
}

impl_typed_message!(Ping { serial: u32 });
impl_typed_message!(Pong { serial: u32 });

const ONE: SubscriberId = SubscriberId::new_u8(1).unwrap();
const PROTOCOL: ProtocolId = ProtocolId::new_u8(30).unwrap();
const PING: u8 = 1;

#[derive(Debug)]
struct DedicatedServer {
    inc: IncBuf,
    out: OutBuf,
}

impl DedicatedServer {
    const fn new(inc: IncBuf, out: OutBuf) -> Self {
        Self { inc, out }
    }
}

impl Subscriber for DedicatedServer {
    fn notify(&mut self) {
        while let Some(message) = self.inc.pop() {
            assert_eq!(message.kind, PING);
            assert_eq!(message.protocol, PROTOCOL.as_u8());

            let ping: Ping = cast_message(message);
            self.out.send(Pong {
                dst: ping.src,
                protocol: PROTOCOL,
                src: ONE,
                kind: PING,
                serial: ping.serial,
            });
        }
    }
}

#[derive(Debug)]
struct Client {
    inc: IncBuf,
    out: OutBuf,
    serial: u32,
    last_pong: Option<Pong>,
}

impl Client {
    const fn new(inc: IncBuf, out: OutBuf) -> Self {
        Self {
            inc,
            out,
            serial: 0,
            last_pong: None,
        }
    }

    fn send_ping(&mut self, to: SubscriberId) {
        self.out.send(Ping {
            dst: to,
            protocol: PROTOCOL,
            src: ONE,
            kind: PING,
            serial: self.serial,
        });
        self.serial += 1;
    }
}

impl Subscriber for Client {
    fn notify(&mut self) {
        while let Some(message) = self.inc.pop() {
            assert_eq!(message.src, 1);
            assert_eq!(message.kind, PING);
            assert_eq!(message.protocol, PROTOCOL.as_u8());

            let pong: Pong = cast_message(message);
            println!("[Client {}] Ping-Pong {}", pong.dst, pong.serial);
            self.last_pong = Some(pong);
        }
    }
}

subscribers! {
    Subscribers,
    Server => DedicatedServer,
    Client => Client,
}

impl Subscribers {
    const fn as_client(&self) -> &Client {
        match self {
            Subscribers::Server(_) => unreachable!(),
            Subscribers::Client(s) => s,
        }
    }

    const fn as_client_mut(&mut self) -> &mut Client {
        match self {
            Subscribers::Server(_) => unreachable!(),
            Subscribers::Client(s) => s,
        }
    }
}

fn send_ping_and_tick(
    bus: &mut MessageBus<Subscribers>,
    server: SubscriberId,
    client0: SubscriberId,
    client1: SubscriberId,
) {
    let client = bus.get_subscriber_mut(client0).unwrap().as_client_mut();
    client.send_ping(server);

    let client = bus.get_subscriber_mut(client1).unwrap().as_client_mut();
    client.send_ping(server);

    bus.full_tick();
}

fn assert_pong(
    bus: &MessageBus<Subscribers>,
    client0: SubscriberId,
    client1: SubscriberId,
    f: impl Fn(Option<&Pong>) -> bool,
) {
    let client = bus.get_subscriber(client0).unwrap().as_client();
    assert!(f(client.last_pong.as_ref()));

    let client = bus.get_subscriber(client1).unwrap().as_client();
    assert!(f(client.last_pong.as_ref()));
}

#[test]
#[ignore = "reason"]
fn isolation() -> Result<(), Box<dyn core::error::Error>> {
    let mut bus = MessageBus::<Subscribers>::default();
    let server = bus.add_subscriber(DedicatedServer::new)?;
    let client0 = bus.add_subscriber(Client::new)?;
    let client1 = bus.add_subscriber(Client::new)?;

    send_ping_and_tick(&mut bus, server, client0, client1);
    assert_pong(&bus, client0, client1, |p| p.is_none());

    let permissions = bus.permissions();
    let protocol = permissions
        .create_protocol(ProvidedProtocol {
            provider: server,
            local_protocol: PROTOCOL,
            direction: ProtocolDirection::Both,
        })
        .unwrap();

    permissions.create_permission(
        &protocol,
        ProtocolConsumer {
            consumer: client0,
            local_protocol: PROTOCOL,
        },
    );

    permissions.create_permission(
        &protocol,
        ProtocolConsumer {
            consumer: client1,
            local_protocol: PROTOCOL,
        },
    );

    send_ping_and_tick(&mut bus, server, client0, client1);
    assert_pong(&bus, client0, client1, |p| {
        p.is_some_and(|p| p.serial == 1 && p.src.as_u8() == 1)
    });

    let client = bus.get_subscriber_mut(client0).unwrap().as_client_mut();
    client.send_ping(client1);
    bus.full_tick();

    assert_pong(&bus, client0, client1, |p| {
        p.is_some_and(|p| p.serial == 1 && p.src.as_u8() == 1)
    });

    Ok(())
}

use framebus::{
    define_bus,
    key::Key,
    permissions::{ConsumeRequest, ProtocolDirection, ProvidedProtocol},
};
use framebus_core::{
    ProtocolId, Subscriber, SubscriberId, frame::cast_frame, impl_named_key, impl_typed_frame,
    subscribers,
};

define_bus! {
    max_frames: 1024,
    max_protocols: 32,
    max_subscribers: 32,
}

impl_typed_frame!(Ping { serial: u32 });
impl_typed_frame!(Pong { serial: u32 });

const ONE: SubscriberId = SubscriberId::new_u8(1).unwrap();
const PROTOCOL: ProtocolId = ProtocolId::new_u8(30).unwrap();
const PING: u8 = 1;

#[derive(Debug)]
struct Server {
    inc: IncBuf,
    out: OutBuf,
}

impl Server {
    const fn new(inc: IncBuf, out: OutBuf) -> Self {
        Self { inc, out }
    }
}

impl Subscriber for Server {
    fn notify(&mut self) {
        while let Some(frame) = self.inc.pop() {
            assert_eq!(frame.kind, PING);
            assert_eq!(frame.protocol, PROTOCOL.as_u8());

            let ping: Ping = cast_frame(frame);
            self.out.send(Pong {
                destination: ping.sender,
                protocol: PROTOCOL,
                sender: ONE,
                kind: PING,
                serial: ping.serial,
            });
        }
    }
}

#[derive(Debug)]
pub struct Client {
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
            destination: to,
            protocol: PROTOCOL,
            sender: ONE,
            kind: PING,
            serial: self.serial,
        });
        self.serial += 1;
    }
}

impl Subscriber for Client {
    fn notify(&mut self) {
        while let Some(frame) = self.inc.pop() {
            assert_eq!(frame.sender, 1);
            assert_eq!(frame.kind, PING);
            assert_eq!(frame.protocol, PROTOCOL.as_u8());

            let pong: Pong = cast_frame(frame);
            println!("[Client {}] Ping-Pong {}", pong.destination, pong.serial);
            self.last_pong = Some(pong);
        }
    }
}

subscribers! {
    Subscribers,
    Server => Server,
    Client => Client,
}

impl_named_key!(Client0 for Client => Subscribers::Client);
impl_named_key!(Client1 for Client => Subscribers::Client);
impl_named_key!(Self for Server => Subscribers::Server);

fn send_ping_and_tick(
    bus: &mut FrameBus<Subscribers>,
    server: &Key<Server>,
    client0: &Key<Client0>,
    client1: &Key<Client1>,
) {
    let client = bus.get_named_subscriber_mut(client0);
    client.send_ping(server.id());

    let client = bus.get_named_subscriber_mut(client1);
    client.send_ping(server.id());

    bus.full_tick();
}

fn assert_pong(
    bus: &FrameBus<Subscribers>,
    client0: &Key<Client0>,
    client1: &Key<Client1>,
    f: impl Fn(Option<&Pong>) -> bool,
) {
    let client = bus.get_named_subscriber(client0);
    assert!(f(client.last_pong.as_ref()));

    let client = bus.get_named_subscriber(client1);
    assert!(f(client.last_pong.as_ref()));
}

#[test]
fn isolation() -> Result<(), Box<dyn core::error::Error>> {
    let mut bus = FrameBus::<Subscribers>::default();
    let server = bus.add_named_subscriber::<Server>(Server::new)?;
    let client0 = bus.add_named_subscriber::<Client0>(Client::new)?;
    let client1 = bus.add_named_subscriber::<Client1>(Client::new)?;

    send_ping_and_tick(&mut bus, &server, &client0, &client1);
    assert_pong(&bus, &client0, &client1, |p| p.is_none());

    let permissions = bus.permissions();
    let protocol = permissions
        .create_protocol(ProvidedProtocol {
            provider: server.id(),
            local_protocol: PROTOCOL,
            direction: ProtocolDirection::Both,
        })
        .unwrap();

    let _ = permissions.set_permission(
        &protocol,
        ConsumeRequest {
            consumer: client0.id(),
            local_protocol: PROTOCOL,
        },
    );

    let _ = permissions.set_permission(
        &protocol,
        ConsumeRequest {
            consumer: client1.id(),
            local_protocol: PROTOCOL,
        },
    );

    send_ping_and_tick(&mut bus, &server, &client0, &client1);
    assert_pong(&bus, &client0, &client1, |p| {
        p.is_some_and(|p| p.serial == 1 && p.sender.as_u8() == 1)
    });

    let client = bus.get_named_subscriber_mut(&client0);
    client.send_ping(client1.id());
    bus.full_tick();

    assert_pong(&bus, &client0, &client1, |p| {
        p.is_some_and(|p| p.serial == 1 && p.sender.as_u8() == 1)
    });

    Ok(())
}

#[test]
fn unset_permission() -> Result<(), Box<dyn core::error::Error>> {
    let mut bus = FrameBus::<Subscribers>::default();
    let server = bus.add_named_subscriber::<Server>(Server::new)?;
    let client0 = bus.add_named_subscriber::<Client0>(Client::new)?;
    let client1 = bus.add_named_subscriber::<Client1>(Client::new)?;

    send_ping_and_tick(&mut bus, &server, &client0, &client1);
    assert_pong(&bus, &client0, &client1, |p| p.is_none());

    let permissions = bus.permissions();
    let protocol = permissions
        .create_protocol(ProvidedProtocol {
            provider: server.id(),
            local_protocol: PROTOCOL,
            direction: ProtocolDirection::Both,
        })
        .unwrap();

    let permission_client0 = permissions.set_permission(
        &protocol,
        ConsumeRequest {
            consumer: client0.id(),
            local_protocol: PROTOCOL,
        },
    );

    let permission_client1 = permissions.set_permission(
        &protocol,
        ConsumeRequest {
            consumer: client1.id(),
            local_protocol: PROTOCOL,
        },
    );

    send_ping_and_tick(&mut bus, &server, &client0, &client1);
    assert_pong(&bus, &client0, &client1, |p| {
        p.is_some_and(|p| p.serial == 1 && p.sender.as_u8() == 1)
    });

    bus.permissions().unset_permission(permission_client0);
    bus.permissions().unset_permission(permission_client1);

    send_ping_and_tick(&mut bus, &server, &client0, &client1);
    assert_pong(&bus, &client0, &client1, |p| {
        p.is_some_and(|p| p.serial == 1 && p.sender.as_u8() == 1)
    });

    Ok(())
}

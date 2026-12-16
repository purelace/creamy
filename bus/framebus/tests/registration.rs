mod general;

use std::collections::HashMap;

use framebus::{
    BusError,
    core::{ProtocolId, Subscriber, SubscriberId, UntypedMessage},
    define_bus,
    permissions::{ProtocolConsumer, ProtocolDirection, ProvidedProtocol},
};

use crate::general::EmptySubscriber;

define_bus! {
    max_messages: 1024,
    max_protocols: 32,
    max_subscribers: 32,
}

#[derive(Debug)]
struct DnsSubscriber {
    _inc: IncBuf,
    out: OutBuf,
    table: HashMap<u8, &'static str>,
}

impl From<DnsSubscriber> for Subscribers {
    fn from(val: DnsSubscriber) -> Self {
        Subscribers::Dns(val)
    }
}

impl DnsSubscriber {
    fn new(inc: IncBuf, out: OutBuf) -> Self {
        let mut table = HashMap::new();
        table.insert(2, "protocol_0");
        table.insert(3, "protocol_1");
        table.insert(4, "protocol_2");
        table.insert(5, "protocol_3");
        table.insert(6, "protocol_4");
        table.insert(7, "protocol_5");
        table.insert(8, "protocol_6");
        table.insert(9, "protocol_7");

        Self {
            _inc: inc,
            out,
            table,
        }
    }

    fn send_to(&mut self, id: SubscriberId) {
        let mut message = UntypedMessage {
            dst: id.as_u8(),
            protocol: 1,
            src: 0,
            kind: 0,
            payload: [0; 28],
        };

        let ident = self.table.get(&id.as_u8()).unwrap();
        let bytes = ident.as_bytes();
        message.payload[0] = bytes[0];
        message.payload[1] = bytes[1];
        message.payload[2] = bytes[2];
        message.payload[3] = bytes[3];
        message.payload[4] = bytes[4];
        message.payload[5] = bytes[5];
        message.payload[6] = bytes[6];
        message.payload[7] = bytes[7];
        message.payload[8] = bytes[8];
        message.payload[9] = bytes[9];

        assert!(self.out.send_many_iter_exact(std::iter::once(message)));
    }
}

impl Subscriber for DnsSubscriber {
    fn notify(&mut self) {}
}

#[derive(Debug)]
struct Resolver {
    inc: IncBuf,
    _out: OutBuf,
    get_ident: bool,
    ident: &'static str,
}

impl Resolver {
    const fn new(inc: IncBuf, out: OutBuf, ident: &'static str) -> Self {
        Self {
            inc,
            _out: out,
            get_ident: false,
            ident,
        }
    }
}

impl Subscriber for Resolver {
    fn notify(&mut self) {
        let Some(message) = self.inc.pop() else {
            return;
        };

        let ident = str::from_utf8(&message.payload[..10]).unwrap();
        assert_eq!(ident, self.ident);

        self.get_ident = true;

        self.inc.clear();
    }
}

#[derive(Debug)]
enum Subscribers {
    Dns(DnsSubscriber),
    Resolver(Resolver),
}

impl Subscriber for Subscribers {
    fn notify(&mut self) {
        match self {
            Subscribers::Dns(sub) => sub.notify(),
            Subscribers::Resolver(res) => res.notify(),
        }
    }
}

impl Subscribers {
    const fn dns_mut(&mut self) -> &mut DnsSubscriber {
        match self {
            Subscribers::Dns(s) => s,
            Subscribers::Resolver(_) => unreachable!(),
        }
    }

    const fn resolver(&self) -> &Resolver {
        match self {
            Subscribers::Resolver(res) => res,
            Subscribers::Dns(_) => unreachable!(),
        }
    }
}

const ONE: ProtocolId = ProtocolId::new_u8(1).unwrap();
#[test]
fn register_and_unregister() -> Result<(), Box<dyn std::error::Error>> {
    let mut bus = MessageBus::<Subscribers>::new();
    let dns_id = bus.add_subscriber(DnsSubscriber::new)?;

    let protocol = bus
        .permissions()
        .create_protocol(ProvidedProtocol {
            provider: dns_id,
            local_protocol: ONE,
            direction: ProtocolDirection::ProviderToConsumer,
        })
        .unwrap();

    macro_rules! add {
        ($ident: expr) => {{
            let id = bus.add_subscriber(|inc, out| {
                Subscribers::Resolver(Resolver::new(inc, out, $ident))
            })?;

            bus.permissions().create_permission(
                &protocol,
                ProtocolConsumer {
                    consumer: id,
                    local_protocol: ONE,
                },
            );

            id
        }};
    }

    let id0 = add!("protocol_0");
    let id1 = add!("protocol_1");
    let id2 = add!("protocol_2");
    let id3 = add!("protocol_3");
    let id4 = add!("protocol_4");
    let id5 = add!("protocol_5");
    let id6 = add!("protocol_6");
    let id7 = add!("protocol_7");

    let dns = bus.get_subscriber_mut(dns_id).unwrap().dns_mut();
    dns.send_to(id0);
    dns.send_to(id1);
    dns.send_to(id2);
    dns.send_to(id3);
    dns.send_to(id4);
    dns.send_to(id5);
    dns.send_to(id6);
    dns.send_to(id7);

    bus.full_tick();

    assert!(bus.remove_subscriber(id0)?.resolver().get_ident);
    assert!(bus.remove_subscriber(id1)?.resolver().get_ident);
    assert!(bus.remove_subscriber(id2)?.resolver().get_ident);
    assert!(bus.remove_subscriber(id3)?.resolver().get_ident);
    assert!(bus.remove_subscriber(id4)?.resolver().get_ident);
    assert!(bus.remove_subscriber(id5)?.resolver().get_ident);
    assert!(bus.remove_subscriber(id6)?.resolver().get_ident);
    assert!(bus.remove_subscriber(id7)?.resolver().get_ident);

    assert_eq!(bus.subscribers(), 1);

    Ok(())
}

#[test]
fn bus_exceed_error() -> Result<(), Box<dyn std::error::Error>> {
    let mut bus = MessageBus::<EmptySubscriber<MAX_MESSAGES>>::new();
    assert_eq!(bus.subscribers(), 0);

    for _ in 1..MAX_SUBSCRIBERS {
        bus.add_subscriber(EmptySubscriber::new)?;
    }
    assert_eq!(bus.subscribers(), MAX_SUBSCRIBERS as u8 - 1);

    assert_eq!(
        bus.add_subscriber(EmptySubscriber::new),
        Err(BusError::PoolExhausted {
            max: MAX_SUBSCRIBERS as u8
        })
    );

    Ok(())
}

#[test]
fn subscriber_remove() {
    let mut bus = MessageBus::<EmptySubscriber<MAX_MESSAGES>>::new();

    let ids = (1..MAX_SUBSCRIBERS)
        .map(|_| bus.add_subscriber(EmptySubscriber::new).unwrap())
        .collect::<Vec<_>>();

    bus.full_tick();

    for id in ids {
        assert!(bus.remove_subscriber(id).is_ok());
    }

    assert_eq!(bus.subscribers(), 0);
}

/*
#[test]
fn send_remove_request_twice() -> Result<(), Box<dyn std::error::Error>> {
    let mut bus =
        MessageBus::<Legacy, EmptyDriver, MAX_MESSAGES, EmptySubscriber>::new(EmptyDriver);
    let id = bus.add_subscriber(IncBuf::new(), OutBuf::new(), EmptySubscriber)?;

    assert!(bus.remove_subscriber(id).is_ok());
    let result = bus.remove_subscriber(id);
    assert!(result.is_err());
    assert_eq!(result.err().unwrap(), BusError::RequestAlreadySent);

    Ok(())
}*/

#[test]
fn remove_subscriber_with_incorrect_id() {
    let mut bus = MessageBus::<EmptySubscriber<MAX_MESSAGES>>::new();
    let result = bus.remove_subscriber(
        // SAFETY: 31 != 0
        unsafe { SubscriberId::new_unchecked(31) },
    );
    assert_eq!(result, Err(BusError::SubscriberNotRegistered));
}

#![allow(clippy::missing_errors_doc)]
#![allow(clippy::many_single_char_names)]

use framebus::{
    SubscriberLookupData,
    core::{Subscriber, UntypedMessage, subscribers},
    define_bus,
};

define_bus! {
    max_messages: 11000,
    max_protocols: 128,
    max_subscribers: 255,
}

type Bus<S> = MessageBus<S>;

#[derive(Debug)]
struct TestListener<const A: usize> {
    incoming: IncBuf,
    _outgoing: OutBuf,
    total_messages: usize,
}

impl<const A: usize> TestListener<A> {
    pub const fn new(incoming: IncBuf, outgoing: OutBuf) -> Self {
        Self {
            incoming,
            _outgoing: outgoing,
            total_messages: 0,
        }
    }
}

impl<const A: usize> Subscriber for TestListener<A> {
    fn notify(&mut self) {
        while let Some(message) = self.incoming.pop() {
            assert_eq!(message.dst, 2);
            assert_eq!(message.src, 1);
            assert_eq!(message.protocol, 10);
            assert_eq!(message.kind, 1);

            let [a, b, c, d] = message.payload[0..4].try_into().unwrap();
            let zeros: [u8; 20] = message.payload[4..24].try_into().unwrap();
            let [e, f, g, h] = message.payload[24..28].try_into().unwrap();

            assert_eq!(zeros, [0; 20]);
            assert_eq!(
                usize::from_le_bytes([a, b, c, d, e, f, g, h]),
                self.total_messages
            );

            self.total_messages += 1;
        }
    }
}

impl<const A: usize> Drop for TestListener<A> {
    fn drop(&mut self) {
        assert_eq!(self.total_messages, A);
    }
}

#[derive(Debug)]
struct TestSender<const A: usize> {
    _incoming: IncBuf,
    outgoing: OutBuf,
}

impl<const A: usize> TestSender<A> {
    pub const fn new(incoming: IncBuf, outgoing: OutBuf) -> Self {
        Self {
            _incoming: incoming,
            outgoing,
        }
    }
}

impl<const A: usize> Subscriber for TestSender<A> {
    fn notify(&mut self) {
        let iter = (0..A).map(|i| UntypedMessage {
            dst: 2,
            protocol: 10,
            src: 0,
            kind: 1,
            payload: {
                let [a, b, c, d, e, f, g, h] = i.to_le_bytes();
                [
                    a, b, c, d, 0, 0, 0, 0, //
                    0, 0, 0, 0, 0, 0, 0, 0, //
                    0, 0, 0, 0, 0, 0, 0, 0, //
                    e, f, g, h, //
                ]
            },
        });

        assert!(self.outgoing.send_many_iter_exact(iter));
    }
}

subscribers! {
    TSubs1,
    Sender => TestSender<1>,
    Listener => TestListener<1>,
}

subscribers! {
    TSubs13,
    Sender => TestSender<13>,
    Listener => TestListener<13>,
}

subscribers! {
    TSubs100,
    Sender => TestSender<100>,
    Listener => TestListener<100>,
}

subscribers! {
    TSubs1000,
    Sender => TestSender<1000>,
    Listener => TestListener<1000>,
}

subscribers! {
    TSubs10000,
    Sender => TestSender<10000>,
    Listener => TestListener<10000>,
}

#[test]
pub fn send_1_message() -> Result<(), Box<dyn std::error::Error>> {
    let mut bus = Bus::<TSubs1>::new();
    let sender_id = bus.add_subscriber(TestSender::new)?;
    let listener_id = bus.add_subscriber(TestListener::new)?;
    bus.set_permissions(
        listener_id,
        core::iter::once(SubscriberLookupData {
            consumer_protocol_id: 10,
            provider_protocol_id: 10,
            provider_id: sender_id,
        }),
    );
    bus.tick();
    bus.tick();

    Ok(())
}

#[test]
pub fn send_13_messages() -> Result<(), Box<dyn std::error::Error>> {
    let mut bus = Bus::<TSubs13>::new();
    let sender_id = bus.add_subscriber(TestSender::new)?;
    let listener_id = bus.add_subscriber(TestListener::new)?;
    bus.set_permissions(
        listener_id,
        core::iter::once(SubscriberLookupData {
            consumer_protocol_id: 10,
            provider_protocol_id: 10,
            provider_id: sender_id,
        }),
    );
    bus.tick();
    bus.tick();

    Ok(())
}

#[test]
pub fn send_100_messages() -> Result<(), Box<dyn std::error::Error>> {
    let mut bus = Bus::<TSubs100>::new();
    let sender_id = bus.add_subscriber(TestSender::new)?;
    let listener_id = bus.add_subscriber(TestListener::new)?;
    bus.set_permissions(
        listener_id,
        core::iter::once(SubscriberLookupData {
            consumer_protocol_id: 10,
            provider_protocol_id: 10,
            provider_id: sender_id,
        }),
    );
    bus.tick();
    bus.tick();

    Ok(())
}

#[test]
pub fn send_1k_messages() -> Result<(), Box<dyn std::error::Error>> {
    let mut bus = Bus::<TSubs1000>::new();
    let sender_id = bus.add_subscriber(TestSender::new)?;
    let listener_id = bus.add_subscriber(TestListener::new)?;
    bus.set_permissions(
        listener_id,
        core::iter::once(SubscriberLookupData {
            consumer_protocol_id: 10,
            provider_protocol_id: 10,
            provider_id: sender_id,
        }),
    );
    bus.tick();
    bus.tick();

    Ok(())
}

#[test]
pub fn send_10k_messages() -> Result<(), Box<dyn std::error::Error>> {
    let mut bus = Bus::<TSubs10000>::new();
    let sender_id = bus.add_subscriber(TestSender::new)?;
    let listener_id = bus.add_subscriber(TestListener::new)?;
    bus.set_permissions(
        listener_id,
        core::iter::once(SubscriberLookupData {
            consumer_protocol_id: 10,
            provider_protocol_id: 10,
            provider_id: sender_id,
        }),
    );
    bus.tick();
    bus.tick();

    Ok(())
}

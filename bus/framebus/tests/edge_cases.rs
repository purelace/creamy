use framebus::{
    define_bus,
    permissions::{ConsumeRequest, ProtocolDirection, ProvidedProtocol},
};
use framebus_core::{ProtocolId, Subscriber, UntypedFrame};

define_bus! {
    max_frames: 2048,
    max_protocols: 128,
    max_subscribers: 128,
}

struct Fuzzer {
    inc: IncBuf,
    out: OutBuf,
}

impl Subscriber for Fuzzer {
    fn notify(&mut self) {
        self.inc.clear();
        assert!(self.out.is_empty());
    }
}

struct Reader {
    inc: IncBuf,
    _out: OutBuf,
}

impl Subscriber for Reader {
    fn notify(&mut self) {
        self.inc.clear();
    }
}

fn init() -> Result<(FrameBus, OutBuf), Box<dyn core::error::Error>> {
    let mut bus = FrameBus::new();
    let inc = IncBuf::default();
    let out = OutBuf::default();
    let fuzzer_id = bus.add_subscriber_with(
        inc.clone(),
        out.clone(),
        Box::new(Fuzzer {
            inc,
            out: out.clone(),
        }) as Box<dyn Subscriber>,
    )?;

    let reader_id =
        bus.add_subscriber(|inc, out| Box::new(Reader { inc, _out: out }) as Box<dyn Subscriber>)?;

    let permissions = bus.permissions();
    let protocol = permissions
        .create_protocol(ProvidedProtocol {
            provider: fuzzer_id.id(),
            local_protocol: ProtocolId::new_u8(1).unwrap(),
            direction: ProtocolDirection::ProviderToConsumer,
        })
        .unwrap();

    let _ = permissions.set_permission(
        &protocol,
        ConsumeRequest {
            consumer: reader_id.id(),
            local_protocol: ProtocolId::new_u8(10).unwrap(),
        },
    );

    Ok((bus, out))
}

#[test]
fn destination_is_more_than_max_possible() -> Result<(), Box<dyn core::error::Error>> {
    let (mut bus, mut out) = init()?;
    assert!(out.send_many_iter_exact([
        UntypedFrame {
            destination: 238,
            protocol: 1,
            sender: 17,
            kind: 0,
            payload: [0; 28],
        },
        UntypedFrame {
            destination: 128,
            protocol: 1,
            sender: 0,
            kind: 0,
            payload: [0; 28],
        },
    ]));
    bus.full_tick();
    Ok(())
}

#[test]
fn inactive_buffer_overflow() -> Result<(), Box<dyn core::error::Error>> {
    let (mut bus, mut out) = init()?;

    for _ in 0..3 {
        let frames = core::iter::repeat_n(
            UntypedFrame {
                destination: 100, // несуществующий подписчких будет хранить данные без очистки.
                protocol: 1,
                sender: 1,
                kind: 0,
                payload: [0; 28],
            },
            1024,
        )
        .collect::<Vec<_>>();
        for frame in frames {
            out.send(frame);
        }
        bus.full_tick();
    }

    Ok(())
}

struct Sender {
    inc: IncBuf,
    _out: OutBuf,
}

impl Subscriber for Sender {
    fn notify(&mut self) {
        assert_eq!(self.inc.count(), 0, "{:#?}", { self.inc.pop_all() });
    }
}

#[test]
fn self_send() -> Result<(), Box<dyn core::error::Error>> {
    let mut bus = FrameBus::<Box<dyn Subscriber>>::new();
    let inc = IncBuf::default();
    let mut out = OutBuf::default();
    let key = bus
        .add_subscriber_with(
            inc.clone(),
            out.clone(),
            Box::new(Sender {
                inc,
                _out: out.clone(),
            }) as Box<dyn Subscriber>,
        )
        .unwrap();

    out.send_many_iter_exact(core::iter::repeat_n(
        UntypedFrame {
            destination: 1,
            protocol: 10,
            sender: 1,
            kind: 111,
            payload: [0; 28],
        },
        1020,
    ));
    bus.full_tick();
    bus.remove_subscriber(key)?;
    Ok(())
}

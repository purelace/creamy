#![no_main]

use std::sync::{Mutex, OnceLock};

use framebus::{
    define_bus,
    permissions::{ProtocolConsumer, ProtocolDirection, ProvidedProtocol},
};
use framebus_core::{ProtocolId, Subscriber, UntypedMessage};
use libfuzzer_sys::fuzz_target;

define_bus! {
    max_messages: 2048,
    max_protocols: 128,
    max_subscribers: 128,
}

struct Wrapper {
    bus: FrameBus,
    out: OutBuf,
}

unsafe impl Send for Wrapper {}
unsafe impl Sync for Wrapper {}

static BUS: OnceLock<Mutex<Wrapper>> = OnceLock::new();

struct Fuzzer {
    inc: IncBuf,
    _out: OutBuf,
}

impl Subscriber for Fuzzer {
    fn notify(&mut self) {
        assert_eq!(self.inc.count(), 0, "{:#?}", { self.inc.pop_all() });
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

const ONE: ProtocolId = ProtocolId::new_u8(1).unwrap();

fn init() -> Mutex<Wrapper> {
    let mut bus = FrameBus::default();
    let inc = IncBuf::default();
    let out = OutBuf::default();
    let fuzzer_key = bus
        .add_subscriber_with(
            inc.clone(),
            out.clone(),
            Box::new(Fuzzer {
                inc,
                _out: out.clone(),
            }) as Box<dyn Subscriber>,
        )
        .unwrap();

    assert_eq!(fuzzer_key.id().as_u8(), 1);

    let reader_key1 = bus
        .add_subscriber(|inc, out| Box::new(Reader { inc, _out: out }) as Box<dyn Subscriber>)
        .unwrap();
    assert_eq!(reader_key1.id().as_u8(), 2);

    let reader_key2 = bus
        .add_subscriber(|inc, out| Box::new(Reader { inc, _out: out }) as Box<dyn Subscriber>)
        .unwrap();
    assert_eq!(reader_key2.id().as_u8(), 3);

    let result = bus.remove_subscriber(reader_key1);
    assert!(result.is_ok());

    let protocol = bus
        .permissions()
        .create_protocol(ProvidedProtocol {
            provider: fuzzer_key.id(),
            local_protocol: ONE,
            direction: ProtocolDirection::ProviderToConsumer,
        })
        .unwrap();

    bus.permissions().create_permission(
        &protocol,
        ProtocolConsumer {
            consumer: reader_key2.id(),
            local_protocol: ONE,
        },
    );

    Mutex::new(Wrapper { bus, out })
}

fuzz_target!(|messages: Vec<UntypedMessage>| {
    let mutex = BUS.get_or_init(init);
    let data = &mut mutex.lock().unwrap();
    data.out.send_many_iter_exact(messages.into_iter());
    data.bus.full_tick();
});

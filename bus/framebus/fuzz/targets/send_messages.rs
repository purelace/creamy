#![no_main]

use std::sync::{Mutex, OnceLock};

use framebus::{
    define_bus,
    permissions::{ProtocolConsumer, ProtocolDirection, ProvidedProtocol},
};
use framebus_core::{ProtocolId, Subscriber, SubscriberId, UntypedMessage};
use libfuzzer_sys::fuzz_target;

define_bus! {
    max_messages: 2048,
    max_protocols: 128,
    max_subscribers: 128,
}

struct Wrapper {
    bus: MessageBus,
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
    let mut bus = MessageBus::default();
    let inc = IncBuf::default();
    let out = OutBuf::default();
    let fuzzer_id = bus
        .add_subscriber_with(
            inc.clone(),
            out.clone(),
            Box::new(Fuzzer {
                inc,
                _out: out.clone(),
            }) as Box<dyn Subscriber>,
        )
        .unwrap();

    assert_eq!(fuzzer_id.as_u8(), 1);

    let reader_id1 = bus
        .add_subscriber(|inc, out| Box::new(Reader { inc, _out: out }) as Box<dyn Subscriber>)
        .unwrap();
    assert_eq!(reader_id1.as_u8(), 2);

    let reader_id2 = bus
        .add_subscriber(|inc, out| Box::new(Reader { inc, _out: out }) as Box<dyn Subscriber>)
        .unwrap();
    assert_eq!(reader_id2.as_u8(), 2);

    let result = bus.remove_subscriber(SubscriberId::new_u8(2).unwrap());
    assert!(result.is_ok());

    let protocol = bus
        .permissions()
        .create_protocol(ProvidedProtocol {
            provider: fuzzer_id,
            local_protocol: ONE,
            direction: ProtocolDirection::ProviderToConsumer,
        })
        .unwrap();

    bus.permissions().create_permission(
        &protocol,
        ProtocolConsumer {
            consumer: reader_id2,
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

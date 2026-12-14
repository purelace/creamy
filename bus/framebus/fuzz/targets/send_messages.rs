#![no_main]

use std::sync::{Mutex, OnceLock};

use framebus::{BusDriver, DataIterator, SubscriberLookupData, define_bus};
use framebus_core::{Subscriber, SubscriberId, UntypedMessage};
use libfuzzer_sys::fuzz_target;

#[derive(Debug)]
struct Driver;
impl BusDriver for Driver {
    fn on_subscribe(&mut self, id: SubscriberId) -> impl DataIterator {
        core::iter::once(SubscriberLookupData {
            consumer_protocol_id: 0,
            provider_protocol_id: 0,
            provider_id: id,
        })
    }

    fn on_unsubscribe(&mut self, _: SubscriberId) {}
}

define_bus! {
    max_messages: 2048,
    max_protocols: 128,
    max_subscribers: 128,
}

struct Wrapper {
    bus: MessageBus<Driver>,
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

fn init() -> Mutex<Wrapper> {
    let mut bus = MessageBus::new(Driver);
    let inc = IncBuf::default();
    let out = OutBuf::default();
    let result = bus.add_subscriber_with(
        inc.clone(),
        out.clone(),
        Box::new(Fuzzer {
            inc,
            _out: out.clone(),
        }) as Box<dyn Subscriber>,
    );
    assert!(result.is_ok_and(|id| id.as_u8() == 1));

    let result =
        bus.add_subscriber(|inc, out| Box::new(Reader { inc, _out: out }) as Box<dyn Subscriber>);
    assert!(result.is_ok_and(|id| id.as_u8() == 2));

    let result =
        bus.add_subscriber(|inc, out| Box::new(Reader { inc, _out: out }) as Box<dyn Subscriber>);
    assert!(result.is_ok_and(|id| id.as_u8() == 3));

    let result = bus.remove_subscriber(SubscriberId::new_u8(2).unwrap());
    assert!(result.is_ok());

    Mutex::new(Wrapper { bus, out })
}

fuzz_target!(|messages: Vec<UntypedMessage>| {
    let mutex = BUS.get_or_init(init);
    let data = &mut mutex.lock().unwrap();
    data.out.send_many_iter_exact(messages.into_iter());
    data.bus.full_tick();
});

framebus::define_bus! {
    max_messages: 1024,
    max_protocols: 32,
    max_subscribers: 32,
}

struct Driver;
impl framebus::BusDriver for Driver {
    fn on_subscribe(&mut self, _: framebus::core::SubscriberId) -> impl framebus::DataIterator {
        core::iter::empty()
    }

    fn on_unsubscribe(&mut self, _: framebus::core::SubscriberId) {}
}

struct Sub;
impl framebus::core::Subscriber for Sub {
    fn notify(&mut self) {}
}

impl Sub {
    fn new(inc: IncBuf, out: OutBuf) -> Self {
        let _ = inc;
        let _ = out;
        Self
    }
}

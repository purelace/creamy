framebus::define_bus! {
    max_messages: 1024,
    max_protocols: 32,
    max_subscribers: 32,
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

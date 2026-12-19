#![allow(clippy::missing_errors_doc)]
#![allow(clippy::missing_panics_doc)]

use framebus::{
    FrameBus,
    core::Subscriber,
    permissions::{ConsumeRequest, ProtocolDirection, ProvidedProtocol},
};
use framebus_core::{
    ProtocolId,
    buffer::{IncBuf, OutBuf},
};

pub trait SenderFn<const M: usize>: FnMut(&[u8], &mut OutBuf<M>) + Send + Sync + 'static {}
impl<T, const M: usize> SenderFn<M> for T where
    T: FnMut(&[u8], &mut OutBuf<M>) + Send + Sync + 'static
{
}

pub enum Subscribers<F: SenderFn<M>, const M: usize> {
    Sender(BenchmarkSender<F, M>),
    Listener(SimpleSubscriber<M>),
}

impl<F: SenderFn<M>, const M: usize> From<BenchmarkSender<F, M>> for Subscribers<F, M> {
    fn from(value: BenchmarkSender<F, M>) -> Self {
        Self::Sender(value)
    }
}

impl<F: SenderFn<M>, const M: usize> From<SimpleSubscriber<M>> for Subscribers<F, M> {
    fn from(value: SimpleSubscriber<M>) -> Self {
        Self::Listener(value)
    }
}

impl<F: SenderFn<M>, const M: usize> Subscriber for Subscribers<F, M> {
    fn notify(&mut self) {
        match self {
            Subscribers::Sender(value) => value.notify(),
            Subscribers::Listener(value) => value.notify(),
        }
    }
}

pub struct BenchmarkSender<S: SenderFn<M>, const M: usize> {
    outgoing: OutBuf<M>,
    _incoming: IncBuf<M>,
    vec: Vec<u8>,
    function: S,
    work_finished: bool,
}

impl<S: SenderFn<M>, const M: usize> BenchmarkSender<S, M> {
    pub const fn new(outgoing: OutBuf<M>, incoming: IncBuf<M>, vec: Vec<u8>, function: S) -> Self {
        Self {
            outgoing,
            _incoming: incoming,
            vec,
            function,
            work_finished: false,
        }
    }
}

impl<S: SenderFn<M>, const M: usize> Subscriber for BenchmarkSender<S, M> {
    fn notify(&mut self) {
        if self.work_finished {
            return;
        }

        self.work_finished = true;
        (self.function)(&self.vec, &mut self.outgoing);
    }
}

pub struct SimpleSubscriber<const M: usize> {
    incoming: IncBuf<M>,
    _outgoing: OutBuf<M>,
    read: usize,
}

impl<const M: usize> SimpleSubscriber<M> {
    #[must_use]
    pub const fn new(incoming: IncBuf<M>, outgoing: OutBuf<M>) -> Self {
        Self {
            incoming,
            _outgoing: outgoing,
            read: 0,
        }
    }
}

impl<const M: usize> Subscriber for SimpleSubscriber<M> {
    fn notify(&mut self) {
        while let Some(msg) = self.incoming.pop() {
            let val =
                unsafe { std::ptr::read_unaligned(std::ptr::from_ref(&msg).cast::<[u64; 4]>()) };
            std::hint::black_box(val);
            self.read += 1;
        }
    }
}

impl<const M: usize> Drop for SimpleSubscriber<M> {
    fn drop(&mut self) {
        assert_ne!(self.read, 0);
    }
}

pub type BenchBus<F, const MM: usize, const MG: usize, const MS: usize> =
    FrameBus<MM, MG, MS, Subscribers<F, MM>>;

const ONE: ProtocolId = ProtocolId::new_u8(1).unwrap();

pub fn init_bus_custom<F: SenderFn<MM>, const MM: usize, const MG: usize, const MS: usize>(
    indices: Vec<u8>,
    function: F,
    subs: usize,
) -> Result<BenchBus<F, MM, MG, MS>, Box<dyn std::error::Error>> {
    let mut bus = BenchBus::new();
    let sender_key =
        bus.add_subscriber(move |inc, out| BenchmarkSender::new(out, inc, indices, function))?;

    let global_protocol = bus
        .permissions()
        .create_protocol(ProvidedProtocol {
            provider: sender_key.id(),
            local_protocol: ONE,
            direction: ProtocolDirection::ProviderToConsumer,
        })
        .unwrap();

    for _ in 0..subs {
        let listener_key = bus.add_subscriber(SimpleSubscriber::new)?;
        let _ = bus.permissions().set_permission(
            &global_protocol,
            ConsumeRequest {
                consumer: listener_key.id(),
                local_protocol: ONE,
            },
        );
    }

    Ok(bus)
}

use creamy::{Unused, define_engine};
use creamy_engine_core::{
    Module, Runtime,
    bus::core::Subscriber,
    scanner::{ApiScanner, ProtocolApi},
};
use creamy_sdk::{
    Sender,
    api::{Panic, Plugin},
    state::PluginState,
};

include!(concat!(env!("OUT_DIR"), "/math_test.rs"));

define_engine! {
    max_messages: 1024,
    max_protocols: 32,
    max_subscribers: 32,
}

struct Operator {
    sender: Sender<Panic>,
}

impl Plugin for Operator {
    type CustomData = ();
    type Delegate;
    type OnOverflow = Panic;

    fn init(sender: Sender<Self::OnOverflow>, (): Self::CustomData) -> Option<Self> {
        Some(Self { sender })
    }

    fn sender(&mut self) -> &mut Sender<Self::OnOverflow> {
        &mut self.sender
    }
}

struct Executor {
    inc: IncBuf,
    out: OutBuf,
    state: PluginState<Operation>,
}

impl Executor {
    fn new() -> Self {
        let inc = IncBuf::new();
        let out = OutBuf::default();

        Self {
            inc: inc.clone(),
            out: out.clone(),
            state: PluginState::new(inc.as_dyn_buf(), out.as_dyn_buf(), ()).unwrap(),
        }
    }
}

impl<const M: usize> Module<M> for Executor {
    fn incoming_ptr(&self) -> core::ptr::NonNull<u8> {
        self.inc.get_ptr().cast()
    }

    fn outgoing_ptr(&self) -> core::ptr::NonNull<u8> {
        self.out.get_ptr().cast()
    }
}

impl Subscriber for Executor {
    fn notify(&mut self) {
        self.state.notify();
    }
}

impl ApiScanner for Executor {
    fn scan_manifest(&mut self, _: &str) -> Option<&[u8]> {
        None
    }

    fn scan_api(
        &mut self,
        _name_symbol: &str,
        _contract_symbol: &str,
        _stable_symbol: &str,
        _extension_symbol: &str,
        _experimental_symbol: &str,
    ) -> creamy_engine_core::scanner::ProtocolApi {
        ProtocolApi {
            name: None,
            contract: None,
            stable: None,
            extension: None,
            experimental: None,
        }
    }
}

struct Calculator;
impl<const M: usize> Runtime<M> for Calculator {
    type Error = !;
    type Module = Executor;

    fn tick(&mut self) {}

    fn pop_ready_plugin(&mut self) -> Result<Option<Self::Module>, Self::Error> {
        Ok(None)
    }
}

#[test]
fn test() {
    let mut engine = PluginEngine::<Calculator, Unused>::new(Calculator);
}

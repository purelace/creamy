#![cfg_attr(coverage_nightly, coverage(off))]

use creamy_engine_core::scanner::{ApiScanner, ProtocolApi};
use creamy_sdk::{
    Sender,
    api::{DispatchDelegate, Ignore},
    message::UntypedMessage,
};

#[derive(Default)]
pub struct UnusedDelegate;
impl DispatchDelegate for UnusedDelegate {
    type Handler = Unused;
    fn dispatch_message(&mut self, _: u32, _: UntypedMessage, _: &mut Self::Handler) {}
    fn handle_on_protocol_enabled_event(_: u8, _: &mut Self::Handler) {}
    fn handle_on_protocol_disabled_event(_: u8, _: &mut Self::Handler) {}
}

pub struct Unused(Sender<Ignore>);
impl creamy_sdk::api::Plugin for Unused {
    type CustomData = ();
    type Delegate = UnusedDelegate;
    type OnOverflow = Ignore;
    fn init(sender: Sender<Self::OnOverflow>, (): Self::CustomData) -> Option<Self> {
        Some(Self(sender))
    }

    fn sender(&mut self) -> &mut Sender<Self::OnOverflow> {
        &mut self.0
    }
}

impl ApiScanner for Unused {
    fn scan_manifest(&mut self, _: &str) -> Option<&[u8]> {
        None
    }

    fn scan_api(&mut self, _: &str, _: &str, _: &str, _: &str, _: &str) -> ProtocolApi {
        ProtocolApi {
            name: None,
            contract: None,
            stable: None,
            extension: None,
            experimental: None,
        }
    }
}

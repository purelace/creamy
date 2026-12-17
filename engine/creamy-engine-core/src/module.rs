use framebus::core::buffer::{IncBuf, OutBuf};
use idmint::{Coin, impls::U8Mint};

use crate::scanner::ApiScanner;

#[derive(Debug, Clone, Copy)]
pub enum InEvent {
    Load,
    Unload,
    Reload,
    Panic,
}

#[derive(Debug, Clone, Copy)]
pub enum OutEvent {
    Panic,
    Reload,
    Unload,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModuleToken(u8);
impl Coin for ModuleToken {
    type Mint = U8Mint;

    fn new(value: <Self::Mint as idmint::Mint>::Value) -> Option<Self> {
        Some(Self(value))
    }

    fn as_inner(&self) -> &<Self::Mint as idmint::Mint>::Value {
        &self.0
    }

    fn to_inner(self) -> <Self::Mint as idmint::Mint>::Value {
        self.0
    }
}

pub type TokenGenerator = idmint::IdMint<ModuleToken>;

#[derive(Debug, Clone, Copy)]
pub struct ModuleEvent {
    pub token: ModuleToken,
    pub event: InEvent,
}

#[derive(Debug, Clone, Copy)]
pub struct EngineEvent {
    pub token: ModuleToken,
    pub event: OutEvent,
}

pub trait Module<const M: usize> {
    type ApiScanner: ApiScanner<Module = Self>;
    fn inc_buf(&self) -> IncBuf<M>;
    fn out_buf(&self) -> OutBuf<M>;
    fn notify(&mut self);
}

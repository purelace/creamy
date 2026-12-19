#![no_std]

extern crate alloc;

mod module;
pub mod scanner;

pub use module::*;

pub mod bus {
    pub use framebus::*;
}

pub mod manifest {
    pub use creamy_manifest::*;
}

pub const PACKAGE_FILE_EXTENSION: &str = "cmy";

pub enum PollStatus<T: Module<M>, const M: usize> {
    Ok(T),
    Pending,
    Drop,
}

#[allow(clippy::missing_errors_doc)]
pub trait Runtime<const M: usize>: 'static {
    type Error: core::error::Error + Send + Sync + 'static;
    type Module: Module<M>;

    fn tick(&mut self);
    fn handle_event(&mut self, event: EngineEvent);
    fn poll_event(&mut self) -> Option<ModuleEvent>;
    fn poll_module(
        &mut self,
        token: ModuleToken,
    ) -> Result<PollStatus<Self::Module, M>, Self::Error>;
}

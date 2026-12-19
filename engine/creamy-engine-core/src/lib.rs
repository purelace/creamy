#![no_std]

extern crate alloc;

mod module;
pub mod scanner;

use core::num::NonZeroU32;

use framebus::core::buffer::{DynIncBuf, DynOutBuf};
pub use module::*;

pub mod bus {
    pub use framebus::*;
}

pub mod manifest {
    pub use creamy_manifest::*;
}

pub const PACKAGE_FILE_EXTENSION: &str = "cmy";

pub enum PollStatus<T: Module> {
    Ok(T),
    Pending,
    Drop,
}

#[allow(clippy::missing_errors_doc)]
pub trait Runtime: 'static {
    type Error: core::error::Error + Send + Sync + 'static;
    type Module: Module;

    fn get_module_bufferes(
        &mut self,
        frames: NonZeroU32,
        module: &mut Self::Module,
    ) -> Result<(DynIncBuf, DynOutBuf), Self::Error>;

    fn init_module(&mut self, module: &mut Self::Module) -> Result<(), Self::Error>;

    fn tick(&mut self);
    fn handle_event(&mut self, event: EngineEvent);
    fn poll_event(&mut self) -> Option<ModuleEvent>;
    fn poll_module(&mut self, token: ModuleToken) -> Result<PollStatus<Self::Module>, Self::Error>;
}

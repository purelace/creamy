use creamy_engine_core::ModuleEvent;

pub mod config;
mod path;
pub mod sync;

pub trait Loader {
    fn tick(&mut self);
    fn take_loaded_package(&mut self) -> Option<(Box<[u8]>, ModuleEvent)>;
}

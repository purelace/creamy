use core::ptr::NonNull;
use std::num::NonZeroU32;

use creamy_engine_core::{
    EngineEvent, ModuleEvent, ModuleToken, OutEvent, PollStatus, Runtime,
    bus::core::buffer::{DynIncBuf, DynOutBuf},
};
use wasmtime::{Config, Engine, Instance, PoolingAllocationConfig, Store};

use crate::{
    error::RuntimeError,
    loader::{Loader, sync::SyncLoader},
    plugin::WasmPlugin,
};

pub struct Wasm {
    heap_size: u32,
    engine: Engine,
    loader: SyncLoader,
    wait_response: Option<Box<[u8]>>,
}

impl Wasm {
    fn new_config(heap_size: u32) -> Config {
        let mut config = Config::default();
        let mut pooling = PoolingAllocationConfig::new();
        pooling.max_memory_size(heap_size as usize);
        config.compiler_inlining(wasmtime::Inlining::Yes);
        config.allocation_strategy(pooling);
        config
    }

    /// Creates a new [`Wasm`] runtime.
    ///
    /// # Errors
    ///
    /// See [`Engine::new()`].
    pub fn new(heap_size: u32, loader: SyncLoader) -> Result<Self, RuntimeError> {
        Ok(Self {
            heap_size,
            engine: Engine::new(&Self::new_config(heap_size))?,
            loader,
            wait_response: None,
        })
    }

    #[must_use]
    pub const fn loader(&self) -> &SyncLoader {
        &self.loader
    }

    pub const fn loader_mut(&mut self) -> &mut SyncLoader {
        &mut self.loader
    }
}

impl Runtime for Wasm {
    type Error = RuntimeError;
    type Module = WasmPlugin;

    fn get_module_bufferes(
        &mut self,
        frames: NonZeroU32,
        from: &mut Self::Module,
    ) -> Result<(DynIncBuf, DynOutBuf), Self::Error> {
        let memory = from
            .instance
            .get_memory(&mut from.store, "memory")
            .ok_or(wasmtime::format_err!("failed to find `memory` export"))?;
        let start = memory.data_ptr(&mut from.store) as usize;

        let incoming_ptr = {
            let export_incoming_buffer = from
                .instance
                .get_typed_func::<u32, u32>(&mut from.store, "internal__export_incoming_buffer")?;
            export_incoming_buffer.call(&mut from.store, frames.get())?
        };

        let outgoing_ptr = {
            let export_outgoing_buffer = from
                .instance
                .get_typed_func::<u32, u32>(&mut from.store, "internal__export_outgoing_buffer")?;
            export_outgoing_buffer.call(&mut from.store, frames.get())?
        };

        log::debug!("iptr: {incoming_ptr}, optr: {outgoing_ptr}");

        let host_inc_ptr = (start + incoming_ptr as usize) as *mut u8;
        let host_out_ptr = (start + outgoing_ptr as usize) as *mut u8;

        let incoming_ptr = NonNull::new(host_inc_ptr)
            .ok_or(wasmtime::format_err!("Pointer of incoming buffer is null"))?;

        let outgoing_ptr = NonNull::new(host_out_ptr)
            .ok_or(wasmtime::format_err!("Pointer of outgoing buffer is null"))?;

        unsafe {
            Ok((
                DynIncBuf::from_ptr(incoming_ptr, frames, false),
                DynOutBuf::from_ptr(outgoing_ptr, frames, false),
            ))
        }
    }

    fn init_module(&mut self, module: &mut Self::Module) -> Result<(), Self::Error> {
        let init_func = module
            .instance
            .get_typed_func::<u32, u32>(&mut module.store, "internal__init_plugin")?;
        let result = init_func.call(&mut module.store, self.heap_size)?;
        if result != 0 {
            return Err(wasmtime::format_err!("plugin init error").into());
        }
        Ok(())
    }

    fn tick(&mut self) {
        self.loader.tick();
    }

    fn handle_event(&mut self, event: EngineEvent) {
        match event.event {
            OutEvent::Panic => todo!(),
            OutEvent::Reload => todo!(),
            OutEvent::Unload => todo!(),
        }
    }

    //let mut parser = Parser::new(0);
    //match parser.parse(data, eof) {
    //    Ok(Chunk::NeedMoreData(x)) => {}
    //    Ok(Chunk::Parsed { consumed, payload }) => {}
    //    Err(e) => {}
    //}
    fn poll_event(&mut self) -> Option<ModuleEvent> {
        let (bytes, event) = self.loader.take_loaded_package()?;
        self.wait_response = Some(bytes);
        Some(event)
    }

    fn poll_module(&mut self, _: ModuleToken) -> Result<PollStatus<Self::Module>, Self::Error> {
        let module = self.wait_response.take().unwrap();

        let mut store = Store::new(&self.engine, ());
        let module = wasmtime::Module::from_binary(&self.engine, &module)?;
        let instance = Instance::new(&mut store, &module, &[])?;

        let notify_func = instance.get_typed_func::<(), ()>(&mut store, "internal__notify")?;

        Ok(PollStatus::Ok(WasmPlugin {
            notify: notify_func,
            store,
            instance,
        }))
    }
}

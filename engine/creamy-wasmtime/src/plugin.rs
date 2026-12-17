use core::ptr::NonNull;

use creamy_binary::{BinaryReader, ReadError};
use creamy_engine_core::{
    Module,
    bus::core::buffer::{IncBuf, OutBuf},
    manifest::Package,
    scanner::{Access, ApiScanner, ProtocolApi},
};
use wasmtime::{Instance, Store, TypedFunc};

use crate::error::RuntimeError;

pub struct WasmPlugin {
    pub(crate) incoming_ptr: NonNull<u8>,
    pub(crate) outgoing_ptr: NonNull<u8>,
    pub(crate) notify: TypedFunc<(), ()>,
    pub(crate) store: Store<()>,
    pub(crate) instance: Instance,
}

impl WasmPlugin {
    fn read_from_global<T, F>(&mut self, symbol: &str, parser: F) -> Option<T>
    where
        F: FnOnce(&[u8], usize) -> Option<T>,
    {
        let offset = self
            .instance
            .get_global(&mut self.store, symbol)?
            .get(&mut self.store)
            .i32()?
            .cast_unsigned() as usize;

        let memory = self.instance.get_memory(&mut self.store, "memory")?;
        parser(memory.data(&self.store), offset)
    }

    fn read_hash(&mut self, symbol: &str) -> Option<[u8; 32]> {
        self.read_from_global(symbol, |data, o| data.get(o..o + 32)?.try_into().ok())
    }
}

fn scan_package(pointer: &[u8]) -> Result<Package, ReadError<!>> {
    let mut length_bytes = [0u8; 4];
    length_bytes[0] = pointer[0];
    length_bytes[1] = pointer[1];
    length_bytes[2] = pointer[2];
    length_bytes[3] = pointer[3];
    let length = u32::from_le_bytes(length_bytes) as usize;
    let mut data = &pointer[4..length + 4];
    Package::read_ne(&mut data)
}

#[derive(Default)]
pub struct MemoryScanner;
impl ApiScanner for MemoryScanner {
    type Error = RuntimeError;
    type Module = WasmPlugin;
    fn scan_manifest(
        &mut self,
        module: &mut WasmPlugin,
        manifest_symbol: &str,
    ) -> Result<Package, Self::Error> {
        let offset = module
            .instance
            .get_global(&mut module.store, manifest_symbol)
            .ok_or(RuntimeError::ExportNotFound("global"))?
            .get(&mut module.store)
            .i32()
            .ok_or(RuntimeError::IncorrectValueType {
                export: "global",
                expected: "i32",
            })?;

        let memory = module
            .instance
            .get_memory(&mut module.store, "memory")
            .ok_or(RuntimeError::ExportNotFound("memory"))?;
        let memory_data = memory.data(&module.store);
        let slice = &memory_data[offset.cast_unsigned() as usize..];
        Ok(scan_package(slice)?)
    }

    fn scan_api(
        &mut self,
        module: &mut WasmPlugin,
        name_symbol: &str,
        contract_symbol: &str,
        stable_symbol: &str,
        extension_symbol: &str,
        experimental_symbol: &str,
    ) -> Result<ProtocolApi, Self::Error> {
        let name = module.read_from_global(name_symbol, |data, o| {
            let len_bytes: [u8; 4] = data.get(o..o + 4)?.try_into().ok()?;
            let len = u32::from_le_bytes(len_bytes) as usize;
            let bytes = data.get(o + 4..o + 4 + len)?;
            Some(String::from_utf8_lossy(bytes).into_owned())
        });

        let contract = module.read_from_global(contract_symbol, |data, o| {
            let access = Access::from_byte(*data.get(o)?)?;
            let provide = *data.get(o + 1)? == 1;
            Some((access, provide))
        });

        Ok(ProtocolApi {
            name,
            contract,
            stable: module.read_hash(stable_symbol),
            extension: module.read_hash(extension_symbol),
            experimental: module.read_hash(experimental_symbol),
        })
    }
}

impl<const M: usize> Module<M> for WasmPlugin {
    type ApiScanner = MemoryScanner;
    fn inc_buf(&self) -> IncBuf<M> {
        unsafe { IncBuf::from_ptr(self.incoming_ptr, false) }
    }

    fn out_buf(&self) -> OutBuf<M> {
        unsafe { OutBuf::from_ptr(self.outgoing_ptr, false) }
    }

    fn notify(&mut self) {
        self.notify.call(&mut self.store, ()).unwrap();
    }
}

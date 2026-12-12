use core::ptr::NonNull;

use creamy_binary::{BinaryReader, ReadError};
use creamy_engine_core::{
    Module,
    bus::core::Subscriber,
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
    fn incoming_ptr(&self) -> NonNull<u8> {
        self.incoming_ptr
    }

    fn outgoing_ptr(&self) -> NonNull<u8> {
        self.outgoing_ptr
    }

    /*
        fn get_protocol_list(&mut self) -> Api {
            Api::scan(
                |symbol| {
                },
                |access, stable, extension, experimental| {

                },
            )
        }
    */
    /*
    #[allow(clippy::cast_sign_loss)]
    fn get_protocol_table(&mut self) -> ProtocolTable<'_> {
        let (table_size, table_range) = {
            let size_ptr = self
                .instance
                .get_global(&mut self.store, "__INTERNAL__TABLE_SIZE")
                .unwrap()
                .get(&mut self.store)
                .i32()
                .unwrap();

            let memory = self.instance.get_memory(&mut self.store, "memory").unwrap();
            let memory_data = memory.data(&self.store);
            let size = memory_data[size_ptr as usize];

            let ptr = self
                .instance
                .get_global(&mut self.store, "__INTERNAL__TABLE")
                .unwrap();

            let offset = ptr.get(&mut self.store).i32().unwrap() as usize;
            (size, offset..offset + size as usize)
        };

        let (special_size, special_range) = {
            let size_ptr = self
                .instance
                .get_global(&mut self.store, "__INTERNAL__SPECIAL_TABLE_SIZE")
                .unwrap()
                .get(&mut self.store)
                .i32()
                .unwrap();

            let memory = self.instance.get_memory(&mut self.store, "memory").unwrap();
            let memory_data = memory.data(&self.store);
            let size = memory_data[size_ptr as usize];

            let ptr = self
                .instance
                .get_global(&mut self.store, "__INTERNAL__SPECIAL")
                .unwrap();

            let offset = ptr.get(&mut self.store).i32().unwrap() as usize;
            let expected_bytes_len = size as usize * size_of::<u64>();
            (size, offset..offset + expected_bytes_len)
        };

        let memory = self.instance.get_memory(&mut self.store, "memory").unwrap();
        let memory_data = memory.data(&self.store);
        let table = &memory_data[table_range];
        let special_table = unsafe { memory_data[special_range].align_to::<u64>().1 };

        ProtocolTable::new(table, table_size, special_table, special_size)
    }*/
}

impl Subscriber for WasmPlugin {
    fn notify(&mut self) {
        self.notify.call(&mut self.store, ()).unwrap();
    }
}

use creamy_libgen::{
    SymbolIterator,
    prelude::SpecialType,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedLightweightStream},
};
use genco::{lang::rust::Tokens, quote};

use crate::{Args, path_to_string, symbols::generate_lightweight_fields};

fn generate_getters<'s, I>(fields: I) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let mut offset: Vec<String> = vec![String::from("0")];
    let functions = fields
        .filter_map(|f| {
            let EnrichedFieldType::HeapArray { kind } = f.kind else {
                return None;
            };

            let name = &f.name;
            let kind = &path_to_string(&kind);
            let calculated_offset = offset.join("+");

            let f = quote! {
                pub fn read_$name(&self) -> &[$kind] {
                    let len = self.$name.count() as usize;
                    let offset = $calculated_offset;
                    unsafe {
                        let ptr = core::ptr::from_ref(self)
                            .cast::<u8>()
                            .add(size_of::<Self>() + offset)
                            .cast::<$kind>();
                        debug_assert!(ptr.is_aligned());
                        core::slice::from_raw_parts(ptr, len)
                    }
                }
            };

            offset.push(format!(
                "(self.{name}.count() as usize * size_of::<{kind}>())"
            ));

            Some(f)
        })
        .collect::<Vec<_>>();

    quote!($functions)
}

/* [13]|| [14][15] || [16][][][]|[][][][]|[][][][] ||[] */

fn generate_to_original_function<'s, I>(target: &str, fields: I) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let target_fields = fields
        .filter_map(|f| {
            if f.metadata.padding {
                return None;
            }

            let name = &f.name;
            let value = match f.kind {
                EnrichedFieldType::Type { .. } | EnrichedFieldType::StaticArray { .. } => {
                    quote!(self.$name)
                }
                EnrichedFieldType::Special(SpecialType::Array) => {
                    quote!(alloc::boxed::Box::from(self.read_$name()))
                }
                _ => unreachable!(),
            };

            Some(quote! {
                $name: $value,
            })
        })
        .collect::<Vec<_>>();

    quote! {
        pub fn to_original(&self) -> $target {
            $target {
                $target_fields
            }
        }
    }
}

pub fn generate_lightweight_content<'s, I>(
    args: &Args,
    target: &str,
    content_fields: I,
    symbol: EnrichedLightweightStream<'s, I>,
) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let trait_path = args.stream_lightweight_content_path();

    let name = symbol.name;
    let fields = generate_lightweight_fields(args, symbol.fields.clone());
    let getters = generate_getters(content_fields);
    let to_original = generate_to_original_function(&format!("{target}Content"), symbol.fields);
    quote! {
        #[repr(C)]
        pub struct $name {
            $fields
        }

        impl $name {
            $getters

            $to_original
        }

        impl $trait_path for $name {
            unsafe fn new(data: &mut [u8]) -> &Self {
                const SIZE: usize = core::mem::size_of::<$name>();

                unsafe {
                    let main_slice = &mut *(&mut data[0] as *mut u8 as *mut [u8; SIZE]);
                    core::mem::transmute::<&mut [u8; SIZE], &mut Self>(main_slice)
                }
            }
        }
    }
}

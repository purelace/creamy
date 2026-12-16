use creamy_libgen::{
    prelude::PrimitiveRepr,
    proxy::{EnrichedEnumSymbol, EnrichedVariantSymbol},
};
use genco::{lang::rust::Tokens, quote};

use crate::{args::Args, derive::generate_derive};

pub fn generate_enum<'s, I>(args: &Args, symbol: EnrichedEnumSymbol<'s, I>) -> Tokens
where
    I: Iterator<Item = EnrichedVariantSymbol<'s>>,
{
    let name = symbol.name;
    let derives = generate_derive(
        args,
        &[
            args.binary_write_derive_path(),
            args.binary_read_derive_path(),
        ],
    );
    let variants = symbol
        .variants
        .map(|v| {
            let n = v.name;
            let v = v.value.to_string();
            quote! { $n = $v, }
        })
        .collect::<Vec<_>>();

    let repr = match symbol.repr {
        PrimitiveRepr::U8 => "u8",
        PrimitiveRepr::U16 => "u16",
        PrimitiveRepr::U32 => "u32",
        PrimitiveRepr::U64 => "u64",
        PrimitiveRepr::I8 => "i8",
        PrimitiveRepr::I16 => "i16",
        PrimitiveRepr::I32 => "i32",
        PrimitiveRepr::I64 => "i64",
    };

    let zeroed_trait = args.zeroed_trait_path();
    let init_pads_trait = args.init_pads_path();
    quote! {
        $derives
        #[repr($repr)]
        pub enum $name {
            $variants
        }

        unsafe impl $zeroed_trait for $name {}
        unsafe impl $init_pads_trait for $name {
            type Output = Self;
            fn init(&self) -> Self::Output {
                *self
            }
        }

        impl $name {
            #[inline(always)]
            fn size_in_bytes() -> Option<u32> {
                Some(size_of::<$name>()).and_then(|v| u32::try_from(v).ok())
            }
        }
    }
}

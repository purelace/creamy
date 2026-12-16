use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedStructSymbol},
};
use genco::{lang::rust::Tokens, quote};

use crate::{
    args::Args,
    derive::generate_derive,
    symbols::{format_fields, generate_docs},
};

pub fn generate_struct<'s, I>(args: &Args, symbol: &EnrichedStructSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let name = symbol.name;
    let docs = generate_docs(symbol.docs);
    let derives = generate_derive(
        args,
        &[
            args.binary_write_derive_path(),
            args.binary_read_derive_path(),
        ],
    );
    let (sum, fields) = format_fields(args, symbol.fields.clone(), false);
    let (_, raw_fields) = format_fields(args, symbol.fields.clone(), true);
    let init_fields = symbol
        .fields
        .clone()
        .map(|field| {
            let name = field.name;
            if field.metadata.padding {
                quote!($name: Default::default(),)
            } else {
                quote!($name: self.name.clone(),)
            }
        })
        .collect::<Vec<_>>();

    let zeroed_trait = args.zeroed_trait_path();
    let init_pads = args.init_pads_path();
    //TODO: paddings
    quote! {
        $docs
        $derives
        #[repr(C)]
        pub struct $name {
            $fields
        }

        #[doc(hidden)]
        #[repr(C)]
        struct __Raw$name {
            $raw_fields
        }

        unsafe impl $zeroed_trait for $name {}
        unsafe impl $init_pads for $name {
            type Output = __Raw$name;
            #[inline(always)]
            fn init(&self) -> Self::Output {
                __Raw$name {
                    $init_fields
                }
            }
        }

        impl $name {
            #[inline(always)]
            fn size_in_bytes() -> Option<u32> {
                $sum
            }
        }
    }
}

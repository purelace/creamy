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
    let (sum, fields) = format_fields(args, symbol.fields.clone());
    quote! {
        $docs
        $derives
        #[repr(C)]
        pub struct $name {
            $fields
        }

        impl $name {
            #[inline(always)]
            fn size_in_bytes() -> Option<u32> {
                $sum
            }
        }
    }
}

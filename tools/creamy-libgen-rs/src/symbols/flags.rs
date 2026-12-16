use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFlagsSymbol, Flag, FlagUnderlyingType},
};
use genco::{lang::rust::Tokens, quote, tokens::quoted};

use crate::{args::Args, symbols::generate_docs};

fn generate_set_methods(target: &str) -> Tokens {
    quote! {
        impl $target {
            pub const fn set(&mut self, rhs: Self) {
                self.0 |= rhs.0;
            }

            pub const fn unset(&mut self, rhs: Self) {
                self.0 &= !rhs.0;
            }
        }
    }
}

fn generate_bitxor_impl(target: &str, kind: &str) -> Tokens {
    quote! {
        impl core::ops::BitXor for $target {
            type Output = $kind;

            fn bitxor(self, rhs: Self) -> Self::Output {
                $kind::bitxor(self.0, rhs.0)
            }
        }
    }
}

fn generate_bitor_impl(target: &str, kind: &str) -> Tokens {
    quote! {
        impl core::ops::BitOr for $target {
            type Output = $kind;

            fn bitor(self, rhs: Self) -> Self::Output {
                $kind::bitor(self.0, rhs.0)
            }
        }
    }
}

fn generate_iterator_impl(target: &str, repr: &str, max_iterations: usize) -> Tokens {
    quote! {
        impl IntoIterator for $target {
            type Item = Self;
            type IntoIter = $(target)Iterator;

            fn into_iter(self) -> Self::IntoIter {
                $(target)Iterator {
                    flags: self,
                    index: 1,
                }
            }
        }

        pub struct $(target)Iterator {
            flags: $target,
            index: $repr,
        }

        impl Iterator for $(target)Iterator {
            type Item = $target;

            fn next(&mut self) -> Option<Self::Item> {
                const MAX_ITERATIONS: $repr = $max_iterations;

                while self.index <= MAX_ITERATIONS {
                    let mask = 1 << self.index;
                    self.index += 1;

                    if self.flags.0 & mask != 0 {
                        return Some($target(mask));
                    }
                }

                None
            }
        }
    }
}

fn generate_debug_impl<'s, I>(name: &str, flags: I) -> Tokens
where
    I: Iterator<Item = Flag<'s>>,
{
    let options = flags
        .map(|f| {
            let name = f.name;
            quote!(Self::$name => Some($(quoted(f.name))),)
        })
        .collect::<Vec<_>>();
    quote! {
        impl core::fmt::Debug for $name {
            fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
                let iter = self.into_iter().filter_map(|s| {
                    match s {
                        $options
                        _ => None,
                    }
                });
                f.debug_list().entries(iter).finish()
            }
        }
    }
}

#[allow(clippy::similar_names)]
pub fn generate_flags<'s, I>(args: &Args, symbol: EnrichedFlagsSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<Flag<'s>>,
{
    let name = symbol.name;
    let repr = match symbol.underlying_type {
        FlagUnderlyingType::U8 => "u8",
        FlagUnderlyingType::U16 => "u16",
        FlagUnderlyingType::U32 => "u32",
        FlagUnderlyingType::U64 => "u64",
        FlagUnderlyingType::U128 => "u128",
    };
    let derives = [
        "Clone".to_string(),
        "Copy".to_string(),
        "Default".to_string(),
        "PartialEq".to_string(),
        "Eq".to_string(),
        "PartialOrd".to_string(),
        "Ord".to_string(),
        "Hash".to_string(),
        args.binary_write_derive_path(),
        args.binary_read_derive_path(),
    ]
    .join(",")
    .clone();

    let options = symbol
        .options
        .clone()
        .enumerate()
        .map(|(i, s)| {
            let name = s.name;
            let docs = generate_docs(s.docs);
            let shift = i + 1;
            quote! {
                $docs
                pub const $name: Self = Self(1 << $shift); //TODO: calculate the shift in the compiler
            }
        })
        .collect::<Vec<_>>();

    let set_methods = generate_set_methods(name);
    let bitor = generate_bitor_impl(name, repr);
    let bitxor = generate_bitxor_impl(name, repr);
    let iterator = generate_iterator_impl(name, repr, options.len());
    let debug = generate_debug_impl(name, symbol.options);
    let zeroed_trait = args.zeroed_trait_path();
    let init_pads_trait = args.init_pads_path();
    quote! {
        #[derive($derives)]
        #[repr(transparent)]
        pub struct $name($repr);

        unsafe impl $zeroed_trait for $name {}
        unsafe impl $init_pads_trait for $name {
            type Output = Self;
            fn init(&self) -> Self::Output {
                *self
            }
        }

        #[allow(non_upper_case_globals)]
        impl $name {
            $options

            #[inline(always)]
            fn size_in_bytes() -> Option<u32> {
                Some(size_of::<$name>()).and_then(|v| u32::try_from(v).ok())
            }
        }
        $debug
        $set_methods
        $bitor
        $bitxor
        $iterator
    }
}

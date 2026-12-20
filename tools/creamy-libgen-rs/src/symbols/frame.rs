use creamy_libgen::{
    SymbolIterator,
    prelude::SpecialType,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedFrameSymbol},
};
use genco::{lang::rust::Tokens, quote};

use crate::{args::Args, derive::generate_derive, path_to_string, symbols::generate_docs};

pub fn generate_builder_pattern<'s, I>(args: &Args, symbol: &EnrichedFrameSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let functions = symbol
        .fields
        .clone()
        .filter_map(|f| {
            if f.metadata.padding {
                return None;
            }

            let n = f.name;
            let kind = &match f.kind {
                EnrichedFieldType::Type { name, id: _ } => path_to_string(&args.module_name, &name),
                EnrichedFieldType::StaticArray { kind, len, id: _ } => {
                    format!("[{}; {len}]", path_to_string(&args.module_name, &kind))
                }
                EnrichedFieldType::Special(s) => match s {
                    SpecialType::SubscriberId => args.subscriber_id_path(),
                    SpecialType::ProtocolId => args.protocol_id_path(),
                },
                EnrichedFieldType::HeapArray { .. } => {
                    unreachable!()
                }
            };

            Some(quote! {
                pub const fn set_$n(&mut self, value: $kind) -> &mut Self {
                    self.$n = value;
                    self
                }

                pub const fn with_$n(mut self, value: $kind) -> Self {
                    self.set_$n(value);
                    self
                }
            })
        })
        .collect::<Vec<_>>();

    let n = symbol.name;
    quote! {
        impl __Raw$n {
            $functions
        }
    }
}

fn generate_frame_meta_trait_impl<'s>(
    args: &Args,
    frame: &str,
    protocol: u8,
    kind: u8,
    fields: impl Iterator<Item = EnrichedFieldSymbol<'s>>,
) -> Tokens {
    let protocol_id = &args.protocol_id_path();
    let t = args.frame_metadata_trait_path();
    let atomic = args.atomic_impl_path();
    let atomic_trait = args.atomic_frame_trait_path();
    let subscriber_id = &args.subscriber_id_path();
    let fields = fields
        .filter_map(|f| {
            if f.metadata.padding {
                return None;
            }
            let name = f.name;
            Some(quote!($name: self.$name,))
        })
        .collect::<Vec<_>>();
    quote! {
        impl $t for $frame {
            const PROTOCOL: $protocol_id = $protocol_id::new_u8($protocol).unwrap();
            const KIND: u8 = $kind;
            type Type = $atomic;
        }

        impl $atomic_trait for $frame {
            type Raw = __Raw$frame;
            fn to_raw(self) -> Self::Raw {
                __Raw$frame {
                    destination: $subscriber_id::new_u8(1).unwrap(),
                    protocol: $protocol_id::new_u8($protocol).unwrap(),
                    kind: $kind,
                    sender: $subscriber_id::new_u8(1).unwrap(),
                    $fields
                }
            }
        }
    }
}

pub fn generate_basic_field_list<'s>(
    args: &Args,
    fields: impl Iterator<Item = EnrichedFieldSymbol<'s>>,
    is_pub: bool,
) -> Vec<Tokens> {
    fields
        .map(|f| {
            let kind = match f.kind {
                EnrichedFieldType::Type { name, id: _ } => path_to_string(&args.module_name, &name),
                EnrichedFieldType::StaticArray { kind, len, id: _ } => {
                    format!("[{}; {len}]", path_to_string(&args.module_name, &kind))
                }
                EnrichedFieldType::Special(s) => match s {
                    SpecialType::SubscriberId => args.subscriber_id_path(),
                    SpecialType::ProtocolId => args.protocol_id_path(),
                },
                EnrichedFieldType::HeapArray { .. } => unreachable!(),
            };
            let name = f.name;
            let docs = &f.docs;

            if f.metadata.padding {
                let t: Tokens = quote!($name: $kind);
                let x = format!("\n/* {} */\n", t.to_string().unwrap());
                quote! {
                    $(x)
                }
            } else {
                let docs = generate_docs(docs);
                quote! {
                    $docs
                    $(if is_pub {pub}) $name: $kind,
                }
            }
        })
        .collect::<Vec<_>>()
}

pub fn generate_single_frame<'s, I>(args: &Args, symbol: &EnrichedFrameSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let name = symbol.name;
    let docs = generate_docs(symbol.docs);
    let derive = generate_derive(args, &[]);
    let raw_fields = generate_basic_field_list(args, symbol.fields.clone().skip(4), false);
    let user_fields = generate_basic_field_list(args, symbol.fields.clone().skip(4), true);
    let parts_fields = symbol
        .fields
        .clone()
        .skip(4)
        .filter_map(|f| {
            if f.metadata.padding {
                return None;
            }
            let name = f.name;
            Some(quote!($name: self.$name,))
        })
        .collect::<Vec<_>>();
    let is_zero_sized = symbol
        .fields
        .clone()
        .skip(4)
        .filter(|f| !f.metadata.padding)
        .count()
        == 0;

    let frame_metadata_impl = generate_frame_meta_trait_impl(
        args,
        name,
        symbol.protocol,
        symbol.kind,
        symbol.fields.clone().skip(4),
    );
    let builder_impl = generate_builder_pattern(args, symbol);
    let dispatch_value = symbol.dispatch_value;

    let metadata = &args.frame_metadata_path();
    let protocol_id = &args.protocol_id_path();
    let protocol = symbol.protocol;
    let kind = symbol.kind;
    let sdk_path = args.creamy_sdk_path;
    quote! {
        $sdk_path::impl_typed_frame! {
            __Raw$name {
                $raw_fields
            }
        }

        impl __Raw$name {
            pub(super) fn into_parts(self) -> ($metadata, $name) {
                (
                    $metadata {
                        destination: self.destination,
                        protocol: self.protocol,
                        sender: self.sender,
                        kind: self.kind,
                    },
                    $name {
                        $parts_fields
                    }
                )
            }
        }

        $docs
        $derive
        $(if is_zero_sized {
            pub struct $name;
        } else {
            pub struct $name {
                $user_fields
            }
        })

        impl $name {
            #[doc(hidden)]
            pub const DISPATCH_VALUE: u32 = $dispatch_value;
            pub const PREPARED: __Raw$name = {
                let mut bytes = [0u8; size_of::<__Raw$name>()];
                bytes[0] = 1;
                bytes[1] = 1;
                bytes[2] = 1;
                bytes[3] = 1;
                let mut value = unsafe { core::mem::transmute::<[u8; size_of::<__Raw$name>()], __Raw$name>(bytes) };
                value.protocol = $protocol_id::new_u8($protocol).unwrap();
                value.kind = $kind;
                value
            };
        }

        $frame_metadata_impl
        $builder_impl
    }
}

use creamy_libgen::{
    SymbolIterator,
    prelude::SpecialType,
    proxy::{EnrichedFieldSymbol, EnrichedFieldType, EnrichedMessageSymbol},
};
use genco::{lang::rust::Tokens, quote};

use super::field_entry;
use crate::{args::Args, derive::generate_derive, path_to_string, symbols::generate_docs};

pub fn generate_builder_pattern<'s, I>(args: &Args, symbol: &EnrichedMessageSymbol<'s, I>) -> Tokens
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
    let size = args.message_size_path();
    quote! {
        impl __Raw$n {
            const _ASSERT_SIZE: () = {
                assert!(size_of::<__Raw$n>() == $size);
            };

            $functions
        }
    }
}

fn generate_message_trait_impl<'s>(
    args: &Args,
    message: &str,
    protocol: u8,
    kind: u8,
    fields: impl Iterator<Item = EnrichedFieldSymbol<'s>>,
) -> Tokens {
    let protocol_id = &args.protocol_id_path();
    let t = args.message_trait_path();
    let atomic = args.atomic_impl_path();
    let atomic_trait = args.atomic_message_trait_path();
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
        impl $t for $message {
            const PROTOCOL: $protocol_id = $protocol_id::new_u8($protocol).unwrap();
            const KIND: u8 = $kind;
            type Type = $atomic;
        }

        impl $atomic_trait for $message {
            type Raw = __Raw$message;
            fn to_raw(self) -> Self::Raw {
                __Raw$message {
                    dst: $subscriber_id::new_u8(1).unwrap(),
                    protocol: $protocol_id::new_u8($protocol).unwrap(),
                    kind: $kind,
                    src: $subscriber_id::new_u8(1).unwrap(),
                    $fields
                }
            }
        }
    }
}

pub fn generate_typed_message_trait_impl(args: &Args, message: &str) -> Tokens {
    let t = args.typed_message_trait_path();
    let sub_id = args.subscriber_id_path();
    let protocol_id = args.protocol_id_path();
    quote! {
        impl $t for __Raw$message {
            fn dst(&self) -> u8 {
                self.dst.as_u8()
            }

            fn with_dst(&mut self, value: $sub_id) -> &mut Self {
                self.dst = value;
                self
            }

            fn src(&self) -> u8 {
                self.src.as_u8()
            }

            fn protocol(&self) -> u8 {
                self.protocol.as_u8()
            }

            fn with_protocol(&mut self, value: $protocol_id) -> &mut Self {
                self.protocol = value;
                self
            }

            fn kind(&self) -> u8 {
                self.kind
            }

            fn with_kind(&mut self, value: u8) -> &mut Self {
                self.kind = value;
                self
            }
        }
    }
}

pub fn generate_basic_field_list<'s>(
    args: &Args,
    fields: impl Iterator<Item = EnrichedFieldSymbol<'s>>,
) -> Vec<Tokens> {
    fields
        .map(|f| {
            let t = match f.kind {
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

            field_entry(f.name, &t, f.metadata.padding, &f.docs)
        })
        .collect::<Vec<_>>()
}

pub fn generate_single_message<'s, I>(args: &Args, symbol: &EnrichedMessageSymbol<'s, I>) -> Tokens
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let name = symbol.name;
    let docs = generate_docs(symbol.docs);
    let derive = generate_derive(args, &[]);
    let raw_fields = generate_basic_field_list(args, symbol.fields.clone());
    let user_fields = generate_basic_field_list(args, symbol.fields.clone().skip(4));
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

    let typed_message_impl = generate_typed_message_trait_impl(args, name);
    let message_impl = generate_message_trait_impl(
        args,
        name,
        symbol.protocol,
        symbol.kind,
        symbol.fields.clone().skip(4),
    );
    let builder_impl = generate_builder_pattern(args, symbol);
    let dispatch_value = symbol.dispatch_value;

    let metadata = &args.message_metadata_path();
    let protocol_id = &args.protocol_id_path();
    let protocol = symbol.protocol;
    let kind = symbol.kind;
    quote! {
        #[doc(hidden)]
        #[derive(Debug, Copy, Clone)]
        #[repr(C, align(32))]
        pub struct __Raw$name {
            $raw_fields
        }

        impl __Raw$name {
            pub(super) fn into_parts(self) -> ($metadata, $name) {
                (
                    $metadata {
                        dst: self.dst,
                        protocol: self.protocol,
                        src: self.src,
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

        $typed_message_impl
        $message_impl
        $builder_impl
    }
}

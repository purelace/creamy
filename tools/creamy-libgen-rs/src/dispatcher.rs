use creamy_libgen::{Message, Path};
use genco::{lang::rust::Tokens, quote};
use heck::ToSnakeCase;

use crate::{Args, path_to_string};

pub fn generate_dispatcher<P, M>(args: &Args, protocols: P, messages: M) -> Tokens
where
    P: Iterator<Item = Path>,
    M: Iterator<Item = Message>,
{
    let mut trait_functions = vec![];
    let mut match_branches = vec![];

    let mut enable_match_branches = vec![];
    let mut disable_match_branches = vec![];

    let mut fields = vec![];
    let mut fields_default = vec![];

    let metadata = &args.message_metadata_path();

    for path in protocols {
        let postfix = &match &path {
            Path::Global { name } => name.to_snake_case(),
            Path::Absolute { components } => components[components.len() - 2].to_snake_case(),
        };

        trait_functions.push(quote! {
            fn store_metadata(&mut self, metadata: $metadata) {}
            fn on_$(postfix)_protocol_enabled(&mut self) {}
            fn on_$(postfix)_protocol_disabled(&mut self) {}
        });

        let path = &path_to_string(&args.module_name, &path);
        enable_match_branches.push(quote! {
            $path => {
                handler.on_$(postfix)_protocol_enabled();
            }
        });
        disable_match_branches.push(quote! {
            $path => {
                handler.on_$(postfix)_protocol_disabled();
            }
        });
    }

    let mut index = 0;
    for Message { path, is_stream } in messages {
        let postfix = &match &path {
            Path::Global { name } => name.to_snake_case(),
            Path::Absolute { components } => components.last().unwrap().to_snake_case(),
        };
        let cast_message = args.cast_message_fn_path();

        if is_stream {
            let pool = &args.stream_pool_path();
            let Path::Absolute { mut components } = path.clone() else {
                unreachable!();
            };
            components.insert(
                components.len() - 1,
                components[components.len() - 1].to_snake_case(),
            );

            let path = Path::Absolute { components };
            let path = &path_to_string(&args.module_name, &path);

            let typed_pool = &format!("{pool}<{path}>");
            fields.push(quote!(pool$index: $typed_pool,));

            let typed_pool = &format!("{pool}::<{path}>");
            fields_default.push(quote!(pool$index: $typed_pool::default(),));

            trait_functions.push(quote! {
                fn handle_$postfix(&mut self, message: $(path));
            });

            match_branches.push(quote! {
                $path::DISPATCH_VALUE => {
                    let message = $cast_message(message);
                    let Some(result) = self.pool$index.accept_message(&message) else {
                        return;
                    };

                    match result {
                        Ok(mut c) => {
                            handler.store_metadata($metadata {
                                dst: message.dst,
                                protocol: message.protocol,
                                src: message.src,
                                kind: message.kind,
                            });
                            handler.handle_$postfix(c);
                        },
                        Err(e) => {
                            handler.handle_reader_error(e);
                        }
                    }
                }
            });

            index += 1;
        } else {
            let kind = &path_to_string(&args.module_name, &path);
            trait_functions.push(quote! {
                fn handle_$postfix(&mut self, message: $kind);
            });

            let mut out = path.clone();
            let Path::Absolute { components } = &mut out else {
                unreachable!();
            };

            let s = components.last_mut().unwrap();
            s.insert_str(0, "__Raw");
            let out = path_to_string(&args.module_name, &out);

            match_branches.push(quote! {
                $kind::DISPATCH_VALUE => {
                    let (metadata, message) = $cast_message::<$out, _>(message).into_parts();
                    handler.store_metadata(metadata);
                    handler.handle_$postfix(message);
                }
            });
        }
    }

    let untyped_message = &args.untyped_message_path();
    let delegate_trait = args.dispatch_delegate_trait_path();
    let stream_reader_error = args.stream_reader_error_path();
    quote! {
        pub trait MessageHandler {
            $trait_functions
            fn handle_unknown_message(&mut self, dispatch_value: u32, message: $untyped_message) {}
            fn handle_reader_error(&mut self, error: $stream_reader_error) {}
        }

        pub struct Dispatcher<T: MessageHandler> {
            $fields
            _phantom: core::marker::PhantomData<T>,
        }

        impl<T: MessageHandler> Default for Dispatcher<T> {
            fn default() -> Self {
                Self {
                    $fields_default
                    _phantom: core::marker::PhantomData,
                }
            }
        }

        impl<T: MessageHandler> $delegate_trait for Dispatcher<T> {
            type Handler = T;

            #[inline(always)]
            fn dispatch_message(&mut self, dispatch_value: u32, message: $untyped_message, handler: &mut Self::Handler) {
                match dispatch_value {
                    $match_branches
                    _ => handler.handle_unknown_message(dispatch_value, message)
                }
            }

            #[inline(always)]
            fn handle_on_protocol_enabled_event(protocol_id: u8, handler: &mut Self::Handler) {
                match protocol_id {
                    $enable_match_branches
                    _ => {}
                }
            }

            #[inline(always)]
            fn handle_on_protocol_disabled_event(protocol_id: u8, handler: &mut Self::Handler) {
                match protocol_id {
                    $disable_match_branches
                    _ => {}
                }
            }
        }
    }
}

use creamy_libgen::{Frame, Path};
use genco::{lang::rust::Tokens, quote};
use heck::ToSnakeCase;

use crate::{Args, path_to_string};

pub fn generate_dispatcher<P, M>(args: &Args, protocols: P, frames: M) -> Tokens
where
    P: Iterator<Item = Path>,
    M: Iterator<Item = Frame>,
{
    let mut trait_functions = vec![];
    let mut match_branches = vec![];

    let mut enable_match_branches = vec![];
    let mut disable_match_branches = vec![];

    let mut fields = vec![];
    let mut fields_default = vec![];

    let metadata = &args.frame_metadata_path();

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
    for Frame { path, is_stream } in frames {
        let postfix = &match &path {
            Path::Global { name } => name.to_snake_case(),
            Path::Absolute { components } => components.last().unwrap().to_snake_case(),
        };
        let cast_frame = args.cast_frame_fn_path();

        if is_stream {
            let pool = &args.stream_pool_path();
            let path = &path_to_string(&args.module_name, &path);

            let typed_pool = &format!("{pool}<{path}>");
            fields.push(quote!(pool$index: $typed_pool,));

            let typed_pool = &format!("{pool}::<{path}>");
            fields_default.push(quote!(pool$index: $typed_pool::default(),));

            trait_functions.push(quote! {
                fn handle_$postfix(&mut self, frame: $(path));
            });

            match_branches.push(quote! {
                $path::DISPATCH_VALUE => {
                    let frame = $cast_frame(frame);
                    let Some(result) = self.pool$index.accept_frame(&frame) else {
                        return;
                    };

                    match result {
                        Ok(mut c) => {
                            handler.store_metadata($metadata {
                                destination: frame.destination,
                                protocol: frame.protocol,
                                sender: frame.sender,
                                kind: frame.kind,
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
                fn handle_$postfix(&mut self, frame: $kind);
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
                    let (metadata, frame) = $cast_frame::<$out, _>(frame).into_parts();
                    handler.store_metadata(metadata);
                    handler.handle_$postfix(frame);
                }
            });
        }
    }

    let untyped_frame = &args.untyped_frame_path();
    let delegate_trait = args.dispatch_delegate_trait_path();
    let stream_reader_error = args.stream_reader_error_path();
    quote! {
        pub trait FrameHandler {
            $trait_functions
            fn handle_unknown_frame(&mut self, dispatch_value: u32, frame: $untyped_frame) {}
            fn handle_reader_error(&mut self, error: $stream_reader_error) {}
        }

        pub struct Dispatcher<T: FrameHandler> {
            $fields
            _phantom: core::marker::PhantomData<T>,
        }

        impl<T: FrameHandler> Default for Dispatcher<T> {
            fn default() -> Self {
                Self {
                    $fields_default
                    _phantom: core::marker::PhantomData,
                }
            }
        }

        impl<T: FrameHandler> $delegate_trait for Dispatcher<T> {
            type Handler = T;

            #[inline(always)]
            fn dispatch_frame(&mut self, dispatch_value: u32, frame: $untyped_frame, handler: &mut Self::Handler) {
                match dispatch_value {
                    $match_branches
                    _ => handler.handle_unknown_frame(dispatch_value, frame)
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

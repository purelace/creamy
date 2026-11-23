mod content;
mod lightweight;
mod writer;

use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedMessageSymbol, MessageType},
};
use genco::{lang::rust::Tokens, quote};
use heck::ToSnakeCase;

use self::{content::generate_stream_content, lightweight::generate_lightweight_content};
use crate::Args;

pub fn generate_stream_module<'s, F, C>(
    args: &Args,
    symbol: EnrichedMessageSymbol<'s, F, C>,
) -> Tokens
where
    F: SymbolIterator<EnrichedFieldSymbol<'s>>,
    C: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let MessageType::Stream {
        serialization_layout,
        content,
        lightweight,
        ..
    } = symbol.message_type
    else {
        unreachable!();
    };

    let n = symbol.name;
    let mn = symbol.name.to_snake_case();
    let lightweight = generate_lightweight_content(args, n, content.clone(), lightweight);
    let content = generate_stream_content(
        args,
        symbol.name,
        serialization_layout.clone(),
        content,
        symbol.dispatch_value,
        symbol.protocol,
        symbol.kind,
    );
    quote! {
        pub mod $mn {
            extern crate alloc;

            $content

            $lightweight
        }
    }
}

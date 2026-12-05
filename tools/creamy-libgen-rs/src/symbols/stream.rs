mod content;

pub use content::build_sum;
use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedMessageSymbol, MessageType},
};
use genco::{lang::rust::Tokens, quote};
use heck::ToSnakeCase;

use self::content::generate_stream_content;
use crate::Args;

pub fn generate_stream_module<'s, F>(args: &Args, symbol: EnrichedMessageSymbol<'s, F>) -> Tokens
where
    F: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let MessageType::Stream { .. } = symbol.message_type else {
        unreachable!();
    };

    let mn = symbol.name.to_snake_case();
    let content = generate_stream_content(args, symbol);
    quote! {
        pub mod $mn {
            extern crate alloc;
            $content
        }
    }
}

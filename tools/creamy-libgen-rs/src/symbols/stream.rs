mod content;

use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedMessageSymbol, MessageType},
};
use genco::lang::rust::Tokens;

use self::content::generate_stream_content;
use crate::Args;

pub fn generate_stream_module<'s, F>(args: &Args, symbol: EnrichedMessageSymbol<'s, F>) -> Tokens
where
    F: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let MessageType::Stream { .. } = symbol.message_type else {
        unreachable!();
    };

    generate_stream_content(args, symbol)
}

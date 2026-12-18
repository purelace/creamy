mod content;

use creamy_libgen::{
    SymbolIterator,
    proxy::{EnrichedFieldSymbol, EnrichedFrameSymbol, FrameType},
};
use genco::lang::rust::Tokens;

use self::content::generate_stream_content;
use crate::Args;

pub fn generate_stream_module<'s, F>(args: &Args, symbol: EnrichedFrameSymbol<'s, F>) -> Tokens
where
    F: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    let FrameType::Stream { .. } = symbol.frame_type else {
        unreachable!();
    };

    generate_stream_content(args, symbol)
}

use creamy_xmlc::symbols::StreamMetadata;

use super::EnrichedFieldSymbol;
use crate::SymbolIterator;

pub enum MessageType {
    Single,
    Stream { metadata: StreamMetadata },
}

pub struct EnrichedMessageSymbol<'s, I>
where
    I: SymbolIterator<EnrichedFieldSymbol<'s>>,
{
    pub docs: &'s [String],
    pub name: &'s str,
    /* Constant Values */
    pub protocol: u8,
    pub kind: u8,
    pub dispatch_value: u32,

    pub fields: I,
    pub message_type: MessageType,
}

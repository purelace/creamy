use creamy_xmlc::symbols::StructMetadata;

use super::EnrichedFieldSymbol;

#[derive(Clone)]
pub struct EnrichedStructSymbol<'s, I>
where
    I: Iterator<Item = EnrichedFieldSymbol<'s>>,
{
    pub docs: &'s [String],
    pub name: &'s str,
    pub metadata: StructMetadata,
    pub fields: I,
}

#[derive(Clone)]
pub struct EnrichedStructViewSymbol<'s, I>
where
    I: Iterator<Item = EnrichedFieldSymbol<'s>>,
{
    pub name: &'s str,
    pub fields: I,
}

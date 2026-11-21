use creamy_xmlc::symbols::ObjectMetadata;

use super::EnrichedFieldSymbol;

#[derive(Clone)]
pub struct EnrichedObjectSymbol<'s, I>
where
    I: Iterator<Item = EnrichedFieldSymbol<'s>>,
{
    pub name: &'s str,
    pub metadata: ObjectMetadata,
    pub fields: I,
}

#[derive(Clone)]
pub struct EnrichedLightweightObjectSymbol<'s, I>
where
    I: Iterator<Item = EnrichedFieldSymbol<'s>>,
{
    pub name: &'s str,
    pub fields: I,
}

use creamy_xmlc::{
    symbols::OptionSymbol,
    utils::strpool::{StringPool, StringPoolResolver},
};

use crate::SymbolIterator;

#[derive(Debug, PartialEq, Eq)]
pub enum FlagUnderlyingType {
    U8,
    U16,
    U32,
    U64,
    U128,
}

pub struct EnrichedFlagsSymbol<'s, I>
where
    I: Iterator<Item = Flag<'s>>,
{
    pub docs: &'s [String],
    pub name: &'s str,
    pub underlying_type: FlagUnderlyingType,
    pub options: I,
}

pub struct Flag<'s> {
    pub docs: &'s [String],
    pub name: &'s str,
}

#[derive(Clone)]
pub struct OptionList<'s> {
    pool: &'s StringPool,
    slice: &'s [OptionSymbol],
    index: usize,
}

impl<'s> OptionList<'s> {
    #[must_use]
    pub const fn new(pool: &'s StringPool, slice: &'s [OptionSymbol]) -> Self {
        Self {
            pool,
            slice,
            index: 0,
        }
    }
}

impl<'s> Iterator for OptionList<'s> {
    type Item = Flag<'s>;

    fn next(&mut self) -> Option<Self::Item> {
        if self.index >= self.slice.len() {
            return None;
        }

        let item = &self.slice[self.index];
        self.index += 1;

        Some(Flag {
            docs: &item.docs,
            name: item.ident.value.resolve(self.pool),
        })
    }
}

impl<'s> SymbolIterator<Flag<'s>> for OptionList<'s> {}

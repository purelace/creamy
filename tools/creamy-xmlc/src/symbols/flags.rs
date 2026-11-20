use crate::utils::strpool::StringId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagsSymbol {
    pub ident: StringId,
    pub options: Box<[StringId]>,
}

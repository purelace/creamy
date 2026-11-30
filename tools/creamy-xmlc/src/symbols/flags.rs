use crate::utils::strpool::StringId;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionSymbol {
    pub docs: Box<[String]>,
    pub ident: StringId,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagsSymbol {
    pub docs: Box<[String]>,
    pub ident: StringId,
    pub options: Box<[OptionSymbol]>,
}

use super::IdentifierSymbol;
use crate::tokenizer::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OptionSymbol {
    pub span: Span,
    pub docs: Box<[String]>,
    pub ident: IdentifierSymbol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlagsSymbol {
    pub full_span: Span,
    pub keyword_span: Span,
    pub docs: Box<[String]>,
    pub ident: IdentifierSymbol,
    pub options: Box<[OptionSymbol]>,
}

//#![deny(clippy::todo)]

use std::iter::Peekable;

use crate::{
    Diagnostics,
    error::SyntaxError,
    tokenizer::{Span, Token, Tokenizer},
};

macro_rules! any {
    ($($element:ident),* $(,)?) => {
        &[$(
            Token::$element(Span::default()),
        )*]
    };
}

macro_rules! any_matches {
    (
        $token:ident,
        $($element:ident),* $(,)?) => {{
            const SLICE: &[Token] = &[$(
                Token::$element(Span::new(0, 0)),
            )*];
            SLICE.iter().any(|t| t.matches($token))
        }
    };
}

macro_rules! try_consume_delimiter_with {
    ($name:ident, $type:ident, $expected:expr) => {
        fn $name(&mut self, center: Span, diag: &mut Diagnostics) -> Span {
            match self.tokenizer.peek() {
                Some(&Token::$type(span)) => {
                    self.tokenizer.next();
                    span
                }
                Some(_) => {
                    let span = Span::new(center.offset() + 1, 1);
                    diag.report_err::<()>(SyntaxError::MissingDelimiter {
                        expected: $expected,
                        span: span.into(),
                    });
                    span
                }
                None => self.eof_span(),
            }
        }
    };
}

macro_rules! try_consume_delimiter {
    ($name:ident, $type:ident, $expected:expr) => {
        fn $name(&mut self, diag: &mut Diagnostics) -> Span {
            match self.tokenizer.peek() {
                Some(&Token::$type(span)) => {
                    self.tokenizer.next();
                    span
                }
                Some(other) => {
                    let span = Span::new(other.span().offset().saturating_sub(1), 1);
                    diag.report_err::<()>(SyntaxError::MissingDelimiter {
                        expected: $expected,
                        span: span.into(),
                    });
                    span
                }
                None => self.eof_span(),
            }
        }
    };
}

pub trait Node: core::fmt::Debug {
    fn span(&self) -> Span;
}

macro_rules! impl_node {
    ($ident:ident, $field:ident) => {
        impl Node for $ident<'_> {
            fn span(&self) -> Span {
                self.$field
            }
        }
    };
}

#[derive(Debug)]
pub enum Parsed<T: Node> {
    Ok(T),
    Broken(Span),
}

impl<T: Node> Node for Parsed<T> {
    fn span(&self) -> Span {
        match self {
            Parsed::Ok(node) => node.span(),
            Parsed::Broken(span) => *span,
        }
    }
}

impl<T: Clone + Node> Clone for Parsed<T> {
    fn clone(&self) -> Self {
        match self {
            Self::Ok(node) => Self::Ok(node.clone()),
            Self::Broken(span) => Self::Broken(*span),
        }
    }
}

#[derive(Debug, Clone)]
pub struct IdentifierNode<'src> {
    pub value: &'src str,
    pub span: Span,
}
impl_node!(IdentifierNode, span);

#[derive(Debug)]
pub struct NumberNode<'src> {
    pub value: &'src str,
    pub span: Span,
}
impl_node!(NumberNode, span);

#[derive(Debug)]
pub struct StringNode<'src> {
    pub value: &'src str,
    pub span: Span,
}
impl_node!(StringNode, span);

#[derive(Debug)]
pub enum DefineValueNode<'src> {
    String(StringNode<'src>),
    Number(NumberNode<'src>),
}

impl Node for DefineValueNode<'_> {
    fn span(&self) -> Span {
        match self {
            DefineValueNode::String(node) => node.span(),
            DefineValueNode::Number(node) => node.span(),
        }
    }
}

#[derive(Debug)]
pub struct DirectiveNode<'src> {
    pub ident: Parsed<IdentifierNode<'src>>,
    pub value: Parsed<DefineValueNode<'src>>,
}

#[allow(unused)]
#[derive(Debug)]
pub enum AttributeParameterValueNode<'src> {
    Number(NumberNode<'src>),
    String(StringNode<'src>),
}

#[allow(unused)]
#[derive(Debug)]
pub struct NamedAttributeParameterNode<'src> {
    pub span: Span,
    pub ident: IdentifierNode<'src>,
    pub value: AttributeParameterValueNode<'src>,
}

#[allow(unused)]
#[derive(Debug)]
pub enum AttributeParameterListNode<'src> {
    Unnamed(AttributeParameterValueNode<'src>),
    Named(Vec<NamedAttributeParameterNode<'src>>),
}

#[allow(unused)]
#[derive(Debug)]
pub struct AttributeNode<'src> {
    pub span: Span,
    pub ident: IdentifierNode<'src>,
    pub parameters: Option<AttributeParameterListNode<'src>>,
}

#[derive(Debug, Default)]
pub struct AttributeListNode<'src> {
    pub inner: Vec<AttributeNode<'src>>,
}

#[derive(Debug)]
pub struct StaticArrayNode<'src> {
    pub span: Span,
    pub kind: Parsed<IdentifierNode<'src>>,
    pub size: Parsed<NumberNode<'src>>,
}
impl_node!(StaticArrayNode, span);

#[derive(Debug)]
pub enum TypeRefNode<'src> {
    Identifier(Parsed<IdentifierNode<'src>>),
    StaticArray(StaticArrayNode<'src>),
    DynamicArray {
        keyword: Span,
        kind: Box<Parsed<TypeRefNode<'src>>>,
    },
}

impl Node for TypeRefNode<'_> {
    fn span(&self) -> Span {
        match self {
            TypeRefNode::Identifier(node) => node.span(),
            TypeRefNode::StaticArray(node) => node.span(),
            TypeRefNode::DynamicArray { kind, .. } => kind.span(),
        }
    }
}

impl<'src> TypeRefNode<'src> {
    pub fn ident(&self) -> Parsed<IdentifierNode<'src>> {
        match self {
            TypeRefNode::Identifier(n) => n.clone(),
            TypeRefNode::StaticArray(n) => n.kind.clone(),
            TypeRefNode::DynamicArray { kind, .. } => match kind.as_ref() {
                Parsed::Ok(n) => n.ident(),
                Parsed::Broken(span) => Parsed::Broken(*span),
            },
        }
    }
}

#[derive(Debug)]
pub struct FieldNode<'src> {
    pub span: Span,
    pub docs: Vec<Span>,
    pub ident: Parsed<IdentifierNode<'src>>,
    pub kind: Parsed<TypeRefNode<'src>>,
}

#[derive(Debug)]
pub struct StructNode<'src> {
    pub full_span: Span,
    pub keyword_span: Span,
    pub docs: Vec<Span>,
    pub attributes: Vec<AttributeListNode<'src>>,
    pub ident: Parsed<IdentifierNode<'src>>,
    pub fields: Vec<FieldNode<'src>>,
}

#[derive(Debug)]
pub struct VariantNode<'src> {
    pub span: Span,
    pub docs: Vec<Span>,
    pub ident: Parsed<IdentifierNode<'src>>,
    pub value: Parsed<NumberNode<'src>>,
}

#[derive(Debug)]
pub struct ModifierNode<'src> {
    pub ident: Parsed<IdentifierNode<'src>>,
}

#[derive(Debug)]
pub struct EnumNode<'src> {
    pub full_span: Span,
    pub keyword_span: Span,
    pub docs: Vec<Span>,
    pub attributes: Vec<AttributeListNode<'src>>,
    pub modifier: ModifierNode<'src>,
    pub ident: Parsed<IdentifierNode<'src>>,
    pub variants: Vec<VariantNode<'src>>,
}

#[derive(Debug)]
pub struct OptionNode<'src> {
    pub full_span: Span,
    pub docs: Vec<Span>,
    pub ident: Parsed<IdentifierNode<'src>>,
}

#[derive(Debug)]
pub struct FlagsNode<'src> {
    pub full_span: Span,
    pub keyword_span: Span,
    pub docs: Vec<Span>,
    pub attributes: Vec<AttributeListNode<'src>>,
    pub ident: Parsed<IdentifierNode<'src>>,
    pub options: Vec<OptionNode<'src>>,
}

#[derive(Debug)]
pub enum MessageNodeType {
    Inc,
    Out,
    Dup,
}

#[derive(Debug)]
pub struct MessageNode<'src> {
    pub full_span: Span,
    pub keyword_span: Span,
    pub docs: Vec<Span>,
    pub attributes: Vec<AttributeListNode<'src>>,
    pub ident: Parsed<IdentifierNode<'src>>,
    pub fields: Vec<FieldNode<'src>>,
    pub return_type: Option<Parsed<IdentifierNode<'src>>>,
    pub kind: MessageNodeType,
}

#[derive(Debug)]
pub enum ComplexType<'src> {
    Struct(StructNode<'src>),
    Message(MessageNode<'src>),
}

impl ComplexType<'_> {
    pub const fn ident(&self) -> &Parsed<IdentifierNode<'_>> {
        match self {
            ComplexType::Struct(n) => &n.ident,
            ComplexType::Message(n) => &n.ident,
        }
    }

    pub const fn fields(&self) -> &[FieldNode<'_>] {
        match self {
            ComplexType::Struct(n) => n.fields.as_slice(),
            ComplexType::Message(n) => n.fields.as_slice(),
        }
    }
}

struct PeekableTokenizer<'src> {
    tokenizer: Peekable<Tokenizer<'src>>,
    previous_span: Span,
    documentation: Vec<Span>,
}

impl PeekableTokenizer<'_> {
    fn next(&mut self) -> Option<Token> {
        for token in self.tokenizer.by_ref() {
            if let Token::Documentation(span) = token {
                self.documentation.push(span);
                continue;
            }

            self.previous_span = token.span();
            return Some(token);
        }

        None
    }

    fn peek(&mut self) -> Option<&Token> {
        self.tokenizer.peek()
    }

    fn take_docs(&mut self) -> Vec<Span> {
        core::mem::take(&mut self.documentation)
    }
}

pub struct SyntaxTreeBuilder<'src> {
    source: &'src str,
    tokenizer: PeekableTokenizer<'src>,
    eof_reported: bool,
}

impl<'src> SyntaxTreeBuilder<'src> {
    pub fn new(source: &'src str) -> Self {
        Self {
            source,
            tokenizer: PeekableTokenizer {
                tokenizer: Tokenizer::new(source).peekable(),
                previous_span: Span::default(),
                documentation: vec![],
            },
            eof_reported: false,
        }
    }

    pub fn run(mut self, diag: &mut Diagnostics) -> SyntaxTree<'src> {
        let mut tree = SyntaxTree::default();
        let mut attributes: Vec<AttributeListNode<'src>> = Vec::new();

        while let Some(token) = self.tokenizer.next() {
            match token {
                // directive
                Token::Hash(_) => {
                    tree.directives.push(self.parse_directive_node());
                }

                // keyword
                Token::Ident(span) => {
                    let docs = self.tokenizer.take_docs();
                    match self.slice_for(span) {
                        "flags" => tree.flags.push(self.consume_flags(
                            span,
                            docs,
                            core::mem::take(&mut attributes),
                            diag,
                        )),
                        "enum" => tree.enums.push(self.consume_enum(
                            span,
                            docs,
                            core::mem::take(&mut attributes),
                            diag,
                        )),
                        "struct" => tree.complex.push(self.consume_struct(
                            span,
                            docs,
                            core::mem::take(&mut attributes),
                            diag,
                        )),
                        "inc" => tree.complex.push(self.consume_message(
                            span,
                            MessageNodeType::Inc,
                            docs,
                            core::mem::take(&mut attributes),
                            diag,
                        )),
                        "out" => tree.complex.push(self.consume_message(
                            span,
                            MessageNodeType::Out,
                            docs,
                            core::mem::take(&mut attributes),
                            diag,
                        )),
                        "dup" => tree.complex.push(self.consume_message(
                            span,
                            MessageNodeType::Dup,
                            docs,
                            core::mem::take(&mut attributes),
                            diag,
                        )),
                        other => {
                            diag.report_err::<()>(SyntaxError::UnknownKeyword {
                                actual: other.to_string(),
                                span: span.into(),
                            });
                        }
                    }
                }

                u => {
                    diag.report_err::<()>(SyntaxError::UnexpectedToken {
                        expected: "type or documentation",
                        span: u.span().into(),
                    });
                }
            }
        }

        tree
    }

    const fn eof_span(&self) -> Span {
        let offset = self.tokenizer.previous_span.offset();
        Span::new(offset, 1)
    }

    const fn eof_token<T: Node>(&self) -> Parsed<T> {
        Parsed::Broken(self.eof_span())
    }

    fn report_eof(&mut self, diag: &mut Diagnostics) {
        if self.eof_reported {
            return;
        }
        self.eof_reported = true;
        diag.report_err::<()>(SyntaxError::UnexpectedEOF {
            span: self.eof_span().into(),
        });
    }

    fn slice_for(&self, span: Span) -> &'src str {
        &self.source[span.as_range()]
    }

    fn fallback<T: Node>(&mut self, other: &Token, slice: &[Token]) -> Parsed<T> {
        match self.skip_until(slice) {
            Some(token) => Parsed::Broken(Span::extend(other.span(), token.span())),
            None => Parsed::Broken(other.span()),
        }
    }

    fn consume_ident_or_skip_until(&mut self, slice: &[Token]) -> Parsed<IdentifierNode<'src>> {
        match self.tokenizer.next() {
            Some(Token::Ident(span)) => Parsed::Ok(IdentifierNode {
                value: self.slice_for(span),
                span,
            }),
            Some(other) => self.fallback(&other, slice),
            None => self.eof_token(),
        }
    }

    fn consume_number_or_skip_until(&mut self, slice: &[Token]) -> Parsed<NumberNode<'src>> {
        match self.tokenizer.next() {
            Some(Token::Number(span)) => Parsed::Ok(NumberNode {
                value: self.slice_for(span),
                span,
            }),
            Some(other) => self.fallback(&other, slice),
            None => self.eof_token(),
        }
    }

    fn consume_define_value_node(&mut self) -> Parsed<DefineValueNode<'src>> {
        match self.tokenizer.next() {
            Some(Token::String(span)) => Parsed::Ok(DefineValueNode::String(StringNode {
                value: self.slice_for(span),
                span,
            })),
            Some(Token::Number(span)) => Parsed::Ok(DefineValueNode::Number(NumberNode {
                value: self.slice_for(span),
                span,
            })),
            Some(other) => Parsed::Broken(other.span()),
            None => self.eof_token(),
        }
    }

    fn parse_directive_node(&mut self) -> DirectiveNode<'src> {
        DirectiveNode {
            ident: self.consume_ident_or_skip_until(any!(String, Number)),
            value: self.consume_define_value_node(),
        }
    }

    fn consume_equals(&mut self, diag: &mut Diagnostics) -> Result<(), Token> {
        // FIXME: basically, it's the current span, not the previous one
        let previous = self.tokenizer.previous_span;
        match self.tokenizer.next() {
            Some(Token::Equals(_)) | None => Ok(()),
            Some(other) => {
                let offset = previous.offset() + previous.length();
                diag.report_err::<()>(SyntaxError::UnexpectedToken {
                    expected: "=",
                    span: Span::new(offset, 1).into(),
                });
                Err(other)
            }
        }
    }

    fn consume_semicolon(&mut self, diag: &mut Diagnostics) -> Result<(), Token> {
        // FIXME: basically, it's the current span, not the previous one
        let previous = self.tokenizer.previous_span;
        match self.tokenizer.next() {
            Some(Token::Semicolon(_)) | None => Ok(()),
            Some(other) => {
                let offset = previous.offset() + previous.length();
                diag.report_err::<()>(SyntaxError::UnexpectedToken {
                    expected: ";",
                    span: Span::new(offset, 1).into(),
                });
                Err(other)
            }
        }
    }

    try_consume_delimiter!(try_consume_lbracket, LBracket, '[');
    try_consume_delimiter_with!(try_consume_rbracket, RBracket, ']');
    try_consume_delimiter!(try_consume_langle, LAngle, '<');
    try_consume_delimiter_with!(try_consume_rangle, RAngle, '>');
    try_consume_delimiter!(try_consume_lbrace, LBrace, '{');
    try_consume_delimiter_with!(try_consume_rbrace, RBrace, '}');

    fn consume_option_list_node(&mut self, diag: &mut Diagnostics) -> Vec<OptionNode<'src>> {
        let mut inner = Vec::new();

        loop {
            if let Some(Token::RBrace(_)) = self.tokenizer.peek() {
                break;
            }

            let ident = self.consume_ident_or_skip_until(any!(Comma, RBrace));
            inner.push(OptionNode {
                full_span: ident.span(),
                docs: self.tokenizer.take_docs(),
                ident,
            });

            match self.tokenizer.peek() {
                Some(Token::Comma(_)) => {
                    self.tokenizer.next();
                }
                Some(Token::RBrace(_)) => break,
                Some(_) => {
                    diag.report_err::<()>(SyntaxError::UnexpectedTokenWithList {
                        list: &[",", "}"],
                        span: {
                            let previous = self.tokenizer.previous_span;
                            Span::new(previous.offset() + 1, previous.length().saturating_sub(1))
                                .into()
                        },
                    });
                }
                None => {
                    self.report_eof(diag);
                    break;
                }
            }
        }

        inner
    }

    fn consume_flags(
        &mut self,
        keyword_span: Span,
        docs: Vec<Span>,
        attributes: Vec<AttributeListNode<'src>>,
        diag: &mut Diagnostics,
    ) -> FlagsNode<'src> {
        let ident = self.consume_ident_or_skip_until(any!(LBrace));
        let lbrace_span = self.try_consume_lbrace(diag);
        let options = self.consume_option_list_node(diag);
        let rbrace_span =
            self.try_consume_rbrace(options.last().map_or(lbrace_span, |n| n.ident.span()), diag);

        FlagsNode {
            full_span: Span::extend(keyword_span, rbrace_span),
            keyword_span,
            docs,
            attributes,
            ident,
            options,
        }
    }

    fn consume_modifier(&mut self, diag: &mut Diagnostics) -> ModifierNode<'src> {
        self.try_consume_lbracket(diag);
        let node = ModifierNode {
            ident: self.consume_ident_or_skip_until(any!(RBracket)),
        };
        let span = match &node.ident {
            Parsed::Ok(node) => node.span,
            Parsed::Broken(span) => *span,
        };

        self.try_consume_rbracket(span, diag);
        node
    }

    fn skip_until(&mut self, slice: &[Token]) -> Option<Token> {
        let mut token = None;
        while let Some(next_token) = self.tokenizer.peek() {
            if slice.iter().any(|t| t.matches(next_token)) {
                return token;
            }

            token = self.tokenizer.next();
        }

        token
    }

    fn consume_variant(&mut self, diag: &mut Diagnostics) -> VariantNode<'src> {
        let ident = self.consume_ident_or_skip_until(any!(Equals));
        let value = match self.consume_equals(diag) {
            Ok(()) => self.consume_number_or_skip_until(any!(Comma, RBrace)),
            Err(token) => match token {
                Token::Number(span) => Parsed::Ok(NumberNode {
                    value: self.slice_for(span),
                    span,
                }),
                _ => self.consume_number_or_skip_until(any!(Comma, RBrace)),
            },
        };

        VariantNode {
            span: Span::extend(ident.span(), value.span()),
            docs: self.tokenizer.take_docs(),
            ident,
            value,
        }
    }

    fn consume_variants_list_node(&mut self, diag: &mut Diagnostics) -> Vec<VariantNode<'src>> {
        let mut inner = Vec::new();

        loop {
            if let Some(Token::RBrace(_)) = self.tokenizer.peek() {
                break;
            }

            inner.push(self.consume_variant(diag));
            match self.tokenizer.peek() {
                Some(Token::RBrace(_)) => break,
                Some(Token::Comma(_)) => {
                    self.tokenizer.next();
                }
                Some(_) => {
                    diag.report_err::<()>(SyntaxError::UnexpectedTokenWithList {
                        list: &[",", "}"],
                        span: {
                            let previous = self.tokenizer.previous_span;
                            Span::new(previous.offset() + 1, previous.length().saturating_sub(1))
                                .into()
                        },
                    });
                }
                None => {
                    self.report_eof(diag);
                    break;
                }
            }
        }
        inner
    }

    fn consume_enum(
        &mut self,
        keyword_span: Span,
        docs: Vec<Span>,
        attributes: Vec<AttributeListNode<'src>>,
        diag: &mut Diagnostics,
    ) -> EnumNode<'src> {
        let modifier = self.consume_modifier(diag);
        let ident = self.consume_ident_or_skip_until(any!(LBrace));
        let lbrace_span = self.try_consume_lbrace(diag);
        let variants = self.consume_variants_list_node(diag);
        let rbrace_span =
            self.try_consume_rbrace(variants.last().map_or(lbrace_span, |n| n.span), diag);

        EnumNode {
            full_span: Span::extend(keyword_span, rbrace_span),
            keyword_span,
            docs,
            attributes,
            modifier,
            ident,
            variants,
        }
    }

    fn consume_type_ref_node_with(
        &mut self,
        diag: &mut Diagnostics,
        token: Token,
    ) -> Parsed<TypeRefNode<'src>> {
        // [x; y]
        // Array<..>
        // Iter

        match token {
            Token::Ident(span) => {
                let ident = self.slice_for(span);
                if ident == "Array" {
                    self.try_consume_langle(diag);
                    let kind = self.consume_type_ref_node(diag);
                    self.try_consume_rangle(kind.span(), diag);
                    Parsed::Ok(TypeRefNode::DynamicArray {
                        keyword: span,
                        kind: Box::new(kind),
                    })
                } else {
                    Parsed::Ok(TypeRefNode::Identifier(Parsed::Ok(IdentifierNode {
                        value: ident,
                        span,
                    })))
                }
            }
            Token::LBracket(lbracket_span) => {
                let kind = self.consume_ident_or_skip_until(any!(Semicolon));
                let size = match self.consume_semicolon(diag) {
                    Ok(()) => self.consume_number_or_skip_until(any!(RBracket)),
                    Err(err) => match err {
                        Token::Number(span) => Parsed::Ok(NumberNode {
                            value: self.slice_for(span),
                            span,
                        }),
                        _ => self.consume_number_or_skip_until(any!(RBracket)),
                    },
                };
                let rbracket_span = self.try_consume_rbracket(size.span(), diag);
                Parsed::Ok(TypeRefNode::StaticArray(StaticArrayNode {
                    span: Span::extend(lbracket_span, rbracket_span),
                    kind,
                    size,
                }))
            }
            _ => unreachable!(),
        }
    }

    fn consume_type_ref_node(&mut self, diag: &mut Diagnostics) -> Parsed<TypeRefNode<'src>> {
        match self.tokenizer.peek() {
            Some(token) => match *token {
                t @ (Token::Ident(_) | Token::LBracket(_)) => {
                    self.tokenizer.next();
                    self.consume_type_ref_node_with(diag, t)
                }
                other => {
                    let token = self.skip_until(any!(Comma, RBrace));
                    let span = match token {
                        Some(token) => token.span(),
                        None => other.span(),
                    };
                    diag.report_err::<()>(SyntaxError::UnexpectedToken {
                        expected: "type",
                        span: span.into(),
                    });
                    Parsed::Broken(span)
                }
            },
            None => self.eof_token(),
        }
    }

    fn consume_type_ref_or_skip_until(
        &mut self,
        diag: &mut Diagnostics,
        slice: &[Token],
    ) -> Parsed<TypeRefNode<'src>> {
        match self.consume_type_ref_node(diag) {
            Parsed::Ok(node) => Parsed::Ok(node),
            Parsed::Broken(span) => match self.skip_until(slice) {
                Some(token) => Parsed::Broken(Span::extend(span, token.span())),
                None => Parsed::Broken(span),
            },
        }
    }

    fn consume_field(&mut self, diag: &mut Diagnostics) -> FieldNode<'src> {
        let ident = self.consume_ident_or_skip_until(any!(Colon, Comma, RBrace));
        let kind = match self.tokenizer.peek() {
            Some(Token::Colon(_)) => {
                self.tokenizer.next();
                self.consume_type_ref_node(diag)
            }
            Some(&Token::Comma(span) | &Token::RBrace(span)) => {
                diag.report_err::<()>(SyntaxError::UnexpectedToken {
                    expected: "type",
                    span: span.into(),
                });
                Parsed::Broken(span)
            }
            Some(&token) => {
                self.tokenizer.next();
                diag.report_err::<()>(SyntaxError::UnexpectedToken {
                    expected: ":",
                    span: token.span().into(),
                });
                match token {
                    Token::Ident(_) => self.consume_type_ref_node_with(diag, token),
                    _ => self.consume_type_ref_or_skip_until(diag, any!(Comma, RBrace)),
                }
            }
            None => self.eof_token(),
        };

        FieldNode {
            span: Span::extend(ident.span(), kind.span()),
            docs: self.tokenizer.take_docs(),
            ident,
            kind,
        }
    }

    fn consume_field_list(&mut self, diag: &mut Diagnostics) -> Vec<FieldNode<'src>> {
        let mut inner = Vec::new();

        loop {
            if let Some(Token::RBrace(_)) = self.tokenizer.peek() {
                break;
            }

            inner.push(self.consume_field(diag));
            match self.tokenizer.peek() {
                Some(Token::RBrace(_)) => break,
                Some(Token::Comma(_)) => {
                    self.tokenizer.next();
                }
                Some(err) => {
                    if any_matches!(err, LBracket, Ident) {
                        diag.report_err::<()>(SyntaxError::UnexpectedTokenWithList {
                            list: &[",", "}"],
                            span: {
                                let previous = self.tokenizer.previous_span;
                                Span::new(
                                    previous.offset() + 1,
                                    previous.length().saturating_sub(1),
                                )
                                .into()
                            },
                        });
                    } else {
                        let err = err.span();
                        let span = match self.skip_until(any!(Comma, RBrace)) {
                            Some(token) => Span::extend(err, token.span()),
                            None => err,
                        };

                        diag.report_err::<()>(SyntaxError::UnexpectedTrailingTokens {
                            span: span.into(),
                        });

                        match self.tokenizer.next() {
                            Some(Token::Comma(_)) => {}
                            Some(Token::RBrace(_)) => break,
                            None => {
                                self.report_eof(diag);
                                break;
                            }
                            _ => unreachable!(),
                        }
                    }
                }
                None => {
                    self.report_eof(diag);
                    break;
                }
            }
        }

        inner
    }

    fn consume_struct(
        &mut self,
        keyword_span: Span,
        docs: Vec<Span>,
        attributes: Vec<AttributeListNode<'src>>,
        diag: &mut Diagnostics,
    ) -> ComplexType<'src> {
        let ident = self.consume_ident_or_skip_until(any!(LBrace));
        let lbrace_span = self.try_consume_lbrace(diag);
        let fields = self.consume_field_list(diag);
        let rbrace_span =
            self.try_consume_rbrace(fields.last().map_or(lbrace_span, |n| n.span), diag);

        ComplexType::Struct(StructNode {
            full_span: Span::extend(keyword_span, rbrace_span),
            keyword_span,
            docs,
            attributes,
            ident,
            fields,
        })
    }

    fn consume_message(
        &mut self,
        keyword_span: Span,
        kind: MessageNodeType,
        docs: Vec<Span>,
        attributes: Vec<AttributeListNode<'src>>,
        diag: &mut Diagnostics,
    ) -> ComplexType<'src> {
        let ident = self.consume_ident_or_skip_until(any!(LBrace, Hyphen));
        let return_type = match self.tokenizer.peek() {
            Some(Token::Hyphen(_)) => {
                self.tokenizer.next();
                match self.tokenizer.next() {
                    Some(Token::RAngle(_)) => Some(self.consume_ident_or_skip_until(any!(LBrace))),
                    Some(other) => todo!("other: {other:#?}"),
                    None => {
                        self.report_eof(diag);
                        None
                    }
                }
            }
            Some(Token::LBrace(_)) => None,
            Some(other) => todo!("other: {other:#?}"),
            None => {
                self.report_eof(diag);
                None
            }
        };
        let lbrace_span = self.try_consume_lbrace(diag);
        let fields = self.consume_field_list(diag);
        let rbrace_span =
            self.try_consume_rbrace(fields.last().map_or(lbrace_span, |n| n.span), diag);

        ComplexType::Message(MessageNode {
            full_span: Span::extend(keyword_span, rbrace_span),
            keyword_span,
            docs,
            attributes,
            ident,
            fields,
            return_type,
            kind,
        })
    }
}

#[derive(Default, Debug)]
pub struct SyntaxTree<'src> {
    pub directives: Vec<DirectiveNode<'src>>,
    pub flags: Vec<FlagsNode<'src>>,
    pub enums: Vec<EnumNode<'src>>,
    pub complex: Vec<ComplexType<'src>>,
}

impl SyntaxTree<'_> {
    pub fn type_count(&self) -> usize {
        self.flags.len()
            + self.enums.len()
            + self
                .complex
                .iter()
                .map(|n| usize::from(matches!(n, ComplexType::Struct(_))))
                .sum::<usize>()
    }
}

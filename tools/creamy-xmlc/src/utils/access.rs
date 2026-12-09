#![cfg_attr(coverage_nightly, coverage(off))]

use core::fmt::Display;

use crate::{
    Span,
    error::{Fallback, SemanticError},
};

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Access {
    /// Single provider - many consumers
    Public = 0,

    #[default]
    /// Single provider - single consumer
    Private = 1,
}

impl Access {
    #[must_use]
    pub const fn as_byte(self) -> u8 {
        match self {
            Access::Public => 0,
            Access::Private => 1,
        }
    }

    pub(crate) fn resolve(s: &str, span: Span) -> Result<Self, SemanticError> {
        match s {
            "Public" => Ok(Access::Public),
            "Private" => Ok(Access::Private),
            _ => Err(SemanticError::InvalidAccess { span: span.into() }),
        }
    }
}

impl Display for Access {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        let str = match self {
            Access::Public => "Public",
            Access::Private => "Private",
        };
        write!(f, "{str}")
    }
}

impl Fallback for Access {
    fn fallback() -> Self {
        Self::default()
    }
}

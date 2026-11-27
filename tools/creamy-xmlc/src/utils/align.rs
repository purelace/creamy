use creamy_binary::BinWrite;

/// # Available values:
/// * 0 `[000]` - 1 byte,
/// * 1 `[001]` - 2 bytes,
/// * 2 `[010]` - 4 bytes,
/// * 3 `[011]` - 8 bytes,
/// * 4 `[100]` - 16 bytes,
#[derive(BinWrite, Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Align {
    B1 = 0,
    B2 = 1,
    B4 = 2,
    B8 = 3,
    B16 = 4,
}

impl Align {
    #[must_use]
    pub const fn size(self) -> u64 {
        match self {
            Self::B1 => 1,
            Self::B2 => 2,
            Self::B4 => 4,
            Self::B8 => 8,
            Self::B16 => 16,
        }
    }

    #[must_use]
    pub const fn new(value: u64) -> Option<Self> {
        match value {
            1 => Some(Self::B1),
            2 => Some(Self::B2),
            4 => Some(Self::B4),
            8 => Some(Self::B8),
            16 => Some(Self::B16),
            _ => None,
        }
    }
}

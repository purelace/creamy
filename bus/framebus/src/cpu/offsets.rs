pub const MAX_SLICE_SIZE: usize = 5;
#[derive(Default, Debug, Copy, Clone)]
pub struct Offsets {
    pub avx512f: u8,
    pub avx2: u8,
    pub sse41: u8,
    pub scalar: u8,
    pub ignore: u8,
}

impl Offsets {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

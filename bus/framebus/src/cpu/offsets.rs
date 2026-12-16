pub const MAX_SLICE_SIZE: usize = 5;
#[derive(Default, Debug, Copy, Clone)]
pub struct Offsets {
    pub batch16: u8,
    pub batch8: u8,
    pub batch4: u8,
    pub single: u8,
    pub ignore: u8,
}

impl Offsets {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

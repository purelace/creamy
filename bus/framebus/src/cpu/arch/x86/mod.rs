use crate::cpu::arch::generic::batch::Batch;

define_strategy! {
    BatchStrategy,
    32.. => [avx512f | Batch<16>],
    8..32 => [avx2    | Batch<8>],
    4..8  => [sse41   | Batch<4>],
    1..4  => [scalar  | Batch<1>]
}

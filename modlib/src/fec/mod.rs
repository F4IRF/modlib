//! Forward error correction and reversible channel transformations.
//!
//! ```text
//! bits -> whitening -> block code -> interleaving -> convolutional code
//! LLRs -> Viterbi -> deinterleaving -> block correction -> dewhitening
//! ```
//!
//! The ordering depends on the selected link. [crate::SoftBit] follows
//! ln(P(0)/P(1)), with zero for missing observations. [Scrambler] and
//! [Interleaver] preserve reliabilities when applied before decoding.
//!
//! [BlockCode] exposes allocation-free encoding and in-place repair as
//! well as allocating one-word helpers. [CodeStream] retains partial words
//! across calls. Correcting a valid-looking word cannot prove its identity
//! when the error count exceeds the code's designed correction radius.
//!
//! [Viterbi] supports continuous streams, zero tails and short circular
//! frames. [Ldpc] takes sparse binary checks or a matrix of circulant shifts.
//! References for the predefined sequences and branch order include
//! CCSDS 131.0-B-5, sections 3, 4 and 10, and ETSI EN 300 744, section 4.

mod bch;
mod block;
mod convolutional;
mod crc;
mod cyclic;
mod field;
mod golay;
mod hamming;
mod interleaver;
mod ldpc;
mod lfsr;
mod reed_solomon;
mod scrambler;
mod stream;
mod viterbi;

pub use bch::Bch;
pub use block::{BlockCode, Corrected, Uncorrectable};
pub use convolutional::{ConvCode, ConvEncoder, Puncture};
pub use crc::Crc;
pub use field::Gf2m;
pub use golay::Golay;
pub use hamming::Hamming;
pub use interleaver::Interleaver;
pub use ldpc::Ldpc;
pub use lfsr::Lfsr;
pub use reed_solomon::ReedSolomon;
pub use scrambler::{Scrambler, SoftScrambler};
pub use stream::CodeStream;
pub use viterbi::Viterbi;

//! Streaming line codes between demodulation and channel decoding.
//!
//! ```text
//! tone index -> Gray map -> SymbolToBits -> bits::Pack -> bytes
//! level LLRs -> polarity -> Nrzi::soft -> bit LLRs
//! ```
//!
//! [crate::Bit] uses the low bit of each byte. A positive [crate::SoftBit]
//! favors zero. A zero LLR is an erasure. Soft blocks treat NaN as missing
//! evidence and saturate infinite confidence.
//!
//! [Gray::soft] consumes independent bit LLRs, while [Gray::scores]
//! consumes a joint log-likelihood per possible symbol. A demodulator
//! such as [crate::digital::LinearDemod] already labels its soft outputs.
//! Apply a permutation only when the transmitted labeling differs.
//!
//! NRZ-M and NRZ-S differ in the bit assigned to a transition. With
//! `L = ln(P(0)/P(1))`, equal signs represent no transition, hence
//! the NRZ-M min-sum estimate is `sign(a) × sign(b) × min(|a|, |b|)`.
//! NRZ-S negates that estimate.
//!
//! ```
//! use modlib::{Block, bits::{BitOrder, Pack}, line::{Gray, SymbolToBits}};
//! let mut labels = vec![];
//! Gray::custom(&Gray::DMR)?.process(&[3, 2, 1, 0], &mut labels);
//! let mut bits = vec![];
//! SymbolToBits::new(4, BitOrder::MsbFirst)?.process(&labels, &mut bits);
//! let mut bytes = vec![];
//! Pack::new(BitOrder::MsbFirst).process(&bits, &mut bytes);
//! assert_eq!(bytes, [0b01_00_10_11]);
//! # Ok::<(), modlib::ConfigError>(())
//! ```

mod differential;
pub mod gray;
mod manchester;
mod nrzi;
mod polarity;
mod scores;
mod soft;
mod soft_diff;
mod symbol;

pub use differential::{Differential, DifferentialEncoder};
pub use gray::{Gray, SoftGray};
pub use manchester::{Manchester, ManchesterDecoder, ManchesterEncoder, SoftManchester};
pub use nrzi::{Nrzi, NrziEncoder, SoftNrzi};
pub use polarity::{Nrz, Polarity, SoftPolarity};
pub use scores::SoftSymbolToBits;
pub use soft_diff::SoftDifferential;
pub use symbol::{BitsToSymbol, SymbolToBits};

fn clean(llr: f32) -> f32 {
    if llr.is_nan() {
        0.0
    } else {
        llr.clamp(-f32::MAX, f32::MAX)
    }
}

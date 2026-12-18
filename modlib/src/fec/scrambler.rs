use super::Lfsr;
use crate::{Bit, Block, ConfigError, SoftBit};

#[derive(Clone, Debug)]
enum Mode {
    Additive(Lfsr),
    Feedback {
        taps: u64,
        seed: u64,
        history: u64,
        receive: bool,
    },
}

/// Additive PN whitening or multiplicative self-synchronizing scrambling.
/// Operates on data bits. Scheduling resets and bypassing sync bytes are
/// the caller's responsibility.
///
/// ```
/// use modlib::{Block, fec::Scrambler};
/// let tx = Scrambler::g3ruh(0)?;
/// let mut y = Vec::new();
/// tx.clone().process(&[1, 0, 1], &mut y);
/// let mut decoded = Vec::new();
/// tx.inverse().process(&y, &mut decoded);
/// assert_eq!(decoded, [1, 0, 1]);
/// # Ok::<(), modlib::ConfigError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Scrambler(Mode);

impl Scrambler {
    /// XOR with a register starting at its configured seed.
    pub fn additive(mut register: Lfsr) -> Self {
        register.reset();
        Self(Mode::Additive(register))
    }

    /// CCSDS 131.0-B short 255-bit sequence.
    pub fn ccsds() -> Self {
        Self::additive(Lfsr::fibonacci(8, 0xa9, 255).expect("fixed register"))
    }

    fn feedback_sequence(width: u8, taps: u64, seed: u64) -> Result<Self, ConfigError> {
        let mut reg = Lfsr::fibonacci(width, taps, seed)?;
        // These conventions transmit the new feedback bit first.
        for _ in 0..width {
            reg.next_bit();
        }
        Ok(Self::additive(Lfsr::fibonacci(width, taps, reg.state())?))
    }

    /// DVB energy dispersal with the initial sequence 100101010000000.
    pub fn dvb() -> Self {
        Self::feedback_sequence(15, 3, 0x4a80).expect("fixed register")
    }

    /// Seven-stage 1 + x⁴ + x⁷ WLAN sequence. Bit zero holds stage seven.
    pub fn wlan(seed: u8) -> Result<Self, ConfigError> {
        if seed == 0 {
            return Err(ConfigError("zero WLAN seed"));
        }
        Self::feedback_sequence(7, 9, seed.into())
    }

    /// Self-synchronizing TX. Bit i of the mask selects delay i+1.
    /// The low bit of the history is the newest transmitted bit.
    pub fn multiplicative(taps: u64, seed: u64) -> Result<Self, ConfigError> {
        if taps == 0 {
            return Err(ConfigError("empty feedback mask"));
        }
        Ok(Self(Mode::Feedback {
            taps,
            seed,
            history: seed,
            receive: false,
        }))
    }

    /// G3RUH with delays 12 and 17.
    pub fn g3ruh(seed: u64) -> Result<Self, ConfigError> {
        if seed >= 1 << 17 {
            return Err(ConfigError("G3RUH seed"));
        }
        Self::multiplicative((1 << 11) | (1 << 16), seed)
    }

    /// Returns the opposite direction at the configured initial state.
    pub fn inverse(mut self) -> Self {
        self.reset();
        if let Mode::Feedback { receive, .. } = &mut self.0 {
            *receive = !*receive;
        }
        self
    }

    /// Returns the soft receiver, independent of the current direction.
    pub fn soft(self) -> SoftScrambler {
        let mut rx = SoftScrambler {
            config: self,
            past: [0.0; 64],
            cursor: 0,
        };
        rx.reset();
        rx
    }
}

impl Block for Scrambler {
    type In = Bit;
    type Out = Bit;
    fn process(&mut self, input: &[Bit], out: &mut Vec<Bit>) {
        for &sample in input {
            let b = sample & 1;
            out.push(match &mut self.0 {
                Mode::Additive(lfsr) => b ^ lfsr.next_bit(),
                Mode::Feedback {
                    taps,
                    history,
                    receive,
                    ..
                } => {
                    let result = b ^ ((*history & *taps).count_ones() as u8 & 1);
                    *history = (*history << 1) | u64::from(if *receive { b } else { result });
                    result
                }
            });
        }
    }
    fn reset(&mut self) {
        match &mut self.0 {
            Mode::Additive(lfsr) => lfsr.reset(),
            Mode::Feedback { seed, history, .. } => *history = *seed,
        }
    }
}

/// Soft descrambling. Additive sequences flip signs. Feedback uses
/// min-sum XOR of received samples, including previous observations.
///
/// ```
/// use modlib::{Block, fec::Scrambler};
/// let mut y = Vec::new();
/// Scrambler::ccsds().soft().process(&[2.0, -0.5], &mut y);
/// assert_eq!(y, [-2.0, 0.5]);
/// ```
#[derive(Clone, Debug)]
pub struct SoftScrambler {
    config: Scrambler,
    past: [SoftBit; 64],
    cursor: usize,
}

impl Block for SoftScrambler {
    type In = SoftBit;
    type Out = SoftBit;
    fn process(&mut self, input: &[SoftBit], out: &mut Vec<SoftBit>) {
        for &sample in input {
            let x = if sample.is_nan() {
                0.0
            } else {
                sample.clamp(-f32::MAX, f32::MAX)
            };
            out.push(match &mut self.config.0 {
                Mode::Additive(lfsr) => {
                    if lfsr.next_bit() == 0 {
                        x
                    } else {
                        -x
                    }
                }
                Mode::Feedback { taps, .. } => {
                    let mut mask = *taps;
                    let mut y = x;
                    while mask != 0 {
                        let j = (self.cursor + 63 - mask.trailing_zeros() as usize) % 64;
                        let other = self.past[j];
                        let weight = y.abs().min(other.abs());
                        y = if (y < 0.0) ^ (other < 0.0) {
                            -weight
                        } else {
                            weight
                        };
                        mask &= mask - 1;
                    }
                    self.past[self.cursor] = x;
                    self.cursor = (self.cursor + 1) % 64;
                    y
                }
            });
        }
    }
    fn reset(&mut self) {
        self.config.reset();
        self.cursor = 0;
        if let Mode::Feedback { seed, .. } = &self.config.0 {
            for i in 0..64 {
                self.past[63 - i] = if (seed >> i) & 1 == 0 {
                    f32::MAX
                } else {
                    -f32::MAX
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_seeds_and_resynchronizes() -> Result<(), ConfigError> {
        assert!(Scrambler::g3ruh(1 << 17).is_err());
        assert!(Scrambler::multiplicative(0, 0).is_err());
        assert!(Scrambler::wlan(0).is_err());
        assert!(Scrambler::wlan(128).is_err());
        let mut y = vec![];
        let mut bits = [0; 32];
        bits[0] = 1;
        Scrambler::g3ruh(0)?.inverse().process(&bits, &mut y);
        assert_eq!(
            y.iter()
                .enumerate()
                .filter(|(_, b)| **b == 1)
                .map(|(i, _)| i)
                .collect::<Vec<_>>(),
            [0, 12, 17]
        );
        Ok(())
    }
}

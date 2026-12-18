//! Carrier and symbol timing recovery. Loop frequencies are radians per update.
//!
//! ```text
//! matched samples -> timing interpolation -> phase correction -> decisions
//!                            ^                      ^
//!                         clock loop            carrier loop
//! ```
//!
//! [TimingRecovery] interpolates a symbol from consecutive samples.
//! [CarrierRecovery] removes the current phase estimate and feeds a
//! residual error into a second-order [Pll]. At symbol rate Rs a carrier
//! offset Δf in Hz corresponds to `2π × Δf / Rs` radians per update.
//!
//! Timing detector references include Gardner (1986, DOI 10.1109/TCOM.1986.1096561)
//! and Mueller and Müller (1976, DOI 10.1109/TCOM.1976.1093326).

mod pll;
pub use pll::Pll;

mod carrier;
pub use carrier::{CarrierRecovery, Detector};

mod timing;
pub use timing::{TimingDetector, TimingRecovery};

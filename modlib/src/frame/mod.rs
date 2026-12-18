//! Frame boundaries, synchronization and integrity on serial bit streams.
//!
//! ```text
//! corrected bits -> marker or flags -> payload -> optional CRC check
//! coded bits -> ASM -> derandomization -> Reed-Solomon -> transfer frame
//! ```
//!
//! [SyncDetector] counts unequal bits with `popcount(window XOR marker)`.
//! [SoftSyncDetector] correlates LLRs with a reference of +1 for zero and
//! −1 for one. The score is `dot(x, reference) / sqrt(N × dot(x, x))`.
//! Both count positions from the first decision since [crate::Block::reset].
//!
//! [FixedFramer] and [LengthFramer] support optional CRCs. [Hdlc] removes
//! stuffed bits before checking FCS-16. [Ccsds] supports TM frames and
//! [Ccsds::codeblock] locates coded blocks before channel decoding.
//! [BlockSync] handles cyclic offsets and [MpegTs] uses periodic markers.
//!
//! [crate::Block::process] appends owned frames. Use `process_with` to
//! handle payloads in place. [Frame::check] distinguishes failed checks
//! from unchecked payloads. Receivers never discard a complete, aligned
//! frame solely because of its checksum. [Tracking] counts failures.
//!
//! ```
//! use modlib::frame::{Hdlc,SyncState};
//! let mut link=Hdlc::new(1,256)?;
//! let mut bits=vec![];
//! link.encode(b"modlib",&mut bits)?;
//! let mut received=0;
//! for part in bits.chunks(7){
//!     link.process_with(part,|packet|{
//!         assert_eq!(packet.check(),Some(true));
//!         assert_eq!(packet.bytes,b"modlib");
//!         received+=1;
//!     });
//! }
//! link.finish()?;
//! assert_eq!(received,1);
//! assert_eq!(link.tracking().state(),SyncState::Locked);
//! # Ok::<(),modlib::ConfigError>(())
//! ```

mod ccsds;
pub mod crc;
mod detect;
mod fixed;
mod hdlc;
mod length;
mod packet;
mod radio;
mod soft;
mod stuffing;
mod syndrome;
mod tm;
mod tracking;
mod transport;
mod variable;

pub use ccsds::{Ccsds, Randomization};
pub use crc::{Algorithm, Crc};
pub use detect::{SyncDetector, SyncHit, SyncWord};
pub use fixed::FixedFramer;
pub use hdlc::Hdlc;
pub use length::LengthField;
pub use packet::{Frame, FrameMeta, Reception};
pub use radio::PacketReceiver;
pub use soft::SoftSyncDetector;
pub use stuffing::{BitStuffer, BitUnstuffer};
pub use syndrome::BlockSync;
pub use tm::TmHeader;
pub use tracking::{SyncState, Tracking};
pub use transport::MpegTs;
pub use variable::LengthFramer;

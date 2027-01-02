// SPDX-License-Identifier: GPL-2.0-or-later
//! Native RTL9617C EPON OAM user-space library.
//!
//! * [`protocol`] — IEEE802.3ah discovery and CTC LOID/identity codec.
//! * [`backend`] — CTC parameters backed by native device state.
//!
//! The `pon-oamd` binary is a thin event loop over these modules.

pub mod backend;
pub mod protocol;

pub use backend::{Entropy, EthtoolCmd, Network, PonBackend};
#[cfg(target_os = "linux")]
pub use backend::{LinuxNetwork, OsEntropy};
pub use protocol::{
    information, information_sent, receive, reset, AuthState, OamIdentity, OamParams, OamRequest,
    OamSession, PON_OAM_FRAME_MAX,
};

#[cfg(test)]
mod tests;

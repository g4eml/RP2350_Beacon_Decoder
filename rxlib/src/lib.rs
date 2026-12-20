// SPDX-License-Identifier: GPL-3.0-or-later
//! The receiver's library: the capture DSP, the UTC clock, the GPS parser, the CW ID
//! decoder, the JT4 / JT65 / PI4 modes, the mode identify, and the Q65 decode call with the
//! radio app's settings (a blind decode, then the tone-rank match of the AP messages).
#![no_std]
extern crate alloc;

pub mod clock;
pub mod cw;
pub mod dsp;
pub mod gps;
pub mod identify;
pub mod modes;

pub use q65beacon::{Decoded, SampleSource, SpectraStore};

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use q65beacon::mfsk_core as mc;
use q65beacon::{DebugLog, Mode, Params};

/// What the decoders need from the board.
pub trait Platform {
    /// Microseconds from any fixed point.
    fn now_us(&mut self) -> u64;
    /// Print one line (the platform adds the line end).
    fn print(&mut self, s: &str);
    /// Called often during a decode (rate-limited to about every 2 ms): keep USB alive etc.
    fn idle(&mut self) {}
    /// Asked often during a long job (identify: its measurement, between its tries, and inside
    /// each decoder about every 2 ms): true stops it, and stays true until the job ends.
    fn stop(&mut self) -> bool {
        false
    }
}

/// `DX`, `NA`, `POTA` (1-4 letters) or `001`..`999` after a `CQ`.
fn is_cq_suffix(s: &str) -> bool {
    let b = s.as_bytes();
    (!b.is_empty() && b.len() <= 3 && b.iter().all(u8::is_ascii_digit))
        || (!b.is_empty() && b.len() <= 4 && b.iter().all(u8::is_ascii_uppercase))
}

/// The 77 bits of a standard message: `FIRST SECOND [THIRD]`, the first `CQ` (also `CQ DX`,
/// `CQ 123`), `QRZ`, `DE` or a standard callsign, the second a standard callsign, the third a
/// 4-character locator, a report (`-15`, `R+05`), `RRR`, `RR73` or `73`.  None for anything else,
/// also for extra words.
pub fn pack_msg(msg: &str) -> Option<[u8; 77]> {
    let w: Vec<&str> = msg.split_whitespace().collect();
    let (first, rest) = match w.as_slice() {
        ["CQ", sfx, rest @ ..] if rest.len() >= 1 && is_cq_suffix(sfx) => (format!("CQ {}", sfx), rest),
        [first, rest @ ..] => (String::from(*first), rest),
        [] => return None,
    };
    match rest {
        [second] => mc::msg::wsjt77::pack77(&first, second, ""),
        [second, third] => mc::msg::wsjt77::pack77(&first, second, third),
        _ => None,
    }
}

/// The 63-symbol codeword of a message, as the radio app builds it for an `expect=` line.
pub fn codeword(msg: &str) -> Option<[i32; 63]> {
    let bits = pack_msg(msg)?;
    let info = mc::msg::q65::pack77_to_symbols(&bits);
    let mut codec = mc::fec::qra::Q65Codec::new(&mc::fec::qra15_65_64::QRA15_65_64_IRR_E23);
    let mut cw = [0i32; 63];
    codec.encode(&info, &mut cw);
    Some(cw)
}

/// What the receiver decodes each period with (the radio app's Q65 settings).
pub struct RxConfig {
    pub period_s: u32,
    /// 0..=4 = A..E
    pub submode: u8,
    pub fmin: f32,
    pub fmax: f32,
    /// Codewords of the `expect=` messages (tone-rank match when the blind decode fails).
    pub expect: Vec<[i32; 63]>,
}

/// The outcome of one receiver decode.
pub struct RxResult {
    pub decoded: Option<q65beacon::Decoded>,
    /// The decode came from the tone-rank match, not the blind decode.
    pub template: bool,
    pub ms: u32,
}

/// Polls the platform while the decoder runs; keeps no log.
struct QuietLog<'p, P: Platform> {
    p: &'p mut P,
    last_idle: u64,
}
impl<P: Platform> DebugLog for QuietLog<'_, P> {
    fn line(&mut self, _s: &str) {}
    fn aborted(&mut self) -> bool {
        let now = self.p.now_us();
        if now - self.last_idle >= 2000 {
            self.last_idle = now;
            self.p.idle();
        }
        self.p.stop()
    }
}

/// Decode one period: `src` is 8 kHz audio starting at the period boundary; `store` the spill store.
pub fn decode_rx<P: Platform, S: SampleSource, T: SpectraStore>(p: &mut P, src: &S, store: &mut T, cfg: &RxConfig) -> RxResult {
    let params = Params {
        period_s: cfg.period_s,
        submode: cfg.submode,
        nominal_start_sample: 0,
        sample_rate: 8000,
        freq_min_hz: cfg.fmin,
        freq_max_hz: cfg.fmax,
        ..Params::default()
    };
    let t0 = p.now_us();
    let decoded = {
        let mut log = QuietLog { p: &mut *p, last_idle: t0 };
        q65beacon::decode(src, store, &mut log, &params, Mode::BlindThenRank(&cfg.expect))
    };
    let ms = ((p.now_us() - t0) / 1000) as u32;
    RxResult { template: decoded.as_ref().is_some_and(|d| d.llh > 0.0), decoded, ms }
}


//! Procedural synthesizer: every note of music, every SFX and every dialogue
//! blip in the game is rendered here, in pure Rust, at startup.
//!
//! Signal flow for a music track:
//!
//! ```text
//!  instruments (rendered note by note, not voice-polled per sample)
//!     |-> main bus (stereo) ----------------------------------+
//!     |-> duck bus (stereo, sidechained by the kick) ---------+
//!     |-> reverb send (mono) -> Freeverb-style hall (stereo) -+--> sum -> fold tail
//!     '-> delay send  (mono) -> tempo-synced ping-pong -------+        into start
//!                                                                     -> RMS trim
//!                                                                     -> soft-knee limiter
//! ```
//!
//! Every track is rendered for `length + TAIL` and the tail (reverb, delay,
//! release of notes still ringing at the end) is folded back onto the start
//! while everything is still linear. The result loops with no seam and beat 0
//! is sample 0. All randomness comes from a fixed-seed xorshift generator, so
//! renders are deterministic.
//!
//! The music is composed here too (see the `compose_*` functions): original
//! melodies, real progressions with voice leading, A/B sections, fills and
//! dynamics, so nothing is a single repeated four-bar loop.

pub mod air_score;
pub mod flight_sounds;

use crate::{Sfx, TrackId, VoiceId};
use std::f32::consts::PI;
use std::sync::OnceLock;

/// Output sample rate of every rendered WAV. 32 kHz keeps the full
/// soundtrack render well under the startup budget while still covering
/// everything up to 16 kHz; rodio resamples to the device rate.
pub const SAMPLE_RATE: u32 = 32_000;
const SR: f32 = SAMPLE_RATE as f32;
/// Seconds rendered past the loop end and folded back onto the start.
const TAIL_SECS: f32 = 5.0;

// ---------------------------------------------------------------------------
// Small DSP toolkit
// ---------------------------------------------------------------------------

/// Tiny deterministic xorshift64 generator.
#[derive(Clone)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    #[inline(always)]
    fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    /// Uniform in [0, 1).
    #[inline(always)]
    fn f(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 * (1.0 / (1u64 << 24) as f32)
    }
    /// Uniform in [-1, 1).
    #[inline(always)]
    fn bi(&mut self) -> f32 {
        self.f() * 2.0 - 1.0
    }
}

const TAB_N: usize = 4096;

fn sine_table() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| {
        (0..=TAB_N)
            .map(|i| (i as f64 / TAB_N as f64 * std::f64::consts::TAU).sin() as f32)
            .collect()
    })
}

/// Table sine. `ph` must be in [0, 1).
#[inline(always)]
fn tsin(t: &[f32], ph: f32) -> f32 {
    let x = ph * TAB_N as f32;
    let i = x as usize;
    let f = x - i as f32;
    let i = i & (TAB_N - 1);
    let a = t[i];
    a + (t[i + 1] - a) * f
}

#[inline(always)]
fn wrap(p: f32) -> f32 {
    p - p.floor()
}

/// PolyBLEP residual for band-limited saws.
#[inline(always)]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

/// Cheap tanh-like saturator (exact at 0, smooth, bounded for |x| < 3).
#[inline(always)]
fn sat(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

fn mtof(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

/// Equal-power pan, `p` in [-1, 1].
fn pan_gains(p: f32) -> (f32, f32) {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * PI * 0.25;
    (a.cos(), a.sin())
}

/// Per-sample multiplier that decays by 60 dB over `secs`.
fn decay_coef(secs: f32) -> f32 {
    0.001f32.powf(1.0 / (secs.max(0.0005) * SR))
}

/// Topology-preserving state-variable filter (Simper). Stable under fast
/// cutoff modulation, which matters for filter envelopes.
#[derive(Clone, Copy, Default)]
struct Svf {
    a1: f32,
    a2: f32,
    a3: f32,
    k: f32,
    ic1: f32,
    ic2: f32,
}

impl Svf {
    fn new(fc: f32, q: f32) -> Self {
        let mut s = Svf::default();
        s.set(fc, q);
        s
    }
    fn set(&mut self, fc: f32, q: f32) {
        let fc = fc.clamp(20.0, SR * 0.45);
        let g = (PI * fc / SR).tan();
        let k = 1.0 / q.max(0.05);
        let a1 = 1.0 / (1.0 + g * (g + k));
        self.a1 = a1;
        self.a2 = g * a1;
        self.a3 = g * self.a2;
        self.k = k;
    }
    /// Returns (low, band, high).
    #[inline(always)]
    fn tick(&mut self, v0: f32) -> (f32, f32, f32) {
        let v3 = v0 - self.ic2;
        let v1 = self.a1 * self.ic1 + self.a2 * v3;
        let v2 = self.ic2 + self.a2 * self.ic1 + self.a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v2, v1, v0 - self.k * v1 - v2)
    }
    #[inline(always)]
    fn low(&mut self, x: f32) -> f32 {
        self.tick(x).0
    }
    #[inline(always)]
    fn band(&mut self, x: f32) -> f32 {
        self.tick(x).1
    }
    #[inline(always)]
    fn high(&mut self, x: f32) -> f32 {
        self.tick(x).2
    }
}

/// ADSR times in seconds, sustain as a level.
#[derive(Clone, Copy)]
struct Adsr {
    a: f32,
    d: f32,
    s: f32,
    r: f32,
}

impl Adsr {
    const fn new(a: f32, d: f32, s: f32, r: f32) -> Self {
        Adsr { a, d, s, r }
    }
}

/// Iterative envelope: linear attack, exponential decay and release.
struct Env {
    level: f32,
    att_inc: f32,
    dec: f32,
    sus: f32,
    rel: f32,
    gate: usize,
    i: usize,
    attacking: bool,
}

impl Env {
    fn new(a: Adsr, gate: usize) -> Self {
        Env {
            level: 0.0,
            att_inc: 1.0 / (a.a.max(0.0005) * SR),
            dec: decay_coef(a.d),
            sus: a.s,
            rel: decay_coef(a.r),
            gate,
            i: 0,
            attacking: true,
        }
    }
    #[inline(always)]
    fn next(&mut self) -> f32 {
        if self.i < self.gate {
            if self.attacking {
                self.level += self.att_inc;
                if self.level >= 1.0 {
                    self.level = 1.0;
                    self.attacking = false;
                }
            } else {
                self.level = self.sus + (self.level - self.sus) * self.dec;
            }
        } else {
            self.level *= self.rel;
        }
        self.i += 1;
        self.level
    }
}

// ---------------------------------------------------------------------------
// Effects
// ---------------------------------------------------------------------------

struct Delay {
    buf: Vec<f32>,
    i: usize,
}

impl Delay {
    fn new(len: usize) -> Self {
        Delay {
            buf: vec![0.0; len.max(1)],
            i: 0,
        }
    }
}

/// Freeverb-style hall: 6 damped combs + 3 allpasses per channel, with the
/// right channel's lines slightly longer for width. Mono in, stereo out.
fn reverb(input: &[f32], size: f32, damp: f32, predelay_s: f32) -> (Vec<f32>, Vec<f32>) {
    const COMBS: [usize; 6] = [1116, 1188, 1277, 1356, 1422, 1557];
    const APS: [usize; 3] = [556, 441, 341];
    const SPREAD: usize = 23;
    let sc = SR / 44_100.0;
    let mk = |b: usize| Delay::new(((b as f32) * sc) as usize);
    let mut cl: Vec<Delay> = COMBS.iter().map(|&b| mk(b)).collect();
    let mut cr: Vec<Delay> = COMBS.iter().map(|&b| mk(b + SPREAD)).collect();
    let mut al: Vec<Delay> = APS.iter().map(|&b| mk(b)).collect();
    let mut ar: Vec<Delay> = APS.iter().map(|&b| mk(b + SPREAD)).collect();
    let mut sl = [0f32; 6];
    let mut sr = [0f32; 6];
    let n = input.len();
    let pd = (predelay_s * SR) as usize;
    let mut out_l = vec![0.0; n];
    let mut out_r = vec![0.0; n];
    let d1 = 1.0 - damp;
    for i in 0..n {
        let x = if i >= pd { input[i - pd] * 0.03 } else { 0.0 };
        let mut l = 0.0;
        let mut r = 0.0;
        for c in 0..6 {
            let dl = &mut cl[c];
            let y = dl.buf[dl.i];
            sl[c] = y * d1 + sl[c] * damp;
            dl.buf[dl.i] = x + sl[c] * size;
            dl.i += 1;
            if dl.i == dl.buf.len() {
                dl.i = 0;
            }
            l += y;
            let dr = &mut cr[c];
            let y = dr.buf[dr.i];
            sr[c] = y * d1 + sr[c] * damp;
            dr.buf[dr.i] = x + sr[c] * size;
            dr.i += 1;
            if dr.i == dr.buf.len() {
                dr.i = 0;
            }
            r += y;
        }
        for a in 0..3 {
            let d = &mut al[a];
            let b = d.buf[d.i];
            d.buf[d.i] = l + b * 0.5;
            d.i += 1;
            if d.i == d.buf.len() {
                d.i = 0;
            }
            l = b - l;
            let d = &mut ar[a];
            let b = d.buf[d.i];
            d.buf[d.i] = r + b * 0.5;
            d.i += 1;
            if d.i == d.buf.len() {
                d.i = 0;
            }
            r = b - r;
        }
        out_l[i] = l;
        out_r[i] = r;
    }
    (out_l, out_r)
}

/// Ping-pong delay with a darkening low-pass in the feedback path.
fn pingpong(input: &[f32], len: usize, fb: f32, tone: f32) -> (Vec<f32>, Vec<f32>) {
    let n = input.len();
    let mut dl = Delay::new(len);
    let mut dr = Delay::new(len);
    let mut lp = 0.0f32;
    let mut out_l = vec![0.0; n];
    let mut out_r = vec![0.0; n];
    for i in 0..n {
        let yl = dl.buf[dl.i];
        let yr = dr.buf[dr.i];
        lp += (yr - lp) * tone;
        dl.buf[dl.i] = input[i] + lp * fb;
        dr.buf[dr.i] = yl;
        dl.i += 1;
        if dl.i == dl.buf.len() {
            dl.i = 0;
        }
        dr.i += 1;
        if dr.i == dr.buf.len() {
            dr.i = 0;
        }
        out_l[i] = yl;
        out_r[i] = yr;
    }
    (out_l, out_r)
}

// ---------------------------------------------------------------------------
// Instruments
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Bus {
    Main,
    /// Sidechain-ducked by every kick (pumping pads and bass).
    Duck,
}

/// Where a rendered note goes.
#[derive(Clone, Copy)]
struct Out {
    bus: Bus,
    gain: f32,
    pan: f32,
    rev: f32,
    dly: f32,
}

impl Out {
    fn new(gain: f32) -> Self {
        Out {
            bus: Bus::Main,
            gain,
            pan: 0.0,
            rev: 0.0,
            dly: 0.0,
        }
    }
    fn pan(mut self, p: f32) -> Self {
        self.pan = p;
        self
    }
    fn rev(mut self, r: f32) -> Self {
        self.rev = r;
        self
    }
    fn dly(mut self, d: f32) -> Self {
        self.dly = d;
        self
    }
    fn duck(mut self) -> Self {
        self.bus = Bus::Duck;
        self
    }
}

/// A subtractive voice: band-limited saws (detuned and spread in stereo),
/// optional sine/sub/triangle/noise layers, through a state-variable
/// low-pass with its own attack/decay envelope, plus delayed vibrato.
#[derive(Clone, Copy)]
struct Tone {
    saws: usize,
    detune: f32,
    width: f32,
    sine: f32,
    sub: f32,
    tri: f32,
    noise: f32,
    cut: f32,
    cut_env: f32,
    f_att: f32,
    f_dec: f32,
    q: f32,
    vib: f32,
    vib_delay: f32,
    env: Adsr,
}

impl Tone {
    /// Warm detuned supersaw pad that blooms open.
    fn pad() -> Self {
        Tone {
            saws: 5,
            detune: 16.0,
            width: 0.9,
            sine: 0.35,
            sub: 0.0,
            tri: 0.0,
            noise: 0.0,
            cut: 600.0,
            cut_env: 1500.0,
            f_att: 1.6,
            f_dec: 5.0,
            q: 0.6,
            vib: 4.0,
            vib_delay: 0.0,
            env: Adsr::new(1.1, 2.0, 0.85, 1.8),
        }
    }
    /// Bowed-string swell with vibrato.
    fn strings() -> Self {
        Tone {
            saws: 4,
            detune: 9.0,
            width: 0.8,
            sine: 0.2,
            cut: 900.0,
            cut_env: 2600.0,
            f_att: 1.2,
            f_dec: 4.0,
            q: 0.7,
            vib: 14.0,
            vib_delay: 0.35,
            env: Adsr::new(0.55, 1.5, 0.8, 0.9),
            ..Tone::pad()
        }
    }
    /// Plucky bass with a sub sine underneath.
    fn bass() -> Self {
        Tone {
            saws: 1,
            detune: 0.0,
            width: 0.0,
            sine: 0.0,
            sub: 0.9,
            tri: 0.0,
            noise: 0.0,
            cut: 180.0,
            cut_env: 1500.0,
            f_att: 0.002,
            f_dec: 0.16,
            q: 1.2,
            vib: 0.0,
            vib_delay: 0.0,
            env: Adsr::new(0.003, 0.25, 0.55, 0.06),
        }
    }
    /// Bright hook lead.
    fn lead() -> Self {
        Tone {
            saws: 3,
            detune: 11.0,
            width: 0.5,
            sine: 0.25,
            sub: 0.0,
            tri: 0.0,
            noise: 0.0,
            cut: 1600.0,
            cut_env: 4200.0,
            f_att: 0.004,
            f_dec: 0.3,
            q: 0.9,
            vib: 16.0,
            vib_delay: 0.2,
            env: Adsr::new(0.006, 0.4, 0.7, 0.12),
        }
    }
    /// Short arpeggiator pluck.
    fn arp() -> Self {
        Tone {
            saws: 2,
            detune: 7.0,
            width: 0.6,
            sine: 0.0,
            sub: 0.0,
            tri: 0.6,
            noise: 0.0,
            cut: 500.0,
            cut_env: 3800.0,
            f_att: 0.001,
            f_dec: 0.08,
            q: 1.1,
            vib: 0.0,
            vib_delay: 0.0,
            env: Adsr::new(0.002, 0.18, 0.0, 0.08),
        }
    }
    /// Breathy flute-like lead.
    fn flute() -> Self {
        Tone {
            saws: 0,
            detune: 0.0,
            width: 0.0,
            sine: 0.6,
            sub: 0.0,
            tri: 0.8,
            noise: 0.06,
            cut: 2600.0,
            cut_env: 1200.0,
            f_att: 0.08,
            f_dec: 0.6,
            q: 0.7,
            vib: 18.0,
            vib_delay: 0.25,
            env: Adsr::new(0.07, 0.5, 0.75, 0.25),
        }
    }
    /// Brass-ish stab (filter opens with the attack).
    fn brass() -> Self {
        Tone {
            saws: 3,
            detune: 6.0,
            width: 0.5,
            sine: 0.2,
            sub: 0.0,
            tri: 0.0,
            noise: 0.0,
            cut: 350.0,
            cut_env: 2800.0,
            f_att: 0.05,
            f_dec: 0.35,
            q: 0.8,
            vib: 0.0,
            vib_delay: 0.0,
            env: Adsr::new(0.02, 0.3, 0.6, 0.18),
        }
    }
    /// Soft sine bass.
    fn sub_bass() -> Self {
        Tone {
            saws: 0,
            sine: 1.0,
            tri: 0.12,
            cut: 400.0,
            cut_env: 0.0,
            q: 0.7,
            vib: 0.0,
            env: Adsr::new(0.25, 2.0, 0.8, 1.0),
            ..Tone::bass()
        }
    }
}

/// Owns all buses for one render.
struct Engine {
    /// Loop length in samples (the length of the final file).
    n: usize,
    /// Render length (loop + tail).
    total: usize,
    /// Samples per beat.
    spb: f64,
    ml: Vec<f32>,
    mr: Vec<f32>,
    dl: Vec<f32>,
    dr: Vec<f32>,
    rev: Vec<f32>,
    dly: Vec<f32>,
    sl: Vec<f32>,
    sr: Vec<f32>,
    kicks: Vec<usize>,
    rng: Rng,
    tab: &'static [f32],
}

impl Engine {
    fn new(n: usize, tail: usize, bpm: f64, seed: u64) -> Self {
        let total = n + tail;
        Engine {
            n,
            total,
            spb: 60.0 / bpm * SR as f64,
            ml: vec![0.0; total],
            mr: vec![0.0; total],
            dl: vec![0.0; total],
            dr: vec![0.0; total],
            rev: vec![0.0; total],
            dly: vec![0.0; total],
            sl: Vec::new(),
            sr: Vec::new(),
            kicks: Vec::new(),
            rng: Rng::new(seed),
            tab: sine_table(),
        }
    }

    /// Sample index of a beat (rounded once, never accumulated).
    fn at(&self, beat: f64) -> usize {
        (beat * self.spb).round().max(0.0) as usize
    }
    /// Samples between two beats.
    fn span(&self, from: f64, to: f64) -> usize {
        self.at(to).saturating_sub(self.at(from))
    }
    fn ms(ms: f32) -> usize {
        (ms * 0.001 * SR) as usize
    }
    /// Small laid-back timing offset (never early, so the grid stays tight).
    fn late(&mut self, max_ms: f32) -> usize {
        Self::ms(self.rng.f() * max_ms)
    }
    /// Velocity humanization around 1.0.
    fn hum(&mut self, amt: f32) -> f32 {
        1.0 + self.rng.bi() * amt
    }

    fn scratch(&mut self, len: usize) {
        self.sl.clear();
        self.sl.resize(len, 0.0);
        self.sr.clear();
        self.sr.resize(len, 0.0);
    }

    /// Mix the scratch buffers into a bus. `stereo == false` means the
    /// source is mono in `sl` and gets panned.
    fn place(&mut self, start: usize, out: Out, stereo: bool) {
        if start >= self.total {
            return;
        }
        let len = self.sl.len().min(self.total - start);
        let (gl, gr) = if stereo {
            (
                (1.0 - out.pan).min(1.0) * out.gain,
                (1.0 + out.pan).min(1.0) * out.gain,
            )
        } else {
            let (a, b) = pan_gains(out.pan);
            (a * out.gain, b * out.gain)
        };
        let Engine {
            ml,
            mr,
            dl,
            dr,
            rev,
            dly,
            sl,
            sr,
            ..
        } = self;
        let (bl, br) = match out.bus {
            Bus::Main => (ml, mr),
            Bus::Duck => (dl, dr),
        };
        let rs = out.rev * out.gain;
        let ds = out.dly * out.gain;
        for i in 0..len {
            let j = start + i;
            let (xl, xr) = if stereo { (sl[i], sr[i]) } else { (sl[i], sl[i]) };
            bl[j] += xl * gl;
            br[j] += xr * gr;
            let m = (xl + xr) * 0.5;
            rev[j] += m * rs;
            dly[j] += m * ds;
        }
    }

    /// Mix a pre-rendered one-shot (mono) into a bus.
    fn place_sample(&mut self, s: &[f32], start: usize, out: Out) {
        self.sl.clear();
        self.sl.extend_from_slice(s);
        self.place(start, out, false);
    }

    // ----- subtractive voice ---------------------------------------------

    fn tone(&mut self, start: usize, gate: usize, freq: f32, t: &Tone, out: Out) {
        let len = gate + (t.env.r * SR) as usize;
        self.scratch(len);
        let tab = self.tab;
        let saws = t.saws.min(7);
        let mut ph = [0f32; 7];
        let mut inc = [0f32; 7];
        let mut gl = [0f32; 7];
        let mut gr = [0f32; 7];
        for v in 0..saws {
            let d = if saws > 1 {
                v as f32 / (saws - 1) as f32 * 2.0 - 1.0
            } else {
                0.0
            };
            let cents = d * t.detune + self.rng.bi() * t.detune * 0.15;
            inc[v] = freq * 2f32.powf(cents / 1200.0) / SR;
            ph[v] = self.rng.f();
            let (a, b) = pan_gains(d * t.width);
            gl[v] = a;
            gr[v] = b;
        }
        let norm = if saws > 0 {
            1.0 / (saws as f32).sqrt()
        } else {
            0.0
        };
        let base_inc = freq / SR;
        let mut p_sine = self.rng.f();
        let mut p_sub = self.rng.f();
        let mut p_tri = self.rng.f();
        let mut vph = self.rng.f();
        let vinc = (4.6 + self.rng.f() * 1.2) / SR;
        let vib_depth = t.vib / 1200.0 * std::f32::consts::LN_2;
        let vib_delay = (t.vib_delay * SR) as usize;
        let vib_ramp = 1.0 / (0.3 * SR);
        let mut env = Env::new(t.env, gate);
        let f_att = (t.f_att * SR).max(1.0);
        let f_dec = decay_coef(t.f_dec);
        let mut fenv = 0.0f32;
        let mut fl = Svf::new(t.cut, t.q);
        let mut fr = fl;
        let mut nrng = Rng::new(self.rng.next_u64());
        let center = 0.5f32.sqrt();
        for i in 0..len {
            // Filter envelope: linear rise then exponential fall.
            if (i as f32) < f_att {
                fenv = i as f32 / f_att;
            } else {
                fenv *= f_dec;
            }
            if i & 15 == 0 {
                let fc = t.cut + t.cut_env * fenv;
                fl.set(fc, t.q);
                fr.a1 = fl.a1;
                fr.a2 = fl.a2;
                fr.a3 = fl.a3;
                fr.k = fl.k;
            }
            let vm = if t.vib > 0.0 && i > vib_delay {
                let ramp = ((i - vib_delay) as f32 * vib_ramp).min(1.0);
                vph += vinc;
                if vph >= 1.0 {
                    vph -= 1.0;
                }
                1.0 + vib_depth * ramp * tsin(tab, vph)
            } else {
                1.0
            };
            let mut l = 0.0;
            let mut r = 0.0;
            for v in 0..saws {
                let dt = inc[v] * vm;
                let mut p = ph[v] + dt;
                if p >= 1.0 {
                    p -= 1.0;
                }
                ph[v] = p;
                let s = 2.0 * p - 1.0 - blep(p, dt);
                l += s * gl[v];
                r += s * gr[v];
            }
            l *= norm;
            r *= norm;
            let mut c = 0.0;
            let bi = base_inc * vm;
            if t.sine > 0.0 {
                p_sine += bi;
                if p_sine >= 1.0 {
                    p_sine -= 1.0;
                }
                c += t.sine * tsin(tab, p_sine);
            }
            if t.sub > 0.0 {
                p_sub += bi * 0.5;
                if p_sub >= 1.0 {
                    p_sub -= 1.0;
                }
                c += t.sub * tsin(tab, p_sub);
            }
            if t.tri > 0.0 {
                p_tri += bi;
                if p_tri >= 1.0 {
                    p_tri -= 1.0;
                }
                c += t.tri * (4.0 * (p_tri - 0.5).abs() - 1.0);
            }
            if t.noise > 0.0 {
                c += t.noise * nrng.bi();
            }
            l += c * center;
            r += c * center;
            let e = env.next();
            self.sl[i] = fl.low(l) * e;
            self.sr[i] = fr.low(r) * e;
        }
        self.place(start, out, true);
    }

    // ----- Karplus-Strong plucked string -----------------------------------

    fn pluck(&mut self, start: usize, freq: f32, decay: f32, bright: f32, out: Out) {
        let len = (decay * SR) as usize;
        self.scratch(len);
        let period = SR / freq.max(20.0);
        let l = ((period - 0.5).floor() as usize).max(2);
        let d = (period - 0.5 - l as f32).clamp(0.01, 0.99);
        let c = (1.0 - d) / (1.0 + d);
        let mut buf = vec![0f32; l];
        // Excitation: low-passed noise burst, DC removed.
        let a = 0.15 + 0.8 * bright;
        let mut lp = 0.0;
        for x in buf.iter_mut() {
            lp += (self.rng.bi() - lp) * a;
            *x = lp;
        }
        let mean = buf.iter().sum::<f32>() / l as f32;
        for x in buf.iter_mut() {
            *x -= mean;
        }
        let rho = 0.001f32.powf(1.0 / (decay * freq));
        let (mut idx, mut prev, mut x1, mut y1) = (0usize, 0.0f32, 0.0f32, 0.0f32);
        let fade = Self::ms(8.0).min(len);
        for i in 0..len {
            let y = buf[idx];
            let avg = 0.5 * (y + prev);
            prev = y;
            let ap = c * avg + x1 - c * y1;
            x1 = avg;
            y1 = ap;
            buf[idx] = ap * rho;
            idx += 1;
            if idx == l {
                idx = 0;
            }
            let tail = len - i;
            let g = if tail < fade {
                tail as f32 / fade as f32
            } else {
                1.0
            };
            self.sl[i] = y * g;
        }
        self.place(start, out, false);
    }

    // ----- FM bell / celesta -----------------------------------------------

    fn bell(&mut self, start: usize, freq: f32, decay: f32, ratio: f32, index: f32, out: Out) {
        let len = (decay * SR) as usize;
        self.scratch(len);
        let tab = self.tab;
        let ci = freq / SR;
        let mi = freq * ratio / SR;
        let mut pc = 0.0f32;
        let mut pm = 0.0f32;
        let ac = decay_coef(decay);
        let ic = decay_coef(decay * 0.18);
        let att = Self::ms(2.5) as f32;
        let mut amp = 1.0f32;
        let mut idx = index;
        for i in 0..len {
            let m = tsin(tab, pm) * idx;
            let s = tsin(tab, wrap(pc + m));
            let a = if (i as f32) < att { i as f32 / att } else { 1.0 };
            self.sl[i] = s * amp * a;
            amp *= ac;
            idx *= ic;
            pc += ci;
            if pc >= 1.0 {
                pc -= 1.0;
            }
            pm += mi;
            if pm >= 1.0 {
                pm -= 1.0;
            }
        }
        self.place(start, out, false);
    }

    // ----- music box tine (inharmonic additive) -----------------------------

    fn music_box(&mut self, start: usize, freq: f32, decay: f32, out: Out) {
        let len = (decay * SR) as usize;
        self.scratch(len);
        let tab = self.tab;
        // A slightly worn comb: every tine a few cents off.
        let freq = freq * 2f32.powf(self.rng.bi() * 6.0 / 1200.0);
        let partials = [(1.0f32, 1.0f32, 1.0f32), (2.0, 0.07, 0.5), (6.27, 0.16, 0.18), (17.55, 0.05, 0.05)];
        let mut ph = [0f32; 4];
        let mut inc = [0f32; 4];
        let mut amp = [0f32; 4];
        let mut co = [0f32; 4];
        for (k, &(ra, a, dm)) in partials.iter().enumerate() {
            let f = freq * ra;
            if f < SR * 0.45 {
                inc[k] = f / SR;
                amp[k] = a;
                co[k] = decay_coef(decay * dm);
            }
        }
        let att = Self::ms(1.5) as f32;
        for i in 0..len {
            let mut s = 0.0;
            for k in 0..4 {
                s += tsin(tab, ph[k]) * amp[k];
                amp[k] *= co[k];
                ph[k] += inc[k];
                if ph[k] >= 1.0 {
                    ph[k] -= 1.0;
                }
            }
            let a = if (i as f32) < att { i as f32 / att } else { 1.0 };
            self.sl[i] = s * a;
        }
        self.place(start, out, false);
    }

    // ----- percussion (rendered once, then mixed as one-shots) -------------

    fn render_kick(&mut self, punch: f32, decay: f32, click: f32) -> Vec<f32> {
        let len = (decay * SR) as usize;
        let tab = self.tab;
        let mut v = vec![0.0; len];
        let mut ph = 0.0f32;
        let mut penv = 1.0f32;
        let pc = decay_coef(0.12);
        let mut amp = 1.0f32;
        let ac = decay_coef(decay);
        let att = Self::ms(1.0) as f32;
        let clen = Self::ms(4.0);
        let mut hp = Svf::new(1500.0, 0.7);
        for (i, o) in v.iter_mut().enumerate() {
            let f = 44.0 + 125.0 * punch * penv;
            penv *= pc;
            ph += f / SR;
            if ph >= 1.0 {
                ph -= 1.0;
            }
            let a = if (i as f32) < att { i as f32 / att } else { 1.0 };
            let mut s = tsin(tab, ph) * amp * 1.4;
            if i < clen {
                s += hp.high(self.rng.bi()) * click * (1.0 - i as f32 / clen as f32);
            }
            *o = sat(s) * a;
            amp *= ac;
        }
        v
    }

    fn render_snare(&mut self, tone: f32, decay: f32, bright: f32) -> Vec<f32> {
        let len = (decay * 1.6 * SR) as usize;
        let tab = self.tab;
        let mut v = vec![0.0; len];
        let (mut p1, mut p2) = (0.0f32, 0.0f32);
        let mut ta = 1.0f32;
        let tc = decay_coef(0.09);
        let mut na = 1.0f32;
        let nc = decay_coef(decay);
        let mut bp = Svf::new(1800.0 * bright, 0.8);
        let mut hp = Svf::new(600.0, 0.7);
        let att = Self::ms(0.8) as f32;
        for (i, o) in v.iter_mut().enumerate() {
            p1 = wrap(p1 + 185.0 / SR);
            p2 = wrap(p2 + 330.0 / SR);
            let t = (tsin(tab, p1) + 0.6 * tsin(tab, p2)) * ta * tone;
            let nz = self.rng.bi();
            let n = (bp.band(nz) * 1.3 + hp.high(nz) * 0.45) * na;
            let a = if (i as f32) < att { i as f32 / att } else { 1.0 };
            *o = sat((t + n) * 0.9) * a;
            ta *= tc;
            na *= nc;
        }
        v
    }

    fn render_clap(&mut self) -> Vec<f32> {
        let len = (0.35 * SR) as usize;
        let mut v = vec![0.0; len];
        let mut bp = Svf::new(1300.0, 1.4);
        let bursts = [0usize, Self::ms(9.0), Self::ms(19.0), Self::ms(30.0)];
        let bc = decay_coef(0.025);
        let tc = decay_coef(0.22);
        let mut tail = 1.0f32;
        for (i, o) in v.iter_mut().enumerate() {
            let mut env = 0.0f32;
            for (k, &b) in bursts.iter().enumerate() {
                if i >= b {
                    let g = if k == 3 { 1.0 } else { 0.7 };
                    env += g * bc.powi((i - b) as i32);
                }
            }
            if i > bursts[3] {
                tail *= tc;
                env = env.max(tail * 0.6);
            }
            *o = bp.band(self.rng.bi()) * env * 2.2;
        }
        v
    }

    /// 808-style metallic noise: six square oscillators + white noise,
    /// band- and high-passed. Hats, rides and crashes.
    fn render_metal(&mut self, decay: f32, hp_fc: f32, noise_mix: f32) -> Vec<f32> {
        let len = (decay * 1.2 * SR) as usize;
        let mut v = vec![0.0; len];
        let freqs = [205.3f32, 304.4, 369.6, 522.7, 540.0, 800.0];
        let mut ph = [0f32; 6];
        for p in ph.iter_mut() {
            *p = self.rng.f();
        }
        let mut bp = Svf::new(9500.0, 0.9);
        let mut hp = Svf::new(hp_fc, 0.7);
        let mut amp = 1.0f32;
        let ac = decay_coef(decay);
        let att = Self::ms(0.7) as f32;
        for (i, o) in v.iter_mut().enumerate() {
            let mut sq = 0.0;
            for k in 0..6 {
                ph[k] += freqs[k] * 1.6 / SR;
                if ph[k] >= 1.0 {
                    ph[k] -= 1.0;
                }
                sq += if ph[k] < 0.5 { 1.0 } else { -1.0 };
            }
            let x = sq / 6.0 * (1.0 - noise_mix) + self.rng.bi() * noise_mix;
            let y = hp.high(bp.band(x) * 2.0 + x * 0.3);
            let a = if (i as f32) < att { i as f32 / att } else { 1.0 };
            *o = y * amp * a;
            amp *= ac;
        }
        v
    }

    fn render_tom(&mut self, freq: f32) -> Vec<f32> {
        let len = (0.45 * SR) as usize;
        let tab = self.tab;
        let mut v = vec![0.0; len];
        let mut ph = 0.0f32;
        let mut penv = 1.0f32;
        let pc = decay_coef(0.25);
        let mut amp = 1.0f32;
        let ac = decay_coef(0.42);
        let att = Self::ms(1.0) as f32;
        for (i, o) in v.iter_mut().enumerate() {
            ph = wrap(ph + freq * (1.0 + 0.6 * penv) / SR);
            penv *= pc;
            let a = if (i as f32) < att { i as f32 / att } else { 1.0 };
            *o = (tsin(tab, ph) + self.rng.bi() * 0.06 * penv) * amp * a;
            amp *= ac;
        }
        v
    }

    fn render_tick(&mut self, freq: f32) -> Vec<f32> {
        let len = Self::ms(28.0);
        let tab = self.tab;
        let mut v = vec![0.0; len];
        let mut ph = 0.0;
        let mut amp = 1.0f32;
        let ac = decay_coef(0.02);
        let mut hp = Svf::new(2500.0, 0.8);
        let att = Self::ms(0.4) as f32;
        for (i, o) in v.iter_mut().enumerate() {
            ph = wrap(ph + freq / SR);
            let a = if (i as f32) < att { i as f32 / att } else { 1.0 };
            *o = (tsin(tab, ph) * 0.7 + hp.high(self.rng.bi()) * 0.5) * amp * a;
            amp *= ac;
        }
        v
    }

    /// Band-passed noise sweeping from `f0` to `f1` with a rising (or
    /// falling) amplitude: risers, whooshes, wind.
    #[allow(clippy::too_many_arguments)]
    fn sweep(&mut self, start: usize, len: usize, f0: f32, f1: f32, a0: f32, a1: f32, q: f32, out: Out) {
        self.scratch(len);
        let mut f = Svf::new(f0, q);
        let fade = Self::ms(30.0).min(len / 2).max(1);
        for i in 0..len {
            let t = i as f32 / len as f32;
            if i & 31 == 0 {
                f.set(f0 * (f1 / f0).powf(t), q);
            }
            let a = a0 + (a1 - a0) * t;
            let edge = (i.min(len - i) as f32 / fade as f32).min(1.0);
            self.sl[i] = f.band(self.rng.bi()) * a * edge;
        }
        self.place(start, out, false);
    }

    /// A continuous noise bed covering the whole loop plus `xfade` samples,
    /// with an equal-power fade-in at the start and fade-out past the loop
    /// end, so after tail folding it is seamless.
    fn bed(&mut self, xfade: usize, fc: f32, brown: bool, lfo_hz: f32, out: Out) {
        let len = (self.n + xfade).min(self.total);
        self.scratch(len);
        let tab = self.tab;
        let mut f = Svf::new(fc, 0.7);
        let mut acc = 0.0f32;
        let mut lph = 0.0f32;
        let n = self.n;
        for i in 0..len {
            let w = self.rng.bi();
            let x = if brown {
                acc = acc * 0.995 + w * 0.1;
                acc
            } else {
                w
            };
            // LFO with an integer number of cycles per loop stays seamless.
            lph = wrap(lph + lfo_hz / SR);
            let l = 0.75 + 0.25 * tsin(tab, lph);
            let edge = if i < xfade {
                (i as f32 / xfade as f32 * PI * 0.5).sin()
            } else if i >= n {
                ((i - n) as f32 / xfade as f32 * PI * 0.5).cos()
            } else {
                1.0
            };
            self.sl[i] = f.low(x) * l * edge;
        }
        self.place(0, out, false);
    }

    /// Sidechain envelope per sample (1 = no duck).
    fn duck_env(&self, depth: f32, release: f32) -> Vec<f32> {
        let mut g = vec![1.0f32; self.total];
        if depth <= 0.0 {
            return g;
        }
        let att = Self::ms(4.0);
        let len = (release * 4.0 * SR) as usize;
        let rc = decay_coef(release * 3.0);
        let mut shape = Vec::with_capacity(len);
        let mut lvl = 1.0f32;
        for i in 0..len {
            let s = if i < att {
                i as f32 / att as f32
            } else {
                lvl *= rc;
                lvl
            };
            shape.push(1.0 - depth * s);
        }
        let n = self.n;
        // Each kick also ducks the tail region one loop later (the tail is
        // folded back onto the start, where those kicks really are).
        for &k in self.kicks.iter() {
            for k2 in [k, k + n] {
                for (i, &s) in shape.iter().enumerate() {
                    let j = k2 + i;
                    if j >= self.total {
                        break;
                    }
                    if s < g[j] {
                        g[j] = s;
                    }
                }
            }
        }
        g
    }
}

/// Final mix settings for one track.
struct Mix {
    rev_size: f32,
    rev_damp: f32,
    rev_wet: f32,
    predelay: f32,
    dly_beats: f64,
    dly_fb: f32,
    dly_wet: f32,
    duck_depth: f32,
    duck_release: f32,
    target_rms: f32,
}

impl Engine {
    /// Sum buses, run effects, fold the tail onto the start, trim to the
    /// target loudness and soft-limit. Returns interleaved stereo.
    fn master(self, m: &Mix, fold: bool) -> Vec<f32> {
        let duck = self.duck_env(m.duck_depth, m.duck_release);
        let (rl, rr) = reverb(&self.rev, m.rev_size, m.rev_damp, m.predelay);
        let dlen = ((m.dly_beats * self.spb).round() as usize).max(1);
        let (el, er) = pingpong(&self.dly, dlen, m.dly_fb, 0.35);
        let total = self.total;
        let n = self.n;
        let mut l = vec![0.0f32; total];
        let mut r = vec![0.0f32; total];
        for i in 0..total {
            l[i] = self.ml[i] + self.dl[i] * duck[i] + rl[i] * m.rev_wet + el[i] * m.dly_wet;
            r[i] = self.mr[i] + self.dr[i] * duck[i] + rr[i] * m.rev_wet + er[i] * m.dly_wet;
        }
        if fold {
            // Fold the tail back onto the start (the music before beat 0 of
            // the next loop *is* the end of this one). Fade its far end.
            let tail = total - n;
            let fade = (tail / 5).max(1);
            for i in 0..tail.min(n) {
                let g = if tail - i < fade {
                    (tail - i) as f32 / fade as f32
                } else {
                    1.0
                };
                l[i] += l[n + i] * g;
                r[i] += r[n + i] * g;
            }
        }
        l.truncate(n);
        r.truncate(n);
        finish(&mut l, &mut r, m.target_rms, 1.8);
        interleave(&l, &r)
    }
}

/// Loudness trim + soft-knee limiter with a hard ceiling below 1.0.
fn finish(l: &mut [f32], r: &mut [f32], target_rms: f32, max_gain_over_peak: f32) {
    let n = l.len().max(1);
    let mut sum = 0.0f64;
    let mut peak = 0.0f32;
    for i in 0..l.len() {
        let (a, b) = (l[i], r[i]);
        sum += (a * a + b * b) as f64;
        peak = peak.max(a.abs()).max(b.abs());
    }
    let rms = (sum / (2 * n) as f64).sqrt() as f32;
    if rms <= 1e-9 || !rms.is_finite() {
        return;
    }
    // Don't push peaks too far into the limiter: transients stay alive.
    let gain = (target_rms / rms).min(max_gain_over_peak / peak.max(1e-6));
    for x in l.iter_mut().chain(r.iter_mut()) {
        *x = soft_limit(*x * gain);
    }
}

/// Linear below the knee, tanh-shaped above, never beyond `CEIL`.
#[inline(always)]
fn soft_limit(x: f32) -> f32 {
    const KNEE: f32 = 0.72;
    const CEIL: f32 = 0.98;
    if !x.is_finite() {
        return 0.0;
    }
    let a = x.abs();
    if a <= KNEE {
        x
    } else {
        let room = CEIL - KNEE;
        let y = KNEE + room * ((a - KNEE) / room).tanh();
        y.min(CEIL).copysign(x)
    }
}

fn interleave(l: &[f32], r: &[f32]) -> Vec<f32> {
    let mut out = Vec::with_capacity(l.len() * 2);
    for i in 0..l.len() {
        out.push(l[i]);
        out.push(r[i]);
    }
    out
}

// ---------------------------------------------------------------------------
// WAV encoding / decoding
// ---------------------------------------------------------------------------

/// Encode interleaved stereo `f32` samples as a 16-bit PCM stereo WAV file.
pub fn wav_bytes(samples_lr: &[f32], sample_rate: u32) -> Vec<u8> {
    let frames = samples_lr.len() / 2;
    let data_len = (frames * 4) as u32;
    let mut b = Vec::with_capacity(44 + data_len as usize);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVE");
    b.extend_from_slice(b"fmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes()); // PCM
    b.extend_from_slice(&2u16.to_le_bytes()); // stereo
    b.extend_from_slice(&sample_rate.to_le_bytes());
    b.extend_from_slice(&(sample_rate * 4).to_le_bytes());
    b.extend_from_slice(&4u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for &x in &samples_lr[..frames * 2] {
        let x = if x.is_finite() { x.clamp(-1.0, 1.0) } else { 0.0 };
        b.extend_from_slice(&((x * 32767.0).round() as i16).to_le_bytes());
    }
    b
}

/// A decoded PCM WAV (for tests and tooling).
#[derive(Debug, Clone)]
pub struct WavInfo {
    pub channels: u16,
    pub sample_rate: u32,
    pub bits_per_sample: u16,
    /// Interleaved samples.
    pub samples: Vec<i16>,
}

impl WavInfo {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1) as usize
    }
    pub fn duration_secs(&self) -> f64 {
        self.frames() as f64 / self.sample_rate.max(1) as f64
    }
}

/// Parse a 16-bit PCM WAV. Returns `None` for anything malformed.
pub fn parse_wav(bytes: &[u8]) -> Option<WavInfo> {
    let u16_at = |i: usize| -> Option<u16> { Some(u16::from_le_bytes(bytes.get(i..i + 2)?.try_into().ok()?)) };
    let u32_at = |i: usize| -> Option<u32> { Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?)) };
    if bytes.get(0..4)? != b"RIFF" || bytes.get(8..12)? != b"WAVE" {
        return None;
    }
    let mut pos = 12;
    let mut fmt: Option<(u16, u32, u16)> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32_at(pos + 4)? as usize;
        let body = pos + 8;
        if id == b"fmt " {
            if u16_at(body)? != 1 {
                return None;
            }
            fmt = Some((u16_at(body + 2)?, u32_at(body + 4)?, u16_at(body + 14)?));
        } else if id == b"data" {
            let (channels, sample_rate, bits) = fmt?;
            if bits != 16 || channels == 0 {
                return None;
            }
            let data = bytes.get(body..body + size)?;
            let samples = data
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]))
                .collect();
            return Some(WavInfo {
                channels,
                sample_rate,
                bits_per_sample: bits,
                samples,
            });
        }
        pos = body + size + (size & 1);
    }
    None
}

// ---------------------------------------------------------------------------
// Public render entry points
// ---------------------------------------------------------------------------

/// Number of samples (per channel) in the rendered loop of `track`.
pub fn track_len_samples(track: TrackId) -> usize {
    (track.length_secs() * SAMPLE_RATE as f64).round() as usize
}

/// Render a whole track as a seamlessly looping 16-bit stereo WAV, exactly
/// `track.length_secs()` long, beat 0 at sample 0.
pub fn render_track(track: TrackId) -> Vec<u8> {
    wav_bytes(&render_track_samples(track), SAMPLE_RATE)
}

/// Same as [`render_track`] but returns interleaved `f32` stereo samples.
pub fn render_track_samples(track: TrackId) -> Vec<f32> {
    let n = track_len_samples(track);
    let tail = (TAIL_SECS * SR) as usize;
    let seed = 0x5EED_0000 + track as u64 * 7919;
    let mut e = Engine::new(n, tail, track.bpm(), seed);
    let mix = match track {
        TrackId::Title => compose_title(&mut e),
        TrackId::Flight => compose_flight(&mut e),
        TrackId::Battle => compose_battle(&mut e),
        TrackId::Lullaby => compose_lullaby(&mut e),
        TrackId::Crash => compose_crash(&mut e),
        TrackId::End => compose_end(&mut e),
    };
    e.master(&mix, true)
}

// ---------------------------------------------------------------------------
// Composition helpers
// ---------------------------------------------------------------------------

/// (beat, length in beats, MIDI note)
type Note = (f64, f64, i32);

/// A chord: (start beat, length in beats, bass note, upper voicing).
type Chord = (f64, f64, i32, &'static [i32]);

fn pad_chord(e: &mut Engine, c: &(f64, f64, i32, &[i32]), tone: &Tone, gain: f32, out: Out, strum_ms: f32) {
    let (b, d, _, notes) = *c;
    let gate = e.span(b, b + d) + Engine::ms(90.0);
    for (k, &m) in notes.iter().enumerate() {
        let st = e.at(b) + Engine::ms(k as f32 * strum_ms) + e.late(6.0);
        let spread = if notes.len() > 1 {
            k as f32 / (notes.len() - 1) as f32 * 2.0 - 1.0
        } else {
            0.0
        };
        let g = gain * e.hum(0.06);
        e.tone(st, gate, mtof(m as f32), tone, Out { gain: g, pan: spread * 0.35, ..out });
    }
}

// ---------------------------------------------------------------------------
// Title: Db major, 72 BPM, 8 bars. Heavenly pad, celesta melody, harp.
// I(maj9) - vi9 - IVmaj7 - V7sus4->V7 | iii7 - vi9 - IVmaj9 - Vsus4->V7
// ---------------------------------------------------------------------------

const TITLE_CHORDS: [Chord; 10] = [
    (0.0, 4.0, 37, &[56, 60, 63, 65]),     // Dbmaj9 (no root)
    (4.0, 4.0, 34, &[56, 60, 61, 65]),     // Bbm9
    (8.0, 4.0, 42, &[54, 58, 61, 65]),     // Gbmaj7
    (12.0, 2.0, 44, &[56, 61, 63, 66]),    // Ab7sus4
    (14.0, 2.0, 44, &[56, 60, 63, 66]),    // Ab7
    (16.0, 4.0, 41, &[56, 60, 63, 65]),    // Fm7
    (20.0, 4.0, 34, &[56, 60, 61, 65]),    // Bbm9
    (24.0, 4.0, 42, &[54, 58, 61, 65, 68]), // Gbmaj9
    (28.0, 2.0, 44, &[56, 61, 63, 65]),    // Absus4(6)
    (30.0, 2.0, 44, &[56, 60, 63, 66]),    // Ab7
];

const TITLE_MELODY: [Note; 30] = [
    // A: a question
    (1.0, 1.5, 77),
    (2.5, 0.5, 80),
    (3.0, 1.0, 78),
    (4.0, 2.0, 77),
    (6.0, 1.0, 75),
    (7.0, 1.0, 73),
    (8.0, 1.5, 73),
    (9.5, 0.5, 70),
    (10.0, 0.5, 72),
    (10.5, 1.5, 73),
    (12.0, 2.0, 75),
    (14.0, 1.0, 73),
    (15.0, 1.0, 72),
    // B: reaching higher, then settling
    (16.0, 1.0, 80),
    (17.0, 1.5, 84),
    (18.5, 0.5, 82),
    (19.0, 1.0, 80),
    (20.0, 2.0, 85),
    (22.0, 1.0, 84),
    (23.0, 1.0, 80),
    (24.0, 1.5, 82),
    (25.5, 0.5, 80),
    (26.0, 1.0, 77),
    (27.0, 0.5, 78),
    (27.5, 0.5, 80),
    (28.0, 2.0, 75),
    (30.0, 1.0, 72),
    (31.0, 0.5, 73),
    (31.5, 0.25, 75),
    (31.75, 0.25, 77),
];

fn celesta(e: &mut Engine, beat: f64, midi: i32, gain: f32, pan: f32) {
    let st = e.at(beat) + e.late(8.0);
    let g = gain * e.hum(0.1);
    let f = mtof(midi as f32);
    e.bell(st, f, 3.2, 4.0, 1.1, Out::new(g).pan(pan).rev(0.55).dly(0.22));
    // Octave shimmer partial, very soft.
    e.bell(st, f * 2.0, 1.4, 3.0, 0.4, Out::new(g * 0.12).pan(-pan).rev(0.8));
}

fn shimmer_run(e: &mut Engine, beat: f64, notes: &[i32], step_beats: f64, gain: f32) {
    for (k, &m) in notes.iter().enumerate() {
        let st = e.at(beat + k as f64 * step_beats);
        let pan = (k as f32 * 0.9).sin() * 0.7;
        let g = gain * (1.0 - k as f32 / notes.len() as f32 * 0.5);
        e.bell(st, mtof(m as f32), 2.0, 3.5, 0.6, Out::new(g).pan(pan).rev(0.9).dly(0.3));
    }
}

fn compose_title(e: &mut Engine) -> Mix {
    let pad = Tone::pad();
    let sub = Tone::sub_bass();
    for (ci, c) in TITLE_CHORDS.iter().enumerate() {
        let second = c.0 >= 16.0;
        let pg = if second { 0.115 } else { 0.095 };
        pad_chord(e, c, &pad, pg, Out::new(1.0).rev(0.45), 22.0);
        // Bass: the root, plus a lower octave swell in the B half.
        let st = e.at(c.0);
        let gate = e.span(c.0, c.0 + c.1);
        e.tone(st, gate, mtof(c.2 as f32), &sub, Out::new(0.18).rev(0.08));
        if second && ci % 2 == 1 {
            e.tone(st, gate, mtof((c.2 + 12) as f32), &sub, Out::new(0.08).rev(0.2));
        }
        // Harp: sparse in A, flowing 8ths in B (rising, then turning back).
        let tones: Vec<i32> = c.3.iter().copied().chain(c.3.iter().take(2).map(|m| m + 12)).collect();
        let steps = (c.1 * 2.0) as usize;
        for s in 0..steps {
            if !second && s % 2 == 1 {
                continue;
            }
            if !second && ci < 2 && s > 2 {
                continue;
            }
            let idx = if s < tones.len() { s } else { tones.len() * 2 - s - 2 };
            let m = tones[idx.min(tones.len() - 1)] + 12;
            let beat = c.0 + s as f64 * 0.5;
            let st = e.at(beat) + e.late(10.0);
            let g = if second { 0.2 } else { 0.14 } * e.hum(0.15);
            let pan = -0.45 + 0.9 * (idx as f32 / tones.len() as f32);
            e.pluck(st, mtof(m as f32), 2.6, 0.55, Out::new(g).pan(pan).rev(0.5).dly(0.12));
        }
    }
    for &(b, d, m) in TITLE_MELODY.iter() {
        let pan = ((b * 0.7).sin() * 0.25) as f32;
        let gain = 0.30 + (d as f32).min(2.0) * 0.03;
        celesta(e, b, m, gain, pan);
    }
    // Shimmers at the two phrase heads, and an airy breath into the loop.
    shimmer_run(e, 0.0, &[85, 89, 92, 94, 97], 0.25, 0.06);
    shimmer_run(e, 16.0, &[80, 84, 87, 89, 92, 96], 0.2, 0.07);
    let st = e.at(29.0);
    let len = e.span(29.0, 32.0);
    e.sweep(st, len, 900.0, 5200.0, 0.0, 0.05, 1.5, Out::new(1.0).rev(0.7));
    Mix {
        rev_size: 0.88,
        rev_damp: 0.35,
        rev_wet: 0.9,
        predelay: 0.03,
        dly_beats: 0.75,
        dly_fb: 0.38,
        dly_wet: 0.5,
        duck_depth: 0.0,
        duck_release: 0.1,
        target_rms: 0.14,
    }
}

// ---------------------------------------------------------------------------
// End: Db major, 80 BPM, 8 bars. The title theme, resolved and at peace,
// with the lullaby's music box answering at the very end.
// ---------------------------------------------------------------------------

const END_CHORDS: [Chord; 8] = [
    (0.0, 4.0, 42, &[54, 58, 61, 65]),     // Gbmaj7
    (4.0, 4.0, 44, &[56, 58, 60, 63]),     // Ab(add9)
    (8.0, 4.0, 41, &[56, 60, 63, 65]),     // Fm7
    (12.0, 4.0, 34, &[56, 60, 61, 65]),    // Bbm9
    (16.0, 4.0, 42, &[54, 58, 61, 65, 68]), // Gbmaj9
    (20.0, 2.0, 44, &[56, 61, 63, 66]),    // Ab7sus4
    (22.0, 2.0, 44, &[56, 60, 63, 66]),    // Ab7
    (24.0, 8.0, 37, &[53, 56, 60, 63, 65]), // Dbmaj9, held home
];

const END_MELODY: [Note; 18] = [
    (1.0, 1.5, 77),
    (2.5, 0.5, 80),
    (3.0, 1.0, 78),
    (4.0, 2.0, 77),
    (6.0, 1.0, 75),
    (7.0, 1.0, 72),
    (8.0, 2.0, 72),
    (10.0, 1.0, 75),
    (11.0, 1.0, 80),
    (12.0, 3.0, 77),
    (15.0, 1.0, 75),
    (16.0, 1.5, 77),
    (17.5, 0.5, 78),
    (18.0, 2.0, 80),
    (20.0, 2.0, 82),
    (22.0, 1.0, 80),
    (23.0, 1.0, 72),
    (24.0, 6.0, 73),
];

fn compose_end(e: &mut Engine) -> Mix {
    let pad = Tone::pad();
    let sub = Tone::sub_bass();
    let strings = Tone::strings();
    for (ci, c) in END_CHORDS.iter().enumerate() {
        let swell = 0.09 + ci as f32 * 0.006;
        pad_chord(e, c, &pad, swell, Out::new(1.0).rev(0.5), 26.0);
        let st = e.at(c.0);
        let gate = e.span(c.0, c.0 + c.1);
        e.tone(st, gate, mtof(c.2 as f32), &sub, Out::new(0.18).rev(0.1));
        // Cello-ish line an octave above the bass.
        let st2 = st + e.late(20.0);
        e.tone(st2, gate, mtof((c.2 + 12) as f32), &strings, Out::new(0.07).pan(-0.3).rev(0.4));
        // Harp rolls up each chord.
        let n = c.3.len();
        for (k, &m) in c.3.iter().enumerate() {
            let st = e.at(c.0) + Engine::ms(70.0 * k as f32) + e.late(8.0);
            let g = 0.15 * e.hum(0.12);
            e.pluck(st, mtof((m + 12) as f32), 3.0, 0.5, Out::new(g).pan(-0.4 + 0.8 * k as f32 / n as f32).rev(0.5));
        }
    }
    for &(b, _d, m) in END_MELODY.iter() {
        celesta(e, b, m, 0.32, 0.1);
    }
    // The lullaby's opening phrase, transposed home to Db, on a music box.
    let mb = [(26.0, 80), (27.0, 77), (27.5, 78), (28.0, 80), (29.5, 73), (30.0, 85)];
    for &(b, m) in mb.iter() {
        let st = e.at(b) + e.late(6.0);
        e.music_box(st, mtof((m + 12) as f32), 2.0, Out::new(0.12).pan(0.4).rev(0.6).dly(0.25));
    }
    shimmer_run(e, 24.0, &[85, 87, 89, 92, 94, 97, 101], 0.25, 0.07);
    Mix {
        rev_size: 0.89,
        rev_damp: 0.3,
        rev_wet: 0.95,
        predelay: 0.035,
        dly_beats: 0.75,
        dly_fb: 0.35,
        dly_wet: 0.45,
        duck_depth: 0.0,
        duck_release: 0.1,
        target_rms: 0.14,
    }
}

// ---------------------------------------------------------------------------
// Lullaby: F major, 66 BPM, 8 bars. Plucked-string arpeggios, a slightly
// worn music box, and a pad that only arrives for the second phrase.
// ---------------------------------------------------------------------------

const LULLABY_CHORDS: [(f64, f64, [i32; 5]); 9] = [
    (0.0, 4.0, [41, 48, 57, 60, 65]),  // F
    (4.0, 4.0, [40, 45, 52, 55, 60]),  // Am7/E
    (8.0, 4.0, [38, 45, 53, 57, 60]),  // Dm7
    (12.0, 4.0, [34, 41, 50, 57, 62]), // Bbmaj7
    (16.0, 4.0, [45, 48, 53, 57, 60]), // F/A
    (20.0, 4.0, [43, 50, 53, 58, 62]), // Gm7
    (24.0, 4.0, [36, 46, 50, 53, 57]), // Bbmaj7/C
    (28.0, 2.0, [36, 43, 46, 53, 55]), // C7sus4
    (30.0, 2.0, [36, 43, 46, 52, 55]), // C7
];

const LULLABY_MELODY: [Note; 34] = [
    (0.0, 1.0, 84),
    (1.0, 0.5, 81),
    (1.5, 0.5, 82),
    (2.0, 1.5, 84),
    (3.5, 0.5, 77),
    (4.0, 1.0, 88),
    (5.0, 0.5, 86),
    (5.5, 1.5, 84),
    (7.0, 1.0, 79),
    (8.0, 1.5, 81),
    (9.5, 0.5, 77),
    (10.0, 1.0, 86),
    (11.0, 1.0, 84),
    (12.0, 2.0, 81),
    (14.0, 0.5, 82),
    (14.5, 0.5, 81),
    (15.0, 1.0, 79),
    (16.0, 1.0, 77),
    (17.0, 0.5, 81),
    (17.5, 0.5, 84),
    (18.0, 1.5, 89),
    (19.5, 0.5, 88),
    (20.0, 1.0, 86),
    (21.0, 1.0, 82),
    (22.0, 0.5, 86),
    (22.5, 0.5, 84),
    (23.0, 1.0, 82),
    (24.0, 1.5, 81),
    (25.5, 0.5, 79),
    (26.0, 1.0, 77),
    (27.0, 1.0, 81),
    (28.0, 2.0, 79),
    (30.5, 0.5, 76),
    (31.0, 1.0, 79),
];

fn compose_lullaby(e: &mut Engine) -> Mix {
    let pat_a = [0usize, 2, 3, 4, 3, 2, 1, 2];
    let pat_b = [0usize, 2, 4, 3, 1, 3, 4, 2];
    let sub = Tone::sub_bass();
    let pad = Tone {
        saws: 3,
        cut: 450.0,
        cut_env: 600.0,
        detune: 10.0,
        ..Tone::pad()
    };
    for (ci, &(b, d, tones)) in LULLABY_CHORDS.iter().enumerate() {
        let second = b >= 16.0;
        let pat = if second { &pat_b } else { &pat_a };
        let steps = (d * 2.0) as usize;
        for s in 0..steps {
            // A gentle lilt: offbeat eighths sit a touch late.
            let swing = if s % 2 == 1 { 0.035 } else { 0.0 };
            let beat = b + s as f64 * 0.5 + swing;
            let idx = pat[s % 8];
            let m = tones[idx];
            let st = e.at(beat) + e.late(7.0);
            let accent = if s == 0 { 1.25 } else if s % 2 == 0 { 1.0 } else { 0.8 };
            let g = 0.3 * accent * e.hum(0.12);
            let pan = -0.35 + idx as f32 * 0.17;
            let decay = if idx == 0 { 3.2 } else { 2.2 };
            e.pluck(st, mtof(m as f32), decay, 0.45 + 0.1 * idx as f32 / 4.0, Out::new(g).pan(pan).rev(0.35));
        }
        // Bar 8 flourish: a quick upward roll into the top of the loop.
        if ci == 8 {
            for (k, &m) in [55, 58, 60, 64, 67].iter().enumerate() {
                let st = e.at(31.0 + k as f64 * 0.167) + e.late(5.0);
                e.pluck(st, mtof(m as f32), 2.0, 0.6, Out::new(0.18).pan(0.2 + k as f32 * 0.1).rev(0.45));
            }
        }
        let st = e.at(b);
        let gate = e.span(b, b + d);
        e.tone(st, gate, mtof((tones[0] + 12) as f32), &sub, Out::new(0.09).rev(0.15));
        if second {
            let voicing: Vec<i32> = tones[2..].iter().map(|m| m + 12).collect();
            for (k, &m) in voicing.iter().enumerate() {
                let st = e.at(b) + Engine::ms(30.0 * k as f32);
                e.tone(st, gate + Engine::ms(80.0), mtof(m as f32), &pad, Out::new(0.05).pan(-0.3 + 0.3 * k as f32).rev(0.6));
            }
        }
    }
    for &(b, d, m) in LULLABY_MELODY.iter() {
        let st = e.at(b) + e.late(9.0);
        let g = 0.26 * e.hum(0.1);
        let decay = 1.4 + d as f32;
        e.music_box(st, mtof(m as f32), decay, Out::new(g).pan(0.15).rev(0.45).dly(0.18));
    }
    Mix {
        rev_size: 0.86,
        rev_damp: 0.45,
        rev_wet: 0.8,
        predelay: 0.02,
        dly_beats: 1.5,
        dly_fb: 0.3,
        dly_wet: 0.35,
        duck_depth: 0.0,
        duck_release: 0.1,
        target_rms: 0.12,
    }
}

// ---------------------------------------------------------------------------
// Flight: D major, 100 BPM, 16 bars. Soaring pad, 16th arpeggiator through
// the delay, a flute line (A) handing over to swelling strings (B).
// ---------------------------------------------------------------------------

const FLIGHT_CHORDS: [Chord; 17] = [
    (0.0, 4.0, 38, &[57, 62, 66, 69]),   // D
    (4.0, 4.0, 37, &[57, 61, 64, 69]),   // A/C#
    (8.0, 4.0, 35, &[57, 62, 66, 69]),   // Bm7
    (12.0, 4.0, 31, &[55, 59, 62, 66]),  // Gmaj7
    (16.0, 4.0, 42, &[57, 62, 66, 69]),  // D/F#
    (20.0, 4.0, 43, &[55, 59, 62, 67]),  // G
    (24.0, 4.0, 40, &[55, 59, 62, 64]),  // Em7
    (28.0, 2.0, 45, &[57, 62, 64, 69]),  // Asus4
    (30.0, 2.0, 45, &[57, 61, 64, 69]),  // A
    (32.0, 4.0, 43, &[55, 59, 62, 69]),  // Gadd9
    (36.0, 4.0, 45, &[57, 61, 64, 69]),  // A
    (40.0, 4.0, 42, &[57, 61, 64, 66]),  // F#m7
    (44.0, 4.0, 35, &[57, 62, 66, 69]),  // Bm7
    (48.0, 4.0, 43, &[55, 59, 62, 66]),  // Gmaj7
    (52.0, 4.0, 45, &[57, 61, 64, 69]),  // A
    (56.0, 4.0, 35, &[57, 62, 66, 69]),  // Bm7
    (60.0, 4.0, 45, &[57, 62, 64, 69]),  // Asus4 (-> A on beat 62)
];

const FLIGHT_FLUTE: [Note; 26] = [
    (0.0, 2.0, 86),
    (2.0, 1.0, 81),
    (3.0, 1.0, 78),
    (4.0, 1.5, 76),
    (5.5, 0.5, 78),
    (6.0, 2.0, 81),
    (8.0, 1.5, 83),
    (9.5, 0.5, 81),
    (10.0, 1.0, 78),
    (11.0, 1.0, 74),
    (12.0, 3.0, 76),
    (16.0, 2.0, 86),
    (18.0, 1.0, 85),
    (19.0, 1.0, 81),
    (20.0, 1.5, 83),
    (21.5, 0.5, 86),
    (22.0, 1.0, 83),
    (23.0, 1.0, 79),
    (24.0, 2.0, 81),
    (26.0, 1.0, 79),
    (27.0, 0.5, 78),
    (27.5, 0.5, 76),
    (28.0, 1.5, 74),
    (29.5, 2.5, 73),
    (15.0, 0.5, 78),
    (15.5, 0.5, 81),
];

const FLIGHT_STRINGS: [Note; 16] = [
    (32.0, 3.0, 83),
    (35.0, 1.0, 81),
    (36.0, 2.0, 85),
    (38.0, 2.0, 88),
    (40.0, 3.0, 90),
    (43.0, 1.0, 88),
    (44.0, 4.0, 86),
    (48.0, 2.0, 83),
    (50.0, 1.0, 86),
    (51.0, 1.0, 90),
    (52.0, 3.0, 88),
    (55.0, 1.0, 85),
    (56.0, 2.0, 86),
    (58.0, 2.0, 93),
    (60.0, 2.0, 88),
    (62.0, 2.0, 88),
];

fn compose_flight(e: &mut Engine) -> Mix {
    let pad = Tone::pad();
    let arp = Tone::arp();
    let flute = Tone::flute();
    let strings = Tone::strings();
    let bass = Tone {
        env: Adsr::new(0.01, 0.6, 0.7, 0.15),
        f_dec: 0.3,
        cut_env: 900.0,
        ..Tone::bass()
    };
    let kick = e.render_kick(0.8, 0.45, 0.25);
    let shaker = e.render_metal(0.05, 6000.0, 0.85);
    let crash = e.render_metal(1.6, 4500.0, 0.6);
    let tom_hi = e.render_tom(130.0);
    let tom_lo = e.render_tom(92.0);
    let arp_pat = [0usize, 1, 2, 3, 4, 3, 2, 1, 0, 2, 4, 5, 4, 2, 3, 1];
    for (ci, c) in FLIGHT_CHORDS.iter().enumerate() {
        let b_sec = c.0 >= 32.0;
        let pg = if b_sec { 0.1 } else { 0.085 };
        pad_chord(e, c, &pad, pg, Out::new(1.0).rev(0.4), 15.0);
        // Bass: held in A, pulsing 8ths in B.
        let root = mtof(c.2 as f32);
        if b_sec {
            for s in 0..(c.1 * 2.0) as usize {
                let st = e.at(c.0 + s as f64 * 0.5);
                let g = if s % 2 == 0 { 0.2 } else { 0.15 };
                let gate = e.span(0.0, 0.42);
                e.tone(st, gate, root, &bass, Out::new(g));
            }
        } else {
            let st = e.at(c.0);
            e.tone(st, e.span(c.0, c.0 + c.1 - 0.1), root, &bass, Out::new(0.18));
        }
        // Arpeggiator: 16ths over the chord (+ octave), filter opening
        // across the whole track, through the dotted-8th delay.
        let mut tones: Vec<i32> = c.3.iter().map(|m| m + 12).collect();
        tones.push(c.3[0] + 24);
        tones.push(c.3[1] + 24);
        let steps = (c.1 * 4.0) as usize;
        let open = (ci as f32 / FLIGHT_CHORDS.len() as f32).min(1.0);
        let at = Tone {
            cut: 450.0 + 900.0 * open,
            cut_env: 2500.0 + 2500.0 * open,
            ..arp
        };
        for s in 0..steps {
            if !b_sec && ci < 2 && s % 2 == 1 {
                continue; // first bars: 8ths only, the engine warming up
            }
            let m = tones[arp_pat[s % 16] % tones.len()];
            let beat = c.0 + s as f64 * 0.25;
            let st = e.at(beat);
            let accent = if s % 4 == 0 { 1.0 } else { 0.72 };
            let g = (0.09 + 0.03 * open) * accent * e.hum(0.08);
            let pan = if s % 2 == 0 { -0.3 } else { 0.3 };
            let gate = e.span(0.0, 0.2);
            e.tone(st, gate, mtof(m as f32), &at, Out::new(g).pan(pan).rev(0.25).dly(0.4));
        }
    }
    // Asus4 resolves to A on beat 62.
    pad_chord(e, &(62.0, 2.0, 45, &[57, 61, 64, 69]), &pad, 0.06, Out::new(1.0).rev(0.4), 15.0);
    for &(b, d, m) in FLIGHT_FLUTE.iter() {
        let st = e.at(b) + e.late(10.0);
        let gate = e.span(b, b + d);
        let g = 0.2 * e.hum(0.08);
        e.tone(st, gate, mtof(m as f32), &flute, Out::new(g).pan(0.12).rev(0.45).dly(0.2));
    }
    for &(b, d, m) in FLIGHT_STRINGS.iter() {
        let st = e.at(b) + e.late(12.0);
        let gate = e.span(b, b + d) + Engine::ms(60.0);
        // Octave-doubled for that "whole section" lift.
        e.tone(st, gate, mtof(m as f32), &strings, Out::new(0.12).pan(0.2).rev(0.55).dly(0.1));
        e.tone(st, gate, mtof((m - 12) as f32), &strings, Out::new(0.08).pan(-0.25).rev(0.5));
    }
    // Drums: half-time heartbeat in A, lift into four-on-the-floor in B.
    for beat in 0..64 {
        let b = beat as f64;
        let b_sec = beat >= 32;
        let on = if b_sec { true } else { beat % 2 == 0 };
        if on {
            let g = if beat % 4 == 0 { 0.55 } else { 0.42 };
            let st = e.at(b);
            e.kicks.push(st);
            e.place_sample(&kick, st, Out::new(g));
        }
        if b_sec {
            for h in 0..2 {
                let st = e.at(b + h as f64 * 0.5);
                let g = if h == 1 { 0.22 } else { 0.12 } * e.hum(0.2);
                e.place_sample(&shaker, st, Out::new(g).pan(0.35));
            }
        }
    }
    for &b in &[0.0, 32.0] {
        let st = e.at(b);
        e.place_sample(&crash, st, Out::new(0.16).pan(-0.2).rev(0.3));
    }
    // Tom fill closing the A section.
    for (k, b) in [30.5, 31.0, 31.5, 31.75].iter().enumerate() {
        let st = e.at(*b);
        let t = if k < 2 { &tom_hi } else { &tom_lo };
        e.place_sample(t, st, Out::new(0.3).pan(0.3 - k as f32 * 0.2).rev(0.2));
    }
    // Wind riser over the last bar of each half.
    for &b in &[28.0, 60.0] {
        let st = e.at(b);
        let len = e.span(b, b + 4.0);
        e.sweep(st, len, 300.0, 6000.0, 0.0, 0.12, 1.2, Out::new(1.0).rev(0.4));
    }
    Mix {
        rev_size: 0.86,
        rev_damp: 0.3,
        rev_wet: 0.75,
        predelay: 0.025,
        dly_beats: 0.75,
        dly_fb: 0.42,
        dly_wet: 0.55,
        duck_depth: 0.0,
        duck_release: 0.1,
        target_rms: 0.16,
    }
}

// ---------------------------------------------------------------------------
// Battle: A minor, 128 BPM, 32 bars. Four on the floor, snare+clap on 2 and
// 4, 16th hats, sidechain-pumped bass and pad, a bright hook.
// Sections: 1 groove + filter build (hook enters bar 5), 2 full hook,
// 3 B-section (iv-i-VI-V, call and response), 4 climax with counter-arp.
// ---------------------------------------------------------------------------

const BATTLE_A: [(i32, [i32; 4]); 4] = [
    (45, [57, 60, 64, 69]), // Am
    (41, [57, 60, 65, 69]), // F
    (48, [55, 60, 64, 67]), // C
    (43, [55, 59, 62, 67]), // G
];
const BATTLE_B: [(i32, [i32; 4]); 8] = [
    (38, [57, 62, 65, 69]), // Dm
    (45, [57, 60, 64, 69]), // Am
    (41, [57, 60, 65, 69]), // F
    (40, [56, 59, 64, 68]), // E
    (38, [57, 62, 65, 69]), // Dm
    (45, [57, 60, 64, 69]), // Am
    (46, [58, 62, 65, 70]), // Bb (Neapolitan)
    (40, [56, 59, 62, 68]), // E7
];

/// Four-bar hook (beats relative to its start).
const BATTLE_HOOK: [Note; 25] = [
    (0.0, 0.5, 76),
    (0.5, 0.5, 81),
    (1.0, 0.75, 84),
    (1.75, 0.25, 83),
    (2.0, 0.5, 81),
    (2.5, 1.0, 79),
    (3.5, 0.5, 76),
    (4.0, 0.75, 84),
    (4.75, 0.25, 84),
    (5.0, 0.5, 83),
    (5.5, 0.5, 81),
    (6.0, 1.5, 77),
    (7.5, 0.5, 76),
    (8.0, 0.5, 79),
    (8.5, 0.5, 84),
    (9.0, 0.75, 88),
    (9.75, 0.25, 86),
    (10.0, 0.5, 84),
    (10.5, 1.0, 83),
    (11.5, 0.5, 79),
    (12.0, 1.5, 86),
    (13.5, 0.5, 84),
    (14.0, 1.0, 83),
    (15.0, 0.5, 79),
    (15.5, 0.5, 81),
];

/// B-section call and response (beats relative to bar 17).
const BATTLE_B_LEAD: [Note; 26] = [
    (0.0, 1.5, 77),
    (1.5, 0.5, 76),
    (2.0, 2.0, 74),
    (4.0, 1.0, 72),
    (5.0, 1.0, 76),
    (6.0, 2.0, 81),
    (8.0, 1.5, 84),
    (9.5, 0.5, 81),
    (10.0, 1.0, 79),
    (11.0, 1.0, 77),
    (12.0, 3.0, 80),
    (15.0, 1.0, 83),
    (16.0, 0.5, 86),
    (16.5, 0.5, 84),
    (17.0, 0.5, 81),
    (17.5, 0.5, 77),
    (18.0, 2.0, 81),
    (20.0, 1.5, 84),
    (21.5, 0.5, 83),
    (22.0, 2.0, 81),
    (24.0, 1.0, 82),
    (25.0, 1.0, 86),
    (26.0, 2.0, 89),
    (28.0, 2.0, 88),
    (30.0, 1.0, 86),
    (31.0, 1.0, 83),
];

fn compose_battle(e: &mut Engine) -> Mix {
    let kick = e.render_kick(1.0, 0.38, 0.5);
    let snare = e.render_snare(0.7, 0.16, 1.0);
    let clap = e.render_clap();
    let hats: Vec<Vec<f32>> = (0..4).map(|_| e.render_metal(0.045, 7000.0, 0.55)).collect();
    let open_hat = e.render_metal(0.22, 6500.0, 0.5);
    let crash = e.render_metal(1.8, 4000.0, 0.6);
    let tom_hi = e.render_tom(150.0);
    let tom_lo = e.render_tom(100.0);
    let bass = Tone::bass();
    let lead = Tone::lead();
    let arp = Tone::arp();
    let pad = Tone {
        env: Adsr::new(0.04, 1.0, 0.8, 0.3),
        f_att: 0.05,
        f_dec: 1.2,
        ..Tone::pad()
    };
    let hat_acc = [1.0f32, 0.45, 0.75, 0.5];
    for bar in 0..32usize {
        let b0 = bar as f64 * 4.0;
        let sec = bar / 8;
        let in_sec = bar % 8;
        let (root, voicing) = if sec == 2 { BATTLE_B[in_sec] } else { BATTLE_A[bar % 4] };
        let fill_small = bar % 4 == 3 && bar % 8 != 7;
        let fill_big = bar % 8 == 7;
        // ---- drums ----
        for beat in 0..4 {
            let b = b0 + beat as f64;
            let st = e.at(b);
            e.kicks.push(st);
            e.place_sample(&kick, st, Out::new(0.82));
            if beat % 2 == 1 {
                let in_fill = fill_big && beat == 3;
                if !in_fill {
                    e.place_sample(&snare, st, Out::new(0.42).rev(0.12));
                    e.place_sample(&clap, st + Engine::ms(3.0), Out::new(0.28).pan(0.1).rev(0.25));
                }
            }
            // 16th hats with a human accent curve.
            for h in 0..4 {
                if fill_big && beat == 3 {
                    break;
                }
                let st = e.at(b + h as f64 * 0.25);
                let g = 0.22 * hat_acc[h] * e.hum(0.15) * if sec == 0 && in_sec < 2 { 0.7 } else { 1.0 };
                let k = (e.rng.next_u64() % 4) as usize;
                e.place_sample(&hats[k], st, Out::new(g).pan(0.28));
            }
            if sec >= 2 {
                let st = e.at(b + 0.5);
                e.place_sample(&open_hat, st, Out::new(0.14).pan(-0.25));
            }
        }
        // Ghost snares in the B section.
        if sec == 2 {
            for &gb in &[1.75, 2.75] {
                let st = e.at(b0 + gb);
                e.place_sample(&snare, st, Out::new(0.09).pan(-0.1));
            }
        }
        if fill_small {
            for &fb in &[3.5, 3.75] {
                let st = e.at(b0 + fb);
                e.place_sample(&snare, st, Out::new(0.26).rev(0.1));
            }
        }
        if fill_big {
            // Snare 16ths crescendo with toms underneath.
            for k in 0..4 {
                let st = e.at(b0 + 3.0 + k as f64 * 0.25);
                e.place_sample(&snare, st, Out::new(0.25 + 0.07 * k as f32).rev(0.15));
            }
            let st = e.at(b0 + 2.5);
            e.place_sample(&tom_hi, st, Out::new(0.35).pan(0.3));
            let st = e.at(b0 + 3.25);
            e.place_sample(&tom_lo, st, Out::new(0.35).pan(-0.3));
            let st = e.at(b0 + 2.0);
            let len = e.span(0.0, 2.0);
            e.sweep(st, len, 400.0, 7000.0, 0.0, 0.14, 1.3, Out::new(1.0).rev(0.3));
        }
        if in_sec == 0 {
            let st = e.at(b0);
            e.place_sample(&crash, st, Out::new(0.2).pan(-0.2).rev(0.25));
        }
        // ---- bass: pumping 8ths, octave jumps in B, syncopation in the climax ----
        let pat: [i32; 8] = match sec {
            0 | 1 => [0, 0, 0, 0, 0, 0, 0, 12],
            2 => [0, 0, 12, 0, 0, 12, 0, 7],
            _ => [0, 12, 0, 12, 0, 12, 7, 12],
        };
        for (s, &iv) in pat.iter().enumerate() {
            let st = e.at(b0 + s as f64 * 0.5);
            let gate = e.span(0.0, 0.4);
            let g = if s % 2 == 1 { 0.33 } else { 0.27 };
            e.tone(st, gate, mtof((root + iv) as f32), &bass, Out::new(g).duck());
        }
        // ---- pad: pumping chords; filter climbs through section 1 ----
        let build = if sec == 0 { in_sec as f32 / 7.0 } else { 1.0 };
        let pt = Tone {
            cut: 300.0 + 900.0 * build + if sec == 3 { 400.0 } else { 0.0 },
            cut_env: 800.0 + 1200.0 * build,
            ..pad
        };
        let pg = if sec == 0 { 0.06 + 0.03 * build } else { 0.1 };
        pad_chord(e, &(b0, 4.0, root, &voicing), &pt, pg, Out::new(1.0).rev(0.25).duck(), 8.0);
        // ---- climax counter-arp ----
        if sec == 3 {
            let tones = [voicing[0] + 12, voicing[1] + 12, voicing[2] + 12, voicing[3] + 12];
            for s in 0..16 {
                let m = tones[[0, 2, 1, 3][s % 4]] + if s >= 8 { 12 } else { 0 };
                let st = e.at(b0 + s as f64 * 0.25);
                let gate = e.span(0.0, 0.18);
                let g = 0.06 * if s % 4 == 0 { 1.0 } else { 0.7 };
                e.tone(st, gate, mtof(m as f32), &arp, Out::new(g).pan(-0.35).dly(0.35).rev(0.2));
            }
        }
    }
    // ---- lead ----
    let play = |e: &mut Engine, start: f64, notes: &[Note], shift: i32, gain: f32, cut_boost: f32| {
        let lt = Tone {
            cut: lead.cut + cut_boost,
            ..lead
        };
        for &(b, d, m) in notes.iter() {
            let st = e.at(start + b) + e.late(4.0);
            let gate = e.span(start + b, start + b + d) - Engine::ms(15.0).min(e.span(0.0, d) / 2);
            let g = gain * 1.35 * e.hum(0.07);
            e.tone(st, gate, mtof((m + shift) as f32), &lt, Out::new(g).pan(0.05).rev(0.22).dly(0.28));
        }
    };
    // Section 1, bars 5-8: hook teased, darker.
    play(e, 16.0, &BATTLE_HOOK, 0, 0.13, -900.0);
    // Section 2: hook twice, the second time ending up an octave.
    play(e, 32.0, &BATTLE_HOOK, 0, 0.19, 0.0);
    play(e, 48.0, &BATTLE_HOOK[..20], 0, 0.19, 300.0);
    let tail: [Note; 3] = [(12.0, 1.0, 88), (13.0, 1.0, 86), (14.0, 2.0, 84)];
    play(e, 48.0, &tail, 0, 0.19, 300.0);
    // Section 3: call and response.
    play(e, 64.0, &BATTLE_B_LEAD, 0, 0.18, 200.0);
    // Section 4: the hook again, doubled an octave up.
    play(e, 96.0, &BATTLE_HOOK, 0, 0.19, 500.0);
    play(e, 96.0, &BATTLE_HOOK, 12, 0.07, 0.0);
    play(e, 112.0, &BATTLE_HOOK, 0, 0.2, 700.0);
    play(e, 112.0, &BATTLE_HOOK, 12, 0.08, 0.0);
    Mix {
        rev_size: 0.8,
        rev_damp: 0.4,
        rev_wet: 0.6,
        predelay: 0.015,
        dly_beats: 0.75,
        dly_fb: 0.35,
        dly_wet: 0.4,
        duck_depth: 0.78,
        duck_release: 0.11,
        target_rms: 0.2,
    }
}

// ---------------------------------------------------------------------------
// Crash: E minor (with a Phrygian b2), 140 BPM, 16 bars. Detuned cluster
// pads over an E pedal, low rumble, a ticking clock that doubles its speed,
// heartbeat kicks, brass stabs and a descending chromatic line.
// ---------------------------------------------------------------------------

const CRASH_CHORDS: [Chord; 8] = [
    (0.0, 8.0, 40, &[55, 59, 64, 66]),  // Em(add9)
    (8.0, 8.0, 40, &[53, 57, 60, 64]),  // Fmaj7/E
    (16.0, 8.0, 40, &[55, 59, 64, 66]), // Em(add9)
    (24.0, 8.0, 40, &[58, 62, 65, 70]), // Bb/E (tritone)
    (32.0, 8.0, 40, &[55, 59, 64, 67]), // Em
    (40.0, 8.0, 40, &[55, 60, 64, 67]), // C/E
    (48.0, 8.0, 40, &[57, 60, 64, 69]), // Am/E
    (56.0, 8.0, 40, &[57, 59, 63, 66]), // B7/E
];

fn compose_crash(e: &mut Engine) -> Mix {
    let kick = e.render_kick(0.7, 0.5, 0.2);
    let tick = e.render_tick(3100.0);
    let tock = e.render_tick(2300.0);
    let crash = e.render_metal(2.0, 3500.0, 0.7);
    let pad = Tone {
        detune: 32.0,
        saws: 5,
        cut: 500.0,
        cut_env: 1100.0,
        vib: 9.0,
        ..Tone::pad()
    };
    let bass = Tone {
        cut: 170.0,
        cut_env: 900.0,
        sub: 0.45,
        ..Tone::bass()
    };
    let brass = Tone::brass();
    // Low rumble bed (seamless across the loop).
    let xf = (1.5 * SR) as usize;
    let lfo = 4.0 / e.n as f32 * SR; // four slow swells per loop
    e.bed(xf, 140.0, true, lfo, Out::new(0.22).rev(0.1));
    for (ci, c) in CRASH_CHORDS.iter().enumerate() {
        let second = c.0 >= 32.0;
        pad_chord(e, c, &pad, if second { 0.085 } else { 0.07 }, Out::new(1.0).rev(0.45), 30.0);
        // Pulse bass: 8ths on the pedal, b2 lean at the end of each pair.
        for s in 0..16 {
            let b = c.0 + s as f64 * 0.5;
            let m = if s >= 14 && ci % 2 == 1 { 41 } else { c.2 };
            let st = e.at(b);
            let gate = e.span(0.0, 0.3);
            let g = if s % 2 == 0 { 0.26 } else { 0.18 };
            e.tone(st, gate, mtof(m as f32), &bass, Out::new(g));
        }
        if second {
            // Brass stabs on the "and" of 2 and the 4, answered every other bar.
            for bar in 0..2 {
                let b0 = c.0 + bar as f64 * 4.0;
                for &(off, g) in &[(1.5, 0.06f32), (3.0, 0.05)] {
                    if bar == 1 && off > 2.0 && ci % 2 == 0 {
                        continue;
                    }
                    let st = e.at(b0 + off);
                    let gate = e.span(0.0, 0.35);
                    for &m in c.3.iter() {
                        e.tone(st, gate, mtof((m + 12) as f32), &brass, Out::new(g).pan(0.15).rev(0.3));
                    }
                }
            }
        }
    }
    // Clock: 8ths, then 16ths in the second half (time running out).
    for s in 0..128 {
        let b = s as f64 * 0.5;
        let st = e.at(b);
        let g = if s % 2 == 0 { 0.11 } else { 0.08 };
        let t = if s % 2 == 0 { &tick } else { &tock };
        e.place_sample(t, st, Out::new(g).pan(if s % 2 == 0 { 0.4 } else { -0.4 }).rev(0.2));
        if b >= 32.0 {
            let st = e.at(b + 0.25);
            e.place_sample(&tock, st, Out::new(0.045).pan(-0.4).rev(0.2));
        }
    }
    // Heartbeat kicks: lub-dub on 1, four-on-the-floor in the second half.
    for bar in 0..16 {
        let b0 = bar as f64 * 4.0;
        let hits: &[(f64, f32)] = if bar < 8 {
            &[(0.0, 0.6), (0.5, 0.38), (2.0, 0.45)]
        } else {
            &[(0.0, 0.62), (0.5, 0.36), (1.0, 0.5), (2.0, 0.55), (3.0, 0.5)]
        };
        for &(off, g) in hits {
            let st = e.at(b0 + off);
            e.kicks.push(st);
            e.place_sample(&kick, st, Out::new(g));
        }
    }
    // Descending chromatic glass line in the second half.
    for (k, m) in (81..=88).rev().enumerate() {
        let b = 32.0 + k as f64 * 4.0;
        let st = e.at(b) + e.late(10.0);
        e.bell(st, mtof(m as f32), 3.0, 3.5, 1.4, Out::new(0.16).pan(0.3).rev(0.6).dly(0.3));
        e.bell(st, mtof(m as f32) * 1.012, 3.0, 3.5, 1.0, Out::new(0.07).pan(-0.3).rev(0.6));
    }
    for &b in &[0.0, 32.0] {
        let st = e.at(b);
        e.place_sample(&crash, st, Out::new(0.18).rev(0.3));
    }
    // Tension riser into the loop point.
    let st = e.at(56.0);
    let len = e.span(56.0, 64.0);
    e.sweep(st, len, 200.0, 5000.0, 0.0, 0.16, 2.0, Out::new(1.0).rev(0.35));
    Mix {
        rev_size: 0.84,
        rev_damp: 0.5,
        rev_wet: 0.7,
        predelay: 0.02,
        dly_beats: 0.75,
        dly_fb: 0.4,
        dly_wet: 0.35,
        duck_depth: 0.0,
        duck_release: 0.1,
        target_rms: 0.17,
    }
}

// ---------------------------------------------------------------------------
// SFX
// ---------------------------------------------------------------------------

/// Render a one-shot SFX as a short stereo WAV (< 2 s).
pub fn render_sfx(sfx: Sfx) -> Vec<u8> {
    wav_bytes(&render_sfx_samples(sfx), SAMPLE_RATE)
}

/// Same as [`render_sfx`], interleaved `f32` stereo.
pub fn render_sfx_samples(sfx: Sfx) -> Vec<f32> {
    let secs = match sfx {
        Sfx::GingerbreadCrunch => 0.9,
        Sfx::HitPerfect => 0.6,
        Sfx::HitGood => 0.4,
        Sfx::Miss => 0.4,
        Sfx::SlimeSplat => 0.7,
        Sfx::MarketSting => 1.6,
        Sfx::SugarWarning => 1.0,
        Sfx::UiConfirm => 0.25,
        Sfx::Shimmer => 1.8,
    };
    let n = (secs * SR) as usize;
    let mut e = Engine::new(n, 0, 120.0, 0xC0FFEE + sfx as u64 * 131);
    let (peak, rev) = match sfx {
        Sfx::GingerbreadCrunch => {
            // Low thump, then a cluster of brittle cracks, then crumbs.
            let thump = e.render_tom(58.0);
            e.place_sample(&thump, 0, Out::new(0.9));
            let mut t = 0.0f32;
            for k in 0..14 {
                let len = Engine::ms(10.0 + e.rng.f() * 30.0);
                let st = Engine::ms(t);
                let fc = 1200.0 + e.rng.f() * 3500.0;
                let g = if k < 7 { 0.9 } else { 0.4 } * e.hum(0.25);
                let pan = e.rng.bi() * 0.6;
                e.sweep(st, len, fc, fc * 0.6, g, 0.0, 2.5, Out::new(1.0).pan(pan).rev(0.15));
                t += if k < 7 { 6.0 + e.rng.f() * 18.0 } else { 25.0 + e.rng.f() * 60.0 };
            }
            (0.85, (0.6, 0.12))
        }
        Sfx::HitPerfect => {
            let sparkle = e.render_metal(0.08, 8000.0, 0.4);
            e.bell(0, mtof(88.0), 0.55, 2.0, 1.4, Out::new(0.6).pan(-0.1).rev(0.3));
            e.bell(Engine::ms(35.0), mtof(95.0), 0.5, 2.0, 1.0, Out::new(0.45).pan(0.15).rev(0.35));
            e.place_sample(&sparkle, 0, Out::new(0.35));
            (0.8, (0.7, 0.2))
        }
        Sfx::HitGood => {
            let t = Tone {
                env: Adsr::new(0.002, 0.12, 0.0, 0.08),
                ..Tone::arp()
            };
            e.tone(0, Engine::ms(140.0), mtof(84.0), &t, Out::new(0.8).rev(0.25));
            e.bell(0, mtof(84.0), 0.3, 2.0, 0.6, Out::new(0.3).rev(0.2));
            (0.65, (0.6, 0.15))
        }
        Sfx::Miss => {
            let t = Tone {
                saws: 2,
                detune: 45.0,
                cut: 220.0,
                cut_env: 350.0,
                f_dec: 0.08,
                env: Adsr::new(0.003, 0.18, 0.0, 0.08),
                ..Tone::bass()
            };
            e.tone(0, Engine::ms(200.0), 55.0, &t, Out::new(0.9));
            e.tone(0, Engine::ms(200.0), 52.0, &t, Out::new(0.6));
            let thud = e.render_tom(70.0);
            e.place_sample(&thud, 0, Out::new(0.5));
            (0.7, (0.5, 0.05))
        }
        Sfx::SlimeSplat => {
            let len = Engine::ms(380.0);
            e.sweep(0, len, 2400.0, 260.0, 0.9, 0.05, 3.0, Out::new(1.0).rev(0.15));
            // Bubbly blorps falling in pitch.
            for k in 0..4 {
                let st = Engine::ms(40.0 + k as f32 * 70.0 + e.rng.f() * 20.0);
                let f = 520.0 - k as f32 * 90.0;
                let pan = e.rng.bi() * 0.5;
                e.bell(st, f, 0.16, 1.5, 3.0, Out::new(0.35).pan(pan));
            }
            (0.8, (0.55, 0.1))
        }
        Sfx::MarketSting => {
            // Three descending brass stabs, the last one sagging down.
            let brass = Tone::brass();
            let chords: [(f32, [f32; 3]); 3] = [(0.0, [67.0, 71.0, 74.0]), (0.2, [66.0, 70.0, 73.0]), (0.42, [63.0, 66.0, 70.0])];
            for (k, (t, ch)) in chords.iter().enumerate() {
                let st = Engine::ms(t * 1000.0);
                let gate = if k == 2 { Engine::ms(900.0) } else { Engine::ms(150.0) };
                for &m in ch {
                    e.tone(st, gate, mtof(m - 12.0), &brass, Out::new(0.3).rev(0.25));
                }
            }
            let thump = e.render_kick(0.6, 0.5, 0.1);
            e.place_sample(&thump, Engine::ms(420.0), Out::new(0.5));
            (0.85, (0.75, 0.25))
        }
        Sfx::SugarWarning => {
            let beat = e.render_kick(0.35, 0.35, 0.0);
            e.place_sample(&beat, 0, Out::new(0.9));
            e.place_sample(&beat, Engine::ms(260.0), Out::new(0.6));
            e.bell(Engine::ms(10.0), mtof(81.0), 0.7, 1.0, 0.3, Out::new(0.08).rev(0.3));
            (0.85, (0.6, 0.1))
        }
        Sfx::UiConfirm => {
            e.bell(0, mtof(81.0), 0.18, 2.0, 0.5, Out::new(0.5).pan(-0.1));
            e.bell(Engine::ms(55.0), mtof(88.0), 0.2, 2.0, 0.5, Out::new(0.5).pan(0.1));
            (0.55, (0.5, 0.1))
        }
        Sfx::Shimmer => {
            let notes = [73, 75, 77, 80, 82, 85, 87, 89, 92, 94, 97, 99];
            for (k, &m) in notes.iter().enumerate() {
                let st = Engine::ms(k as f32 * 42.0);
                let pan = (k as f32 * 1.3).sin() * 0.6;
                e.bell(st, mtof(m as f32), 1.1, 3.5, 0.6, Out::new(0.25).pan(pan).rev(0.5));
            }
            (0.7, (0.82, 0.45))
        }
    };
    let m = Mix {
        rev_size: rev.0,
        rev_damp: 0.4,
        rev_wet: rev.1 * 6.0,
        predelay: 0.01,
        dly_beats: 0.5,
        dly_fb: 0.0,
        dly_wet: 0.0,
        duck_depth: 0.0,
        duck_release: 0.1,
        target_rms: 1.0,
    };
    let mut out = e.master_oneshot(&m);
    normalize_peak(&mut out, peak);
    out
}

impl Engine {
    /// Master a one-shot: no folding, a short fade at the very end.
    fn master_oneshot(self, m: &Mix) -> Vec<f32> {
        let n = self.n;
        let (rl, rr) = reverb(&self.rev, m.rev_size, m.rev_damp, m.predelay);
        let mut l = vec![0.0f32; n];
        let mut r = vec![0.0f32; n];
        for i in 0..n {
            l[i] = self.ml[i] + self.dl[i] + rl[i] * m.rev_wet;
            r[i] = self.mr[i] + self.dr[i] + rr[i] * m.rev_wet;
        }
        let fade = Self::ms(40.0).min(n);
        for k in 0..fade {
            let g = k as f32 / fade as f32;
            l[n - 1 - k] *= g;
            r[n - 1 - k] *= g;
        }
        interleave(&l, &r)
    }
}

fn normalize_peak(s: &mut [f32], target: f32) {
    let peak = s.iter().fold(0.0f32, |a, &x| if x.is_finite() { a.max(x.abs()) } else { a });
    if peak > 1e-9 {
        let g = target / peak;
        for x in s.iter_mut() {
            *x = soft_limit(*x * g);
        }
    }
}

// ---------------------------------------------------------------------------
// Voice blips
// ---------------------------------------------------------------------------

/// Vowel formants (F1, F2) in Hz: a, e, i, o, u.
const VOWELS: [(f32, f32); 5] = [(730.0, 1090.0), (530.0, 1840.0), (390.0, 2300.0), (570.0, 840.0), (440.0, 1020.0)];

/// Render one speech-like blip (40-90 ms) for a speaker. `variant` picks a
/// vowel and nudges the pitch so typewriter text sounds like murmuring.
pub fn render_voice_blip(voice: VoiceId, variant: u8) -> Vec<u8> {
    wav_bytes(&render_voice_blip_samples(voice, variant), SAMPLE_RATE)
}

/// Same as [`render_voice_blip`], interleaved `f32` stereo.
pub fn render_voice_blip_samples(voice: VoiceId, variant: u8) -> Vec<f32> {
    // (f0 Hz, duration ms, breath, ring-mod Hz, second-source detune cents, formant shift)
    let (f0, dur_ms, breath, ring, sour, fshift) = match voice {
        VoiceId::Companion => (245.0, 72.0, 0.08, 0.0, 0.0, 1.05),
        VoiceId::SourKid => (390.0, 52.0, 0.05, 0.0, 38.0, 1.22),
        VoiceId::SourElder => (150.0, 86.0, 0.38, 0.0, 0.0, 0.92),
        VoiceId::Alien => (190.0, 62.0, 0.05, 470.0, 0.0, 1.1),
        VoiceId::Generic => (205.0, 66.0, 0.1, 0.0, 0.0, 1.0),
    };
    let semis = [0.0f32, 1.5, -1.0, 2.5, 0.7, -2.0, 3.2, -0.5][(variant % 8) as usize];
    let f0 = f0 * 2f32.powf(semis / 12.0);
    let vowel = VOWELS[(variant as usize * 3 + voice as usize) % VOWELS.len()];
    let n = (dur_ms * 0.001 * SR) as usize;
    let tab = sine_table();
    let mut rng = Rng::new(0xB11B + voice as u64 * 97 + variant as u64);
    let mut f1 = Svf::new(vowel.0 * fshift, 5.0);
    let mut f2 = Svf::new(vowel.1 * fshift, 7.0);
    let mut lp = Svf::new(3500.0, 0.7);
    let (mut p1, mut p2, mut pr) = (0.0f32, 0.0f32, 0.0f32);
    let sour_ratio = 2f32.powf(sour / 1200.0);
    let att = Engine::ms(6.0).max(1);
    let rel = Engine::ms(22.0).max(1);
    let mut out = Vec::with_capacity(n * 2);
    for i in 0..n {
        let t = i as f32 / n as f32;
        // Speech-like contour: a small rise then fall.
        let f = f0 * (1.0 + 0.05 * (t * PI).sin() - 0.04 * t);
        let dt = f / SR;
        p1 += dt;
        if p1 >= 1.0 {
            p1 -= 1.0;
        }
        // Glottal-ish source: band-limited saw (bright buzz).
        let mut src = 2.0 * p1 - 1.0 - blep(p1, dt);
        if sour > 0.0 {
            let dt2 = dt * sour_ratio;
            p2 += dt2;
            if p2 >= 1.0 {
                p2 -= 1.0;
            }
            src = 0.6 * src + 0.6 * (2.0 * p2 - 1.0 - blep(p2, dt2));
        }
        src += rng.bi() * breath;
        if ring > 0.0 {
            pr = wrap(pr + ring / SR);
            src *= 0.35 + 0.65 * tsin(tab, pr);
        }
        let y = f1.band(src) * 1.0 + f2.band(src) * 0.6 + lp.low(src) * 0.15;
        let env = if i < att {
            i as f32 / att as f32
        } else if n - i < rel {
            let x = (n - i) as f32 / rel as f32;
            0.5 - 0.5 * (x * PI).cos()
        } else {
            1.0
        };
        let s = y * env;
        out.push(s);
        out.push(s);
    }
    normalize_peak(&mut out, 0.5);
    out
}

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn cached() -> &'static Vec<(TrackId, Vec<f32>, f64)> {
        static C: OnceLock<Vec<(TrackId, Vec<f32>, f64)>> = OnceLock::new();
        C.get_or_init(|| {
            TrackId::ALL
                .iter()
                .map(|&t| {
                    let t0 = Instant::now();
                    let s = render_track_samples(t);
                    (t, s, t0.elapsed().as_secs_f64())
                })
                .collect()
        })
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| (x * x) as f64).sum::<f64>() / s.len().max(1) as f64).sqrt() as f32
    }

    #[test]
    fn rng_is_deterministic_and_in_range() {
        let mut a = Rng::new(42);
        let mut b = Rng::new(42);
        for _ in 0..1000 {
            let x = a.f();
            assert_eq!(x, b.f());
            assert!((0.0..1.0).contains(&x));
        }
        let mut c = Rng::new(43);
        assert_ne!(Rng::new(42).next_u64(), c.next_u64());
    }

    #[test]
    fn sine_table_matches_sin() {
        let t = sine_table();
        for k in 0..1000 {
            let p = k as f32 / 1000.0;
            assert!((tsin(t, p) - (p * std::f32::consts::TAU).sin()).abs() < 1e-3);
        }
    }

    #[test]
    fn svf_lowpass_passes_dc_and_kills_highs() {
        let mut f = Svf::new(500.0, 0.707);
        let mut y = 0.0;
        for _ in 0..20000 {
            y = f.low(1.0);
        }
        assert!((y - 1.0).abs() < 1e-3);
        let mut f = Svf::new(200.0, 0.707);
        let mut peak = 0.0f32;
        for i in 0..20000 {
            let x = if i % 2 == 0 { 1.0 } else { -1.0 };
            let y = f.low(x);
            if i > 1000 {
                peak = peak.max(y.abs());
            }
        }
        assert!(peak < 0.01, "nyquist leak {peak}");
    }

    #[test]
    fn mtof_is_tuned() {
        assert!((mtof(69.0) - 440.0).abs() < 1e-3);
        assert!((mtof(81.0) - 880.0).abs() < 1e-2);
        assert!((mtof(60.0) - 261.6256).abs() < 1e-2);
    }

    #[test]
    fn soft_limit_is_bounded_and_transparent_below_knee() {
        for k in -2000..2000 {
            let x = k as f32 / 100.0;
            let y = soft_limit(x);
            assert!(y.abs() <= 0.98 + 1e-6);
            if x.abs() <= 0.72 {
                assert_eq!(y, x);
            }
        }
        assert_eq!(soft_limit(f32::NAN), 0.0);
        // Monotonic.
        let mut prev = soft_limit(-5.0);
        for k in -499..500 {
            let y = soft_limit(k as f32 / 100.0);
            assert!(y >= prev);
            prev = y;
        }
    }

    #[test]
    fn karplus_strong_is_in_tune() {
        // Autocorrelation pitch estimate of plucked notes after the attack.
        for &freq in &[110.0f32, 261.63, 440.0, 880.0] {
            let mut e = Engine::new(SR as usize, 0, 120.0, 1);
            e.pluck(0, freq, 1.0, 0.3, Out::new(1.0));
            let s = &e.ml[2000..14000];
            let ac = |lag: usize| -> f32 { (0..s.len() - lag).map(|i| s[i] * s[i + lag]).sum() };
            let expect = SR / freq;
            let lo = (expect * 0.8) as usize;
            let hi = (expect * 1.2) as usize + 1;
            let best = (lo..=hi).max_by(|&a, &b| ac(a).partial_cmp(&ac(b)).unwrap()).unwrap();
            // Parabolic interpolation around the peak.
            let (y0, y1, y2) = (ac(best - 1), ac(best), ac(best + 1));
            let off = 0.5 * (y0 - y2) / (y0 - 2.0 * y1 + y2);
            let period = best as f32 + off;
            let f = SR / period;
            let cents = 1200.0 * (f / freq).log2();
            assert!(cents.abs() < 12.0, "pluck {freq} Hz came out at {f} Hz ({cents} cents)");
        }
    }

    #[test]
    fn wav_roundtrip() {
        let s: Vec<f32> = (0..200).map(|i| ((i as f32) * 0.1).sin() * 0.5).collect();
        let b = wav_bytes(&s, SAMPLE_RATE);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(&b[8..12], b"WAVE");
        assert_eq!(u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize, b.len() - 8);
        let w = parse_wav(&b).unwrap();
        assert_eq!(w.channels, 2);
        assert_eq!(w.sample_rate, SAMPLE_RATE);
        assert_eq!(w.bits_per_sample, 16);
        assert_eq!(w.frames(), 100);
        for (a, &q) in s.iter().zip(w.samples.iter()) {
            assert!((a - q as f32 / 32767.0).abs() < 1e-4);
        }
        assert!(parse_wav(b"nope").is_none());
        assert!(parse_wav(&b[..30]).is_none());
        // Out-of-range and NaN input never panics.
        let b = wav_bytes(&[2.0, -2.0, f32::NAN, f32::INFINITY], SAMPLE_RATE);
        let w = parse_wav(&b).unwrap();
        assert_eq!(w.samples, vec![32767, -32767, 0, 0]);
    }

    #[test]
    fn tracks_have_exact_length_and_valid_header() {
        for (t, s, _) in cached() {
            let n = track_len_samples(*t);
            assert_eq!(s.len(), n * 2, "{t:?}");
            let expected = (t.length_secs() * SAMPLE_RATE as f64).round() as usize;
            assert_eq!(n, expected);
            let b = wav_bytes(s, SAMPLE_RATE);
            let w = parse_wav(&b).unwrap();
            assert_eq!(w.frames(), n);
            assert!((w.duration_secs() - t.length_secs()).abs() < 1.0 / SAMPLE_RATE as f64);
        }
    }

    #[test]
    fn tracks_are_finite_bounded_and_sensibly_loud() {
        for (t, s, _) in cached() {
            assert!(s.iter().all(|x| x.is_finite()), "{t:?} has NaN/inf");
            let peak = s.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            let r = rms(s);
            println!("{t:?}: peak {peak:.3} rms {r:.3}");
            assert!(peak <= 1.0, "{t:?} peak {peak}");
            assert!(peak > 0.3, "{t:?} too quiet, peak {peak}");
            assert!(r > 0.04 && r < 0.35, "{t:?} rms {r}");
            // Not crushed: crest factor stays musical.
            assert!(peak / r > 2.0, "{t:?} crest {}", peak / r);
            // Every bar has sound in it (no dead gaps).
            let bars = t.bars() as usize;
            let per_bar = s.len() / 2 / bars;
            for b in 0..bars {
                let seg = &s[b * per_bar * 2..(b + 1) * per_bar * 2];
                assert!(rms(seg) > 0.01, "{t:?} bar {b} silent");
            }
        }
    }

    #[test]
    fn loop_seam_is_continuous() {
        for (t, s, _) in cached() {
            let frames = s.len() / 2;
            for ch in 0..2 {
                let mut diffs: Vec<f32> = (1..frames).map(|i| (s[i * 2 + ch] - s[(i - 1) * 2 + ch]).abs()).collect();
                let seam = (s[ch] - s[(frames - 1) * 2 + ch]).abs();
                diffs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let p999 = diffs[(diffs.len() as f64 * 0.999) as usize];
                println!("{t:?} ch{ch}: seam jump {seam:.4}, p99.9 {p999:.4}");
                assert!(seam <= p999 + 0.02, "{t:?} seam jump {seam} vs p99.9 {p999}");
            }
            // The level right before and right after the seam is similar
            // (the tail fold filled the start, no swell or dip).
            let w = SAMPLE_RATE as usize / 4;
            let end = rms(&s[(frames - w) * 2..]);
            let start = rms(&s[..w * 2]);
            println!("{t:?}: rms end {end:.3} start {start:.3}");
            assert!(start > end * 0.25 && start < end * 4.0 + 0.05, "{t:?} {start} vs {end}");
        }
    }

    #[test]
    fn sections_vary_not_one_loop() {
        // The second half of every track must differ from the first.
        for (t, s, _) in cached() {
            let half = s.len() / 2;
            let a = &s[..half];
            let b = &s[half..half * 2];
            let diff = rms(&a.iter().zip(b).map(|(x, y)| x - y).collect::<Vec<_>>());
            assert!(diff > rms(a) * 0.3, "{t:?} halves too similar");
        }
    }

    #[test]
    fn render_is_deterministic_and_fast() {
        let mut total = 0.0;
        for (t, s, secs) in cached() {
            println!("{t:?}: rendered in {secs:.3} s");
            total += secs;
            let again = render_track_samples(*t);
            assert!(again == *s, "{t:?} not deterministic");
        }
        println!("all tracks: {total:.3} s");
        assert!(total < 20.0, "render too slow: {total}");
        let title = cached().iter().find(|c| c.0 == TrackId::Title).unwrap().2;
        assert!(title < 5.0, "title too slow: {title}");
    }

    #[test]
    fn every_sfx_renders_short_and_audible() {
        for sfx in Sfx::ALL {
            let s = render_sfx_samples(sfx);
            let secs = s.len() as f32 / 2.0 / SR;
            assert!(secs > 0.1 && secs < 2.0, "{sfx:?} {secs}s");
            assert!(s.iter().all(|x| x.is_finite()));
            let peak = s.iter().fold(0.0f32, |a, x| a.max(x.abs()));
            assert!(peak > 0.3 && peak <= 1.0, "{sfx:?} peak {peak}");
            assert!(rms(&s) > 0.01, "{sfx:?} too quiet");
            // Ends in silence (no click when the one-shot stops).
            assert!(s[s.len() - 2].abs() < 0.01);
            let w = parse_wav(&render_sfx(sfx)).unwrap();
            assert_eq!(w.channels, 2);
            assert_eq!(render_sfx_samples(sfx), s, "{sfx:?} nondeterministic");
        }
    }

    #[test]
    fn hit_perfect_is_brighter_than_good() {
        // Crude brightness: mean absolute first difference / rms.
        let bright = |s: &[f32]| {
            let d: f32 = s.windows(4).step_by(2).map(|w| (w[2] - w[0]).abs()).sum::<f32>() / (s.len() / 2) as f32;
            d / rms(s)
        };
        let p = bright(&render_sfx_samples(Sfx::HitPerfect));
        let g = bright(&render_sfx_samples(Sfx::HitGood));
        let m = bright(&render_sfx_samples(Sfx::Miss));
        assert!(p > g, "perfect {p} good {g}");
        assert!(g > m, "good {g} miss {m}");
    }

    #[test]
    fn every_voice_blip_is_short_audible_and_distinct() {
        for v in VoiceId::ALL {
            for variant in 0..8u8 {
                let s = render_voice_blip_samples(v, variant);
                let ms = s.len() as f32 / 2.0 / SR * 1000.0;
                assert!((40.0..=90.0).contains(&ms), "{v:?} {ms}ms");
                assert!(s.iter().all(|x| x.is_finite()));
                assert!(rms(&s) > 0.02, "{v:?}/{variant} silent");
                assert!(s[0].abs() < 0.05 && s[s.len() - 1].abs() < 0.05, "{v:?} clicks");
                let w = parse_wav(&render_voice_blip(v, variant)).unwrap();
                assert_eq!(w.channels, 2);
            }
            assert_ne!(render_voice_blip_samples(v, 0), render_voice_blip_samples(v, 1));
        }
        assert_ne!(
            render_voice_blip_samples(VoiceId::Companion, 0),
            render_voice_blip_samples(VoiceId::Alien, 0)
        );
    }

    /// Audition helper: `SYNTH_DUMP_DIR=/tmp/wavs cargo test -p audio_narrative dump_wavs`
    /// writes every track, SFX and blip as a .wav file. No-op otherwise.
    #[test]
    fn dump_wavs_for_listening() {
        let Ok(dir) = std::env::var("SYNTH_DUMP_DIR") else {
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (t, s, _) in cached() {
            std::fs::write(dir.join(format!("{}.wav", t.name())), wav_bytes(s, SAMPLE_RATE)).unwrap();
        }
        for sfx in Sfx::ALL {
            std::fs::write(dir.join(format!("sfx_{sfx:?}.wav")), render_sfx(sfx)).unwrap();
        }
        for v in VoiceId::ALL {
            for k in 0..6 {
                std::fs::write(dir.join(format!("blip_{v:?}_{k}.wav")), render_voice_blip(v, k)).unwrap();
            }
        }
    }

    #[test]
    fn rodio_decodes_our_wavs() {
        use bevy::audio::{AudioSource, Decodable, Source};
        let bytes = render_sfx(Sfx::UiConfirm);
        let frames = parse_wav(&bytes).unwrap().frames();
        let src = AudioSource { bytes: bytes.into() };
        let dec = src.decoder();
        assert_eq!(dec.channels().get(), 2);
        assert_eq!(dec.sample_rate().get(), SAMPLE_RATE);
        let count = dec.count();
        assert_eq!(count, frames * 2);
        let bytes = render_voice_blip(VoiceId::SourKid, 3);
        let dec = AudioSource { bytes: bytes.into() }.decoder();
        assert!(dec.count() > 0);
    }
}

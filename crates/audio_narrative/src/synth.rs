//! Stereo audio rendering for the game. The orchestra scores and renders
//! the music. This module provides the public audio API, WAV utilities,
//! one-shot sound effects and deterministic dialogue voices.
//!
//! Effects use a stereo mix with a mono reverb send. Each sound has a
//! fixed seed, a short release and a peak limit for clean playback.

pub mod air_score;
pub mod flight_sounds;
mod orchestra;

use crate::{Sfx, TrackId, VoiceId};
use std::f32::consts::PI;
use std::sync::OnceLock;

/// Shared output sample rate for music, effects and speech.
pub const SAMPLE_RATE: u32 = 32_000;
const SR: f32 = SAMPLE_RATE as f32;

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

// ---------------------------------------------------------------------------
// Instruments
// ---------------------------------------------------------------------------

/// Where a rendered note goes.
#[derive(Clone, Copy)]
struct Out {
    gain: f32,
    pan: f32,
    rev: f32,
}

impl Out {
    fn new(gain: f32) -> Self {
        Out {
            gain,
            pan: 0.0,
            rev: 0.0,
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
    /// The market's low string swell, under the same D as the crash cue.
    fn swell() -> Self {
        Tone {
            saws: 2,
            detune: 4.0,
            width: 0.46,
            sine: 0.74,
            sub: 0.0,
            tri: 0.0,
            noise: 0.05,
            cut: 380.0,
            cut_env: 650.0,
            f_att: 0.13,
            f_dec: 0.48,
            q: 0.72,
            vib: 2.7,
            vib_delay: 0.19,
            env: Adsr::new(0.095, 0.62, 0.35, 0.45),
        }
    }
}

/// Stereo mix, reverb send and reusable scratch space for one effect.
struct Engine {
    n: usize,
    ml: Vec<f32>,
    mr: Vec<f32>,
    rev: Vec<f32>,
    sl: Vec<f32>,
    sr: Vec<f32>,
    rng: Rng,
    tab: &'static [f32],
}

impl Engine {
    fn new(n: usize, seed: u64) -> Self {
        Self {
            n,
            ml: vec![0.0; n],
            mr: vec![0.0; n],
            rev: vec![0.0; n],
            sl: Vec::new(),
            sr: Vec::new(),
            rng: Rng::new(seed),
            tab: sine_table(),
        }
    }
    fn ms(ms: f32) -> usize {
        (ms * 0.001 * SR) as usize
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

    /// Mix the scratch buffers into the stereo output. `stereo == false` means the
    /// source is mono in `sl` and gets panned.
    fn place(&mut self, start: usize, out: Out, stereo: bool) {
        if start >= self.n {
            return;
        }
        let len = self.sl.len().min(self.n - start);
        let (gl, gr) = if stereo {
            (
                (1.0 - out.pan).min(1.0) * out.gain,
                (1.0 + out.pan).min(1.0) * out.gain,
            )
        } else {
            let (a, b) = pan_gains(out.pan);
            (a * out.gain, b * out.gain)
        };
        let rs = out.rev * out.gain;
        for i in 0..len {
            let j = start + i;
            let xl = self.sl[i];
            let xr = if stereo { self.sr[i] } else { xl };
            self.ml[j] += xl * gl;
            self.mr[j] += xr * gr;
            self.rev[j] += (xl + xr) * 0.5 * rs;
        }
    }

    /// Mix a pre-rendered mono one-shot.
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

    // Standalone reference for the Karplus-Strong tuning test.
    #[cfg(test)]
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
            let a = if (i as f32) < att {
                i as f32 / att
            } else {
                1.0
            };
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
            let a = if (i as f32) < att {
                i as f32 / att
            } else {
                1.0
            };
            let mut s = tsin(tab, ph) * amp * 1.4;
            if i < clen {
                s += hp.high(self.rng.bi()) * click * (1.0 - i as f32 / clen as f32);
            }
            *o = sat(s) * a;
            amp *= ac;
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
            let a = if (i as f32) < att {
                i as f32 / att
            } else {
                1.0
            };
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
            let a = if (i as f32) < att {
                i as f32 / att
            } else {
                1.0
            };
            *o = (tsin(tab, ph) + self.rng.bi() * 0.06 * penv) * amp * a;
            amp *= ac;
        }
        v
    }

    /// Band-passed noise sweeping from `f0` to `f1` with a rising (or
    /// falling) amplitude: risers, whooshes, wind.
    #[allow(clippy::too_many_arguments)]
    fn sweep(
        &mut self,
        start: usize,
        len: usize,
        f0: f32,
        f1: f32,
        a0: f32,
        a1: f32,
        q: f32,
        out: Out,
    ) {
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
        let x = if x.is_finite() {
            x.clamp(-1.0, 1.0)
        } else {
            0.0
        };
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
    let u16_at = |i: usize| -> Option<u16> {
        Some(u16::from_le_bytes(bytes.get(i..i + 2)?.try_into().ok()?))
    };
    let u32_at = |i: usize| -> Option<u32> {
        Some(u32::from_le_bytes(bytes.get(i..i + 4)?.try_into().ok()?))
    };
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
    orchestra::track(track)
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
    let mut e = Engine::new(n, 0xC0FFEE + sfx as u64 * 131);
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
                e.sweep(
                    st,
                    len,
                    fc,
                    fc * 0.6,
                    g,
                    0.0,
                    2.5,
                    Out::new(1.0).pan(pan).rev(0.15),
                );
                t += if k < 7 {
                    6.0 + e.rng.f() * 18.0
                } else {
                    25.0 + e.rng.f() * 60.0
                };
            }
            (0.85, (0.6, 0.12))
        }
        Sfx::HitPerfect => {
            let sparkle = e.render_metal(0.052, 5300.0, 0.28);
            e.bell(
                0,
                mtof(81.0),
                0.55,
                2.0,
                0.18,
                Out::new(0.6).pan(-0.1).rev(0.3),
            );
            e.bell(
                Engine::ms(35.0),
                mtof(88.0),
                0.5,
                2.0,
                0.11,
                Out::new(0.45).pan(0.15).rev(0.35),
            );
            e.place_sample(&sparkle, 0, Out::new(0.24));
            (0.61, (0.7, 0.2))
        }
        Sfx::HitGood => {
            let t = Tone {
                env: Adsr::new(0.002, 0.12, 0.0, 0.08),
                ..Tone::arp()
            };
            e.tone(
                0,
                Engine::ms(140.0),
                mtof(76.0),
                &t,
                Out::new(0.8).rev(0.25),
            );
            e.bell(0, mtof(76.0), 0.3, 2.0, 0.08, Out::new(0.3).rev(0.2));
            (0.51, (0.6, 0.15))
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
            // The shell breaks with a short crack. Two fragments of
            // candied glass fall away in opposite directions.
            let crack = e.render_metal(0.038, 3200., 0.81);
            let shell = e.render_tom(130.);
            e.place_sample(&crack, 0, Out::new(0.47).rev(0.18));
            e.place_sample(&shell, 0, Out::new(0.63));
            for (t, note, pan) in [(27., 81., -0.28), (86., 76., 0.27)] {
                e.bell(
                    Engine::ms(t),
                    mtof(note),
                    0.35,
                    2.73,
                    0.29,
                    Out::new(0.26).pan(pan).rev(0.29),
                );
            }
            (0.64, (0.66, 0.14))
        }
        Sfx::MarketSting => {
            // A low bow, then the clock's A and B-flat rubbing together.
            let swell = Tone::swell();
            for (key, pan) in [(38., -0.12), (45., 0.28), (53., -0.26)] {
                e.tone(
                    0,
                    Engine::ms(880.),
                    mtof(key),
                    &swell,
                    Out::new(0.25).pan(pan).rev(0.26),
                );
            }
            let strike = e.render_tom(mtof(38.));
            e.place_sample(&strike, 0, Out::new(0.77));
            for (at, key, gain) in [(5., 69., 0.49), (312., 70., 0.27), (646., 69., 0.23)] {
                e.bell(
                    Engine::ms(at),
                    mtof(key),
                    1.15,
                    2.014,
                    0.093,
                    Out::new(gain).pan(0.15).rev(0.37),
                );
            }
            (0.66, (0.8, 0.21))
        }
        Sfx::SugarWarning => {
            let beat = e.render_kick(0.35, 0.35, 0.0);
            e.place_sample(&beat, 0, Out::new(0.9));
            e.place_sample(&beat, Engine::ms(260.0), Out::new(0.6));
            e.bell(
                Engine::ms(10.0),
                mtof(81.0),
                0.7,
                1.0,
                0.3,
                Out::new(0.08).rev(0.3),
            );
            (0.85, (0.6, 0.1))
        }
        Sfx::UiConfirm => {
            e.bell(0, mtof(69.0), 0.18, 2.0, 0.08, Out::new(0.5).pan(-0.1));
            e.bell(
                Engine::ms(55.0),
                mtof(76.0),
                0.2,
                2.0,
                0.07,
                Out::new(0.5).pan(0.1),
            );
            (0.43, (0.5, 0.1))
        }
        Sfx::Shimmer => {
            // Three sympathetic strings behind the title's first phrase.
            // Keep A and E common to the short end card and the title.
            for (at, key, gain, pan) in [
                (0., 69., 0.55, -0.18),
                (119., 76., 0.34, 0.32),
                (356., 81., 0.26, -0.26),
                (802., 76., 0.14, 0.22),
            ] {
                e.bell(
                    Engine::ms(at),
                    mtof(key),
                    1.52,
                    3.76,
                    0.052,
                    Out::new(gain).pan(pan).rev(0.46),
                );
            }
            (0.46, (0.84, 0.30))
        }
    };
    let mut out = e.master_oneshot(rev.0, rev.1 * 6.0);
    normalize_peak(&mut out, peak);
    out
}

impl Engine {
    /// Mix reverb, then fade out the last 40 ms to avoid a click.
    fn master_oneshot(self, size: f32, wet: f32) -> Vec<f32> {
        let n = self.n;
        let (rl, rr) = reverb(&self.rev, size, 0.4, 0.01);
        let mut l = self.ml;
        let mut r = self.mr;
        for i in 0..n {
            l[i] += rl[i] * wet;
            r[i] += rr[i] * wet;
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
    let peak = s.iter().fold(
        0.0f32,
        |a, &x| if x.is_finite() { a.max(x.abs()) } else { a },
    );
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
const VOWELS: [(f32, f32); 5] = [
    (730.0, 1090.0),
    (530.0, 1840.0),
    (390.0, 2300.0),
    (570.0, 840.0),
    (440.0, 1020.0),
];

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
            let mut e = Engine::new(SR as usize, 1);
            e.pluck(0, freq, 1.0, 0.3, Out::new(1.0));
            let s = &e.ml[2000..14000];
            let ac = |lag: usize| -> f32 { (0..s.len() - lag).map(|i| s[i] * s[i + lag]).sum() };
            let expect = SR / freq;
            let lo = (expect * 0.8) as usize;
            let hi = (expect * 1.2) as usize + 1;
            let best = (lo..=hi)
                .max_by(|&a, &b| ac(a).partial_cmp(&ac(b)).unwrap())
                .unwrap();
            // Parabolic interpolation around the peak.
            let (y0, y1, y2) = (ac(best - 1), ac(best), ac(best + 1));
            let off = 0.5 * (y0 - y2) / (y0 - 2.0 * y1 + y2);
            let period = best as f32 + off;
            let f = SR / period;
            let cents = 1200.0 * (f / freq).log2();
            assert!(
                cents.abs() < 12.0,
                "pluck {freq} Hz came out at {f} Hz ({cents} cents)"
            );
        }
    }

    #[test]
    fn wav_roundtrip() {
        let s: Vec<f32> = (0..200).map(|i| ((i as f32) * 0.1).sin() * 0.5).collect();
        let b = wav_bytes(&s, SAMPLE_RATE);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(&b[8..12], b"WAVE");
        assert_eq!(
            u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize,
            b.len() - 8
        );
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
                let mut diffs: Vec<f32> = (1..frames)
                    .map(|i| (s[i * 2 + ch] - s[(i - 1) * 2 + ch]).abs())
                    .collect();
                let seam = (s[ch] - s[(frames - 1) * 2 + ch]).abs();
                diffs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                let p999 = diffs[(diffs.len() as f64 * 0.999) as usize];
                println!("{t:?} ch{ch}: seam jump {seam:.4}, p99.9 {p999:.4}");
                assert!(
                    seam <= p999 + 0.02,
                    "{t:?} seam jump {seam} vs p99.9 {p999}"
                );
            }
            // The level right before and right after the seam is similar
            // so crossing the loop boundary has no abrupt level change.
            let w = SAMPLE_RATE as usize / 4;
            let end = rms(&s[(frames - w) * 2..]);
            let start = rms(&s[..w * 2]);
            println!("{t:?}: rms end {end:.3} start {start:.3}");
            assert!(
                start > end * 0.25 && start < end * 4.0 + 0.05,
                "{t:?} {start} vs {end}"
            );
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
            let d: f32 = s
                .windows(4)
                .step_by(2)
                .map(|w| (w[2] - w[0]).abs())
                .sum::<f32>()
                / (s.len() / 2) as f32;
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
                assert!(
                    s[0].abs() < 0.05 && s[s.len() - 1].abs() < 0.05,
                    "{v:?} clicks"
                );
                let w = parse_wav(&render_voice_blip(v, variant)).unwrap();
                assert_eq!(w.channels, 2);
            }
            assert_ne!(
                render_voice_blip_samples(v, 0),
                render_voice_blip_samples(v, 1)
            );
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
            std::fs::write(
                dir.join(format!("{}.wav", t.name())),
                wav_bytes(s, SAMPLE_RATE),
            )
            .unwrap();
        }
        for sfx in Sfx::ALL {
            std::fs::write(dir.join(format!("sfx_{sfx:?}.wav")), render_sfx(sfx)).unwrap();
        }
        for v in VoiceId::ALL {
            for k in 0..6 {
                std::fs::write(
                    dir.join(format!("blip_{v:?}_{k}.wav")),
                    render_voice_blip(v, k),
                )
                .unwrap();
            }
        }
    }

    #[test]
    fn rodio_decodes_our_wavs() {
        use bevy::audio::{AudioSource, Decodable, Source};
        let bytes = render_sfx(Sfx::UiConfirm);
        let frames = parse_wav(&bytes).unwrap().frames();
        let src = AudioSource {
            bytes: bytes.into(),
        };
        let dec = src.decoder();
        assert_eq!(dec.channels().get(), 2);
        assert_eq!(dec.sample_rate().get(), SAMPLE_RATE);
        let count = dec.count();
        assert_eq!(count, frames * 2);
        let bytes = render_voice_blip(VoiceId::SourKid, 3);
        let dec = AudioSource {
            bytes: bytes.into(),
        }
        .decoder();
        assert!(dec.count() > 0);
    }
}

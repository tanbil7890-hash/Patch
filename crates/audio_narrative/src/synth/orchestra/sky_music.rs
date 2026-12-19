//! Updraft • 16 bars in 4/4 at 100 BPM. All four parts share one downbeat.
use super::{Score, Voice::*};

// Bass and its answering note, sustained inner voices, mallet arpeggio.
// The A natural above the E-flat pedal opens out into a softer A-flat.
// C9 briefly changes the light before the last four bars return home.
type Voicing = ([i32; 2], [i32; 3], [i32; 5]);
#[rustfmt::skip]
const FORM: [Voicing; 16] = [
    ([39,46], [51,58,62], [58,62,67,69,74]), // Ebmaj7(#11)
    ([39,48], [53,57,60], [57,60,65,67,72]), // F/Eb
    ([38,43], [53,55,58], [58,62,65,67,74]), // Gm7/D
    ([36,43], [51,55,58], [60,63,67,70,74]), // Cm9

    ([38,46], [53,58,60], [57,62,65,70,72]), // Bbmaj9/D
    ([45,48], [53,57,62], [57,60,65,69,74]), // F6/A
    ([44,51], [51,56,60], [60,63,67,70,74]), // Abmaj9(#11)
    ([46,41], [53,56,60], [58,60,65,68,72]), // Bb9sus

    ([43,46], [51,58,62], [58,62,65,67,75]), // Ebmaj9/G
    ([45,41], [51,57,60], [60,63,65,69,79]), // F9/A
    ([46,53], [50,57,60], [58,62,65,69,74]), // Bbmaj9
    ([48,43], [52,58,62], [58,62,64,67,76]), // C9

    ([41,48], [51,56,60], [56,60,63,67,72]), // Fm9
    ([46,44], [51,55,60], [58,60,63,68,75]), // Abmaj7/Bb
    ([39,46], [51,55,60], [58,60,65,67,75]), // Eb6/9
    ([46,41], [50,55,60], [58,62,65,67,72]), // Bb6/9
];

// Sixteenth-note onset, length in sixteenths, MIDI pitch. A broad reed
// call, a lower horn answer, then a longer climb above the opening call.
type Line = &'static [(u8, u8, i32)];
#[rustfmt::skip]
const FLIGHT: [Line; 16] = [
    &[(0,5,67),(6,3,74),(9,1,72),(10,3,69),(14,2,70)],
    &[(0,3,69),(3,7,72),(12,2,65),(14,2,67)],
    &[(0,2,65),(2,4,70),(7,2,67),(9,6,74)],
    &[(0,6,75),(6,2,74),(8,3,70)],

    &[(2,4,53),(6,3,60),(10,2,58),(12,4,57)],
    &[(0,6,53),(8,3,57),(11,2,60),(14,2,62)],
    &[(0,3,63),(3,5,67),(9,3,62),(12,2,60),(14,2,58)],
    &[(0,3,56),(4,2,55),(6,5,53)],

    &[(0,4,67),(5,3,74),(8,2,72),(10,6,77)],
    &[(0,2,75),(2,3,72),(6,2,69),(8,4,75),(13,3,79)],
    &[(0,7,77),(7,1,74),(8,3,72),(12,2,69),(14,2,70)],
    &[(0,3,72),(3,3,74),(6,5,76),(12,3,79)],

    &[(0,2,77),(2,7,80),(10,3,75),(13,2,72)],
    &[(0,4,75),(5,3,79),(8,5,77),(14,2,72)],
    &[(0,8,75),(9,2,72),(11,4,70)],
    &[(0,4,67),(4,6,65)],
];

// Long contrary motion above the first phrase, then a horn line underneath
// the high reed. Lifts out before the pickup so the loop can breathe.
#[rustfmt::skip]
const BANK: [Line; 16] = [
    &[(2,8,77),(10,6,79)],
    &[(0,9,84),(10,5,81)],
    &[(0,5,82),(6,3,81),(9,6,77)],
    &[(0,7,79),(7,4,75),(11,4,74)],

    &[(0,8,72),(9,6,77)],
    &[(0,5,74),(6,4,72),(10,5,69)],
    &[(2,5,70),(7,4,75),(12,4,79)],
    &[(0,6,80),(6,5,77)],

    &[(0,5,63),(6,6,58),(12,4,62)],
    &[(0,7,60),(8,6,65)],
    &[(0,4,62),(4,5,65),(10,6,69)],
    &[(0,8,67),(9,3,64),(12,4,62)],

    &[(0,6,60),(6,5,65),(12,4,68)],
    &[(0,5,67),(5,6,63),(12,4,60)],
    &[(0,9,79),(10,5,77)],
    &[(0,6,74),(7,4,72)],
];

fn beat(bar: usize, tick: u8) -> f32 {
    bar as f32 * 4.0 + tick as f32 * 0.25
}

pub(super) fn flight(s: &mut Score) {
    // Bow swells follow the phrases, leaving the end of each reply open.
    let swell = [
        0.80, 0.70, 0.84, 0.66, 0.64, 0.75, 0.91, 0.60, 0.88, 0.93, 0.84, 0.98, 1.0, 0.95, 0.78,
        0.57,
    ];
    for (bar, &(bass, chord, run)) in FORM.iter().enumerate() {
        let t = beat(bar, 0);
        let breath = bar % 4 == 3;
        let weight = swell[bar];
        for &(start, length, midi) in FLIGHT[bar] {
            let horn = (4..8).contains(&bar);
            let voice = if horn { Brass } else { Reed };
            let accent = if length >= 5 {
                1.0
            } else if length <= 2 {
                0.75
            } else {
                0.90
            };
            s.note(
                voice,
                beat(bar, start),
                length as f32 * 0.245,
                midi,
                accent * (0.62 + weight * 0.34),
                if horn { -0.12 } else { 0.09 },
            );
        }
        for (j, n) in chord.into_iter().enumerate() {
            let delay = 0.04 * j as f32;
            let len = if breath { 2.67 } else { 3.86 };
            s.note(
                Strings,
                t + delay,
                len - delay,
                n,
                0.29 * weight,
                [-0.57, 0.37, 0.64][j],
            );
        }
        s.note(
            Bass,
            t,
            if breath { 1.86 } else { 2.31 },
            bass[0],
            0.49 * weight,
            0.,
        );
        let answer = [2.50, 2.75, 2.50, 2.25][bar % 4];
        s.note(
            Bass,
            t + answer,
            if breath { 0.46 } else { 0.83 },
            bass[1],
            0.34 * weight,
            0.,
        );
        s.note(Felt, t + 0.03, 1.58, run[0], 0.38 * weight, -0.32);
        s.note(Felt, t + 0.10, 1.43, run[2], 0.30 * weight, 0.24);

        // Alternating pizzicato offbeats, with more space under the horn.
        let strokes: &[u8] = match bar {
            3 | 7 | 15 => &[3, 6],
            4 | 5 => &[1, 7, 12],
            9 | 11 | 12 => &[0, 3, 6, 10, 13],
            _ => &[3, 6, 11, 14],
        };
        for (i, &slot) in strokes.iter().enumerate() {
            let pitch = chord[[1, 0, 2, 1, 0][i]] + if i % 2 == 0 { 12 } else { 0 };
            s.note(
                Pluck,
                beat(bar, slot),
                0.31,
                pitch,
                0.34 * weight,
                if i % 2 == 0 { 0.44 } else { -0.44 },
            );
        }
        if matches!(bar, 0 | 2 | 6 | 8 | 10 | 12 | 14) {
            s.note(Tom, t, 0.78, bass[0] + 12, 0.65, 0.05);
        }
    }
    // Little glints in the gaps are different at every cadence.
    for (bar, notes) in [
        (3, [79, 77, 74, 72]),
        (7, [75, 77, 80, 74]),
        (11, [72, 76, 79, 82]),
        (15, [70, 74, 77, 69]),
    ] {
        for (i, n) in notes.into_iter().enumerate() {
            s.note(
                Celesta,
                beat(bar, [10, 12, 13, 14][i]),
                [0.73, 0.50, 0.47, 0.45][i],
                n,
                [0.31, 0.45, 0.34, 0.39][i],
                0.48 - i as f32 * 0.23,
            );
        }
    }
    s.note(Cymbal, 32., 1.8, 0, 0.58, -0.29);
    s.note(Cymbal, 48., 2.1, 0, 0.74, 0.31);
}

// Each digit selects a mallet pitch from the bar's voicing. Dots are rests.
// The pattern climbs through the bridge, then reverses above the last pedal.
const RUSH: [&[u8; 16]; 16] = [
    b"0.12.31.2.04.21.",
    b"0.21.32.1.24.31.",
    b"1.02.34.3.21.02.",
    b"2.31.20.1.2...1.",
    b".01.2.31.2.01.3.",
    b".12.3.42.3.12.0.",
    b"0.12.34.1.23.42.",
    b"3.21.02.1...0.1.",
    b"0.12.31.2.34.12.",
    b"0.12.43.1.20.32.",
    b"1.23.42.3.12.31.",
    b"0.12.34.123.2.3.",
    b"4.32.10.2.13.21.",
    b"3.42.10.1.32.01.",
    b"2.31.20.1.24.32.",
    b"3.21.02.1.0...1.",
];

pub(super) fn layer(s: &mut Score, part: usize) {
    for (bar, &(bass, chord, run)) in FORM.iter().enumerate() {
        match part {
            0 => {
                for (i, &step) in RUSH[bar].iter().enumerate() {
                    if step == b'.' {
                        continue;
                    }
                    let index = (step - b'0') as usize;
                    let t = beat(bar, i as u8);
                    let accent = matches!(i, 0 | 3 | 6 | 10 | 13);
                    let pan = [-0.44, 0.32, -0.20, 0.48, 0.16][index];
                    s.note(
                        Marimba,
                        t,
                        0.21,
                        run[index],
                        if accent { 0.52 } else { 0.34 },
                        pan,
                    );
                    if index == 4 {
                        s.note(Celesta, t, 0.42, run[index] + 12, 0.20, -pan);
                    }
                }
            }
            1 => {
                for &(start, len, n) in BANK[bar] {
                    let horn = (8..14).contains(&bar);
                    let voice = if horn { Brass } else { Strings };
                    let gain = if len >= 6 { 0.78 } else { 0.60 };
                    s.note(
                        voice,
                        beat(bar, start),
                        len as f32 * 0.247,
                        n,
                        gain,
                        if horn { -0.33 } else { 0.27 },
                    );
                }
            }
            2 => {
                // A low 3+3+2 chase trades with displaced snare answers.
                let hits: &[u8] = match bar {
                    0 | 2 | 8 | 10 => &[0, 6, 12],
                    1 | 5 | 9 => &[0, 3, 8, 14],
                    3 | 7 | 15 => &[0, 6],
                    4 | 6 => &[0, 5, 10],
                    11 | 13 => &[0, 3, 6, 10, 13],
                    _ => &[0, 6, 9, 12],
                };
                for (i, &slot) in hits.iter().enumerate() {
                    let t = beat(bar, slot);
                    let strong = i == 0 || slot == 8;
                    s.note(
                        if strong { Kick } else { Tom },
                        t,
                        0.39,
                        bass[i % 2] + 12,
                        if strong { 0.94 } else { 0.78 },
                        if strong { 0. } else { 0.24 },
                    );
                    s.note(Pluck, t, 0.28, chord[(i + bar) % 3], 0.49, -0.31);
                }
                let snare: &[u8] = match bar {
                    3 | 7 => &[8, 11, 13, 14],
                    11 => &[4, 8, 12, 14, 15],
                    15 => &[4, 7, 10],
                    _ if bar % 2 == 0 => &[4, 11],
                    _ => &[5, 12],
                };
                for &slot in snare {
                    s.note(
                        Snare,
                        beat(bar, slot),
                        0.22,
                        0,
                        if slot % 4 == 0 { 0.86 } else { 0.61 },
                        -0.22,
                    );
                }
                for slot in [2, 6, 10, 14] {
                    if bar % 4 != 3 || slot < 10 {
                        s.note(Tick, beat(bar, slot), 0.14, 0, 0.61, 0.37);
                    }
                }
                if matches!(bar, 4 | 8 | 12) {
                    s.note(Cymbal, beat(bar, 0), 1.15, 0, 0.65, -0.20);
                }
            }
            _ => return,
        }
    }
}

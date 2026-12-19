//! Two through-composed encounters. The rhythm section and lead each have a
//! part, so punctuation, rests and the length of the last note are explicit.
use super::{Score, Voice::*};

// Tuples hold the onset within this bar, length in subdivisions and MIDI key.
type Phrase = &'static [(u8, u8, u8)];

// E-flat minor, 128 bpm. One subdivision is a triplet eighth. The first
// four keys walk the bass, the next three are the piano's upper structure.
#[rustfmt::skip]
const STOMP: [([i32; 4], [i32; 3], Phrase); 32] = [
    // Horn head. The raised sixth is answered by the flat sixth in bar 3.
    ([39,46,48,43], [58,60,66], &[(0,2,63),(2,1,68),(3,3,72),(6,2,70),(8,3,65)]), // Ebm6
    ([44,48,51,45], [58,60,66], &[(2,1,66),(3,2,68),(5,1,60),(6,4,63)]), // Ab9
    ([42,46,49,42], [58,61,65], &[(0,2,66),(2,1,68),(3,1,71),(5,2,70),(8,1,68),(9,2,65)]), // Gbmaj9
    ([41,44,47,35], [59,63,68], &[(0,4,63),(5,1,65),(6,2,68),(8,1,71),(9,1,75),(11,1,74)]), // Fm7b5
    ([34,41,38,40], [56,59,62], &[(0,5,77),(6,1,74),(8,1,71),(9,2,68)]), // Bb7b9
    ([39,42,46,45], [58,61,65], &[(0,2,66),(2,1,65),(3,1,63),(5,3,70),(9,1,66),(11,1,65)]), // Ebm9
    ([44,51,47,38], [59,63,66], &[(0,3,63),(5,1,59),(6,4,66),(11,1,68)]), // Abm7
    ([37,41,44,43], [59,63,65], &[(0,2,70),(2,1,71),(3,2,68),(6,1,65),(7,1,66),(8,1,68),(9,2,71)]), // Db13

    // Reed answer in the relative major. Leave space for the brass jabs.
    ([42,49,46,42], [58,63,68], &[(0,4,70),(5,1,68),(6,2,66),(8,1,65),(9,2,66)]), // Gb6/9
    ([43,46,49,43], [58,61,64], &[(2,1,67),(3,1,70),(5,1,73),(6,3,76)]), // Gdim7
    ([44,39,47,42], [59,63,66], &[(0,2,75),(2,1,71),(3,3,68),(6,2,70),(8,1,71),(9,2,66)]), // Abm9
    ([37,44,41,43], [59,63,65], &[(0,1,65),(2,1,68),(3,4,75),(8,1,73),(9,1,71),(11,1,68)]), // Db9
    ([42,46,49,48], [58,61,65], &[(0,5,70),(6,1,73),(7,1,75),(8,1,77),(9,3,78)]), // Gbmaj7
    ([47,42,39,40], [59,63,68], &[(0,2,75),(2,1,71),(3,1,68),(5,2,66),(9,2,63)]), // Cb6
    ([41,47,44,35], [56,59,63], &[(2,1,65),(3,2,68),(5,1,71),(6,1,75),(8,1,73),(9,2,71)]), // Fm7b5
    ([34,38,41,38], [56,59,62], &[(0,1,70),(2,1,68),(3,2,65),(5,1,62),(6,1,59)]), // Bb7b9

    // Stop time, then the bass runs up to a minor dominant.
    ([39,46,42,39], [58,60,66], &[(0,1,63),(3,2,70),(5,1,69),(6,2,70),(8,1,72),(9,2,66)]),
    ([40,47,44,40], [56,59,62], &[(0,1,64),(3,2,71),(5,1,70),(6,3,71)]),
    ([39,46,42,39], [58,61,66], &[(0,1,63),(2,1,65),(3,1,66),(5,1,68),(6,1,69),(7,1,70),(8,1,73),(9,2,75)]),
    ([34,41,38,35], [56,59,62], &[(0,2,74),(5,1,71),(6,2,68),(11,1,65)]),
    ([36,42,46,40], [58,63,66], &[(0,4,66),(5,1,70),(6,2,75),(8,1,73),(9,2,72)]),
    ([41,45,48,47], [57,63,66], &[(0,2,69),(2,1,72),(3,2,78),(6,1,77),(8,1,75),(9,2,72)]),
    ([46,41,37,36], [56,61,65], &[(0,1,73),(2,1,72),(3,2,70),(5,1,65),(6,4,68)]),
    ([34,41,44,38], [56,62,66], &[(0,3,66),(3,1,65),(5,1,62),(6,2,58),(9,1,59),(10,1,60),(11,1,62)]),

    // Shout chorus. Squeeze the call into two beats and turn its tail up.
    ([39,46,48,43], [58,60,66], &[(0,1,63),(1,1,68),(2,1,72),(3,2,70),(5,1,65),(6,3,75),(11,1,73)]),
    ([44,48,51,43], [58,60,66], &[(0,3,72),(5,1,68),(6,1,66),(8,1,63),(9,2,60)]),
    ([42,46,49,48], [58,61,65], &[(0,2,61),(2,1,65),(3,2,66),(6,1,70),(7,1,73),(8,1,75),(9,2,77)]),
    ([47,42,39,40], [59,63,68], &[(0,5,78),(6,2,75),(8,1,71),(9,1,68),(11,1,66)]),
    ([41,44,47,45], [59,63,68], &[(0,1,65),(2,1,68),(3,2,71),(5,1,75),(6,3,77),(11,1,75)]),
    ([46,41,38,40], [56,59,62], &[(0,2,74),(2,1,71),(3,1,68),(5,1,65),(6,2,62),(8,1,65),(9,2,68)]),
    ([39,46,42,40], [58,60,66], &[(0,2,63),(2,1,68),(3,2,72),(5,1,70),(6,1,75)]),
    ([34,41,38,38], [56,59,62], &[(0,1,74),(3,1,71),(6,1,68),(8,1,65),(9,1,59),(11,1,62)]),
];

// Push the piano off the beat. Last entry is a two-hit break, with the
// last line reserved for bars where only beat one has accompaniment.
const COMP: [&[u8]; 6] = [&[0, 5, 9], &[2, 6, 11], &[0, 8], &[3, 5, 9], &[0, 6], &[0]];
const RHYTHM: [usize; 32] = [
    0, 1, 3, 2, 0, 1, 2, 3, 2, 1, 0, 3, 1, 3, 2, 4, 5, 5, 5, 4, 2, 3, 1, 4, 0, 3, 1, 2, 0, 3, 4, 4,
];

pub(super) fn battle(s: &mut Score) {
    for (bar, &(walk, chord, melody)) in STOMP.iter().enumerate() {
        let down = bar as f32 * 4.0;
        let at = |tick: u8| down + f32::from(tick) / 3.0;
        let lift = match bar {
            8..=11 => 0.85,
            16..=19 => 0.76,
            24.. => 1.09,
            _ => 1.0,
        };
        let stop = RHYTHM[bar] >= 4;
        let fill = matches!(bar, 7 | 15 | 19 | 23 | 30 | 31);
        for (beat, &key) in walk.iter().enumerate() {
            if stop && !COMP[RHYTHM[bar]].contains(&(beat as u8 * 3)) {
                continue;
            }
            let t = down + beat as f32;
            let strong = beat % 2 == 0;
            s.note(
                Bass,
                t,
                if stop { 0.35 } else { 0.81 },
                key,
                if strong { 0.57 } else { 0.47 },
                -0.04,
            );
            if strong || bar >= 24 {
                s.note(Kick, t, 0.38, 0, if strong { 0.9 } else { 0.48 }, 0.0);
            }
            if !strong && !(fill && beat == 3) {
                s.note(Snare, t, 0.28, 0, 0.77 * lift, 0.11);
            }
            if !stop {
                s.note(Tick, t, 0.14, 0, 0.48 * lift, -0.32);
                if !strong && !(fill && beat == 3) {
                    s.note(Tick, t + 2.0 / 3.0, 0.13, 0, 0.33 * lift, -0.32);
                }
            }
        }
        if matches!(bar, 0 | 8 | 16 | 20 | 24 | 30) {
            s.note(Cymbal, down, 1.45, 0, 0.63 * lift, -0.18);
        }
        if fill {
            let start = if bar == 15 || bar == 30 { 8 } else { 9 };
            for tick in start..12 {
                let n = i32::from(tick) - 8;
                s.note(
                    if tick <= 9 { Snare } else { Tom },
                    at(tick),
                    0.29,
                    54 - 4 * n,
                    0.56 + 0.11 * n as f32,
                    -0.15 + 0.12 * n as f32,
                );
            }
        }
        for &tick in COMP[RHYTHM[bar]] {
            for (i, &key) in chord.iter().enumerate() {
                let timbre = if stop {
                    Pluck
                } else if (8..16).contains(&bar) && i == 2 {
                    Marimba
                } else {
                    Felt
                };
                s.note(
                    timbre,
                    at(tick),
                    if tick == 11 { 0.25 } else { 0.43 },
                    key,
                    if tick == 0 { 0.31 } else { 0.23 },
                    -0.46 + i as f32 * 0.24,
                );
            }
        }
        for &(tick, length, key) in melody {
            let note = i32::from(key);
            let accent = if tick % 3 == 0 { 1.0 } else { 0.82 };
            let len = f32::from(length) / 3.0 - if length == 1 { 0.07 } else { 0.11 };
            let solo = match bar {
                8..=15 | 20 | 22 | 26 | 28 => Reed,
                16..=18 if tick > 0 => Marimba,
                _ => Brass,
            };
            s.note(solo, at(tick), len, note, 0.87 * accent * lift, 0.08);
            if bar >= 24 && tick % 3 == 0 && note >= 68 {
                s.note(Pluck, at(tick), 0.24, note - 12, 0.39, -0.28);
            }
        }
        // The other side of the pit answers the soloist's held notes.
        let jabs: &[u8] = match bar {
            1 | 9 | 22 => &[9, 11],
            4 | 12 | 20 | 27 => &[2, 3],
            10 | 17 => &[9],
            13 | 25 => &[3, 5],
            _ => &[],
        };
        for &tick in jabs {
            let answer = if (8..16).contains(&bar) { Brass } else { Pluck };
            s.note(answer, at(tick), 0.23, chord[0], 0.44, -0.33);
            s.note(Marimba, at(tick), 0.23, chord[2], 0.39, 0.42);
        }
    }
}

// C-sharp minor, 140 bpm, sixteenth-note subdivisions. Two descents through
// the same bass line with different upper parts. The first five notes turn
// the title tune upside down. Each hand-off resets the three-eighth-note grouping.
#[rustfmt::skip]
const TUMBLE: [(i32, [i32; 4], Phrase); 16] = [
    // Bass, piano from low to high, solo.
    (37, [52,56,61,64], &[(0,3,73),(3,2,68),(6,3,64),(10,1,66),(12,3,71)]), // C#m
    (36, [52,56,60,64], &[(0,4,72),(5,1,71),(6,2,68),(9,2,64),(12,2,63),(14,2,64)]), // C#m(maj7)
    (35, [52,56,59,61], &[(0,2,68),(2,1,71),(3,2,73),(6,4,76),(11,1,75),(12,3,71)]), // C#m7
    (34, [52,54,58,61], &[(0,3,70),(3,2,66),(6,1,64),(7,1,66),(8,1,68),(9,1,70),(10,2,73),(12,2,76),(14,2,78)]), // F#7
    (33, [52,56,61,64], &[(0,5,80),(6,2,76),(9,2,73),(12,1,69),(14,1,68),(15,1,66)]), // Amaj7
    (32, [51,56,59,63], &[(0,2,63),(3,2,68),(6,3,71),(10,2,75),(12,2,78),(14,1,75)]), // G#m
    (42, [54,57,61,64], &[(0,2,76),(3,2,73),(6,2,69),(9,2,66),(12,1,64),(13,1,61),(14,1,57),(15,1,54)]), // F#m7
    (44, [51,54,57,60], &[(0,3,60),(4,1,63),(5,1,66),(6,2,69)]), // G#7b9, break
    // Repeat the descent over a displaced little waltz in the right hand.
    (37, [51,56,61,64], &[(0,5,64),(6,2,63),(8,2,61),(11,1,64),(12,3,68)]), // C#m(add9)
    (36, [51,54,60,63], &[(0,2,69),(3,1,68),(4,1,66),(5,1,63),(6,4,60),(12,2,63),(14,2,66)]), // B#dim
    (35, [51,56,59,64], &[(0,2,68),(3,2,63),(6,2,59),(8,1,61),(10,3,66),(14,1,68),(15,1,71)]), // Emaj7/B
    (34, [49,52,58,61], &[(0,3,73),(4,1,70),(6,2,66),(8,1,64),(9,2,61),(12,1,66),(13,1,70),(14,1,73),(15,1,76)]), // F#7/A#
    (33, [52,57,60,64], &[(0,3,81),(3,1,80),(4,1,76),(6,3,72),(9,2,69),(12,2,72),(14,2,76)]), // Am
    (32, [52,56,61,64], &[(0,2,80),(2,1,76),(3,2,73),(6,2,68),(8,1,64),(9,2,61),(12,3,64)]), // C#m/G#
    (42, [51,54,57,61], &[(0,1,63),(1,1,66),(2,1,69),(3,2,73),(6,1,75),(7,1,78),(8,1,81),(9,2,78),(12,2,75),(14,2,73)]), // D#m7b5/F#
    (44, [51,54,57,60], &[(0,3,72),(3,2,69),(6,3,66),(10,1,63),(12,1,60),(13,1,63),(14,1,68),(15,1,72)]), // G#7b9
];

pub(super) fn crash(s: &mut Score) {
    for (bar, &(bass, chord, melody)) in TUMBLE.iter().enumerate() {
        let down = bar as f32 * 4.0;
        let at = |tick: u8| down + f32::from(tick) * 0.25;
        let lift = match bar {
            0..=3 => 0.83 + 0.04 * bar as f32,
            8..=11 => 0.64 + 0.09 * (bar - 8) as f32,
            12..=15 => 1.08,
            _ => 1.0,
        };
        let break_bar = bar == 7;
        let quiet = bar == 8 || bar == 9;
        let bass_len = if break_bar { 1.7 } else { 3.72 };
        s.note(Bass, down, bass_len, bass, 0.54 * lift, -0.04);
        // Sustained inner voices make the chromatic descent audible even
        // when the flickering piano crosses the melody.
        for (i, &key) in chord[..3].iter().enumerate() {
            s.note(
                Strings,
                down,
                bass_len,
                key,
                0.27 * lift,
                -0.42 + 0.4 * i as f32,
            );
        }
        let pattern = match bar {
            3 | 6 | 13 | 15 => [3, 2, 1, 2, 1, 0, 1, 0],
            4 | 5 | 12 | 14 => [0, 2, 3, 1, 2, 3, 2, 1],
            8..=11 => [1, 0, 1, 3, 1, 2, 3, 2],
            _ => [0, 1, 2, 3, 2, 1, 2, 3],
        };
        for (i, &key) in pattern.iter().enumerate() {
            let tick = i as u8 * 2;
            if break_bar && tick >= 8 {
                break;
            }
            let accent = if (8..=11).contains(&bar) {
                matches!(i, 1 | 4 | 7)
            } else {
                i % 3 == 0
            };
            let roll = chord[key];
            s.note(
                Felt,
                at(tick),
                0.43,
                roll,
                if accent { 0.52 } else { 0.32 },
                -0.28,
            );
            if accent {
                let color = if quiet || bar == 4 || bar >= 12 {
                    Celesta
                } else {
                    Pluck
                };
                s.note(color, at(tick), 0.38, roll + 12, 0.35 * lift, 0.43);
                if !quiet {
                    s.note(
                        Tom,
                        at(tick),
                        0.43,
                        if i == 0 { bass } else { chord[0] },
                        0.64 * lift,
                        -0.12,
                    );
                }
            }
        }
        for &(tick, length, note) in melody {
            let lead = match bar {
                0..=2 | 5 | 7 | 13 | 15 => Brass,
                8 => Felt,
                _ => Reed,
            };
            let gain = if length == 1 { 0.77 } else { 0.94 };
            s.note(
                lead,
                at(tick),
                f32::from(length) * 0.225,
                i32::from(note),
                gain * lift,
                0.11,
            );
        }
        if !quiet {
            s.note(Kick, down, 0.45, 0, 0.88 * lift, 0.0);
            if !break_bar {
                s.note(Kick, down + 2.0, 0.38, 0, 0.53 * lift, 0.0);
                if bar % 4 >= 2 || bar >= 12 {
                    s.note(Snare, down + 3.0, 0.3, 0, 0.56 * lift, 0.17);
                }
            }
        }
        if matches!(bar, 0 | 4 | 7 | 12 | 15) {
            s.note(Cymbal, down, 1.3, 0, 0.68 * lift, -0.24);
        }
        if matches!(bar, 3 | 11 | 14 | 15) {
            for tick in 13..16 {
                let step = f32::from(tick - 13);
                s.note(Snare, at(tick), 0.2, 0, 0.4 + step * 0.15, 0.18);
            }
        }
    }
}

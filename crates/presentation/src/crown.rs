//! Home's crown: the consecration roundel at the head of the arch. A tap on it turns the page's
//! look over, Nave to Apse or Apse to Nave, and the change plays as dusk or dawn in the arch. It is
//! never announced: the menu's Theme row stays the way to choose, and the crown only answers the
//! reader who finds it. Every front reads the rule and the play's timetable here; app.js mirrors
//! both.

/// The menu's Theme row: Default follows the device; Nave is light and Apse dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeChoice {
    Default,
    Nave,
    Apse,
}

impl ThemeChoice {
    /// Whether the page is dark under this choice on a device that is (or is not) dark.
    pub fn dark(self, device_dark: bool) -> bool {
        match self {
            ThemeChoice::Default => device_dark,
            ThemeChoice::Nave => false,
            ThemeChoice::Apse => true,
        }
    }
}

/// What a tap on the crown leaves behind: the choice to save, and the choice it turned away from,
/// which the front keeps in memory (never saves) for the tap back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CrownTap {
    pub choice: ThemeChoice,
    pub restore: Option<ThemeChoice>,
}

/// The choice after a tap on the crown. The look always turns over. A look that matches the
/// device's is saved as Default, so a reader who wanders back to the device's look is following
/// the device again rather than pinned to it. The tap back undoes the tap exactly: `restore`, the
/// choice the last tap turned away from, comes back when the new tap lands on its look, so a
/// reader who had chosen Apse on a dark device and taps twice still has Apse, not Default.
pub fn after_crown_tap(choice: ThemeChoice, device_dark: bool, restore: Option<ThemeChoice>) -> CrownTap {
    let dark = !choice.dark(device_dark);
    if let Some(back) = restore.filter(|r| r.dark(device_dark) == dark) {
        return CrownTap { choice: back, restore: None };
    }
    let next = match (dark == device_dark, dark) {
        (true, _) => ThemeChoice::Default,
        (false, true) => ThemeChoice::Apse,
        (false, false) => ThemeChoice::Nave,
    };
    CrownTap { choice: next, restore: Some(choice) }
}

/// A stretch of the play: when it begins, in ms from the tap, and how long it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span {
    pub at: u32,
    pub len: u32,
}

/// A cubic-bezier ease, as CSS writes it: (x1, y1, x2, y2).
pub type Ease = [f32; 4];

/// A pigment, as red, green and blue.
pub type Rgb = [u8; 3];

/// One direction of the crown's play: the timetable of a dusk or a dawn, in ms from the tap. The
/// cross answers the tap at once; the sky changes in the head of the arch, behind a front that
/// crosses it; and while the front is still crossing, the page begins to take the new light,
/// spreading out of the arch from under the frieze. The page is not crossed with its other look
/// straight (cream and navy meet in grey): a veil of the hour's colour is multiplied over the
/// turning wall, so dusk dims the plaster toward the night's own slate until it is near the
/// night's value and only then crosses, and dawn brings the plaster in under a rose shade and
/// lifts it. Where the veil is faint it is warm: the room takes the sky's afterglow before it
/// darkens, and the plaster's first light as it lifts. Every ramp ends on a long tail. Light
/// arrives faster than it leaves. Every front plays to these figures; app.js mirrors them and
/// office-web tests the two agree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CrownPlay {
    /// When the look itself changes under the play (the saved choice is written at the tap).
    /// Until then an interruption has nothing to play out and the change is simply made.
    pub turn: u32,
    /// The front crossing the head of the arch: down from above the point at dusk, up from under
    /// the horizon at dawn. It eases by [`FRONT_EASE`].
    pub front: Span,
    /// The page beyond the arch taking the new look. Its shape eases by [`SPREAD_EASE`]; on a
    /// screen wider than 700 it runs [`SPREAD_WIDE`] longer.
    pub spread: Span,
    /// The veil over the turning wall, from its first trace to its last (both in ms from the tap).
    /// It begins with the spread, both from rest: nothing on the page starts with a kick.
    pub veil: (u32, u32),
    /// The frieze is the land under the sky: it darkens first at dusk, a silhouette against the
    /// afterglow, and lightens last at dawn.
    pub frieze: Span,
    /// The play's length: the page is still [`BEAT_HOLD`] and [`BEAT_LEN`] before it (the ending
    /// beat). It ends later only where the page's far corner is not yet covered.
    pub end: u32,
    /// The veil's colour, multiplied over the wall (so it only ever shades: plaster keeps its
    /// texture and every line its ink), and its strength at its height. Its colour is
    /// `veil_warm` where it is faint and `veil_ink` at its height, mixed by the share of its
    /// height it stands at: dusk's room takes the afterglow before the slate, and dawn's plaster
    /// is rose under the veil and warm as it lifts. The colours are low in chroma, so the room
    /// in the middle of the change is a shade of the light, never a third colour.
    pub veil_warm: Rgb,
    pub veil_ink: Rgb,
    pub veil_peak: f32,
    /// The veil reaches its height at this share of its span, by `veil_in`, and is gone by
    /// `veil_gone` of it, by `veil_out`.
    pub veil_top: f32,
    pub veil_gone: f32,
    pub veil_in: Ease,
    pub veil_out: Ease,
    /// The share of the new look under a line at which its ink is handed over: where the ground
    /// is dark enough for a light ink at dusk, or just light enough for a dark one at dawn.
    pub ink_at: f32,
    /// How the page's own opacity rises through the spread: late, and with a long tail.
    pub glow_ease: Ease,
    /// The coloured light: the stretch of the timetable where the sky is between its looks
    /// (dusk's afterglow under the coming night, dawn's teal, rose and peach). The play's clock
    /// slows to [`LINGER`] times its usual duration and returns to its pace gradually, every
    /// part of the play together.
    pub linger: Span,
}

/// Nave to Apse: about fourteen seconds on the glass, a sunset to be watched.
pub const DUSK: CrownPlay = CrownPlay {
    turn: 650,
    front: Span { at: 800, len: 1900 },
    spread: Span { at: 1100, len: 2300 },
    veil: (1100, 3400),
    frieze: Span { at: 700, len: 1500 },
    end: 4150,
    veil_warm: [240, 204, 160],
    veil_ink: [92, 102, 140],
    veil_peak: 0.78,
    veil_top: 0.5,
    veil_gone: 1.0,
    veil_in: [0.3, 0.0, 0.6, 1.0],
    veil_out: [0.2, 0.0, 0.3, 1.0],
    ink_at: 0.34,
    glow_ease: [0.8, 0.0, 0.4, 1.0],
    linger: Span { at: 800, len: 1500 },
};

/// Apse to Nave: about thirteen seconds.
pub const DAWN: CrownPlay = CrownPlay {
    // Capture the page as the cross finishes its catch of light. At 650 the
    // horizon was already climbing and stood still through the capture.
    turn: 300,
    front: Span { at: 800, len: 1700 },
    spread: Span { at: 1000, len: 2000 },
    veil: (1000, 3000),
    frieze: Span { at: 2000, len: 1000 },
    end: 3750,
    veil_warm: [246, 214, 182],
    veil_ink: [214, 158, 164],
    veil_peak: 0.7,
    veil_top: 0.4,
    veil_gone: 0.8,
    veil_in: [0.6, 0.0, 0.7, 1.0],
    veil_out: [0.4, 0.0, 0.5, 1.0],
    ink_at: 0.6,
    glow_ease: [0.5, 0.0, 0.15, 1.0],
    linger: Span { at: 400, len: 1400 },
};

impl CrownPlay {
    /// Extra time spent by this point in the timetable. The duration of each millisecond
    /// rises linearly into the linger and falls away symmetrically, so its integral has
    /// quadratic ends. The clock's speed is continuous at all four joins.
    fn extra_time(&self, at: f32) -> f32 {
        let len = self.linger.len as f32;
        let ramp = LINGER_RAMP as f32;
        let x = (at - self.linger.at as f32).clamp(0.0, len);
        let area = if x < ramp {
            x * x / (2.0 * ramp)
        } else if x > len - ramp {
            len - ramp - (len - x).powi(2) / (2.0 * ramp)
        } else {
            x - ramp / 2.0
        };
        area * (LINGER - 1.0)
    }

    /// The play's clock after `dt` ms of its own pace from timetable moment `from`.
    /// Divide real ms by [`PACE`] first.
    pub fn advance(&self, from: f32, dt: f32) -> f32 {
        if dt <= 0.0 {
            return from;
        }
        let a = self.linger.at as f32;
        let b = a + self.linger.len as f32;
        let elapsed = from + self.extra_time(from) + dt;
        let extra = self.extra_time(b);
        let ramp = LINGER_RAMP as f32;
        let edge = ramp * (1.0 + LINGER) / 2.0;
        // Solve t = x + (LINGER - 1) x² / (2 ramp) from the nearer end.
        // Rationalizing the root keeps the result precise even for a fraction of a frame.
        let invert = |t: f32| 2.0 * t / (1.0 + (1.0 + 2.0 * (LINGER - 1.0) * t / ramp).sqrt());
        if elapsed <= a {
            elapsed
        } else if elapsed < a + edge {
            a + invert(elapsed - a)
        } else if elapsed >= b + extra {
            elapsed - extra
        } else if elapsed > b + extra - edge {
            b - invert(b + extra - elapsed)
        } else {
            a + ramp + (elapsed - a - edge) / LINGER
        }
    }

    /// How long, at the play's own pace (times [`PACE`] for ms on the glass), the timetable takes
    /// from `from` to `to`: the inverse of [`CrownPlay::advance`].
    pub fn performed(&self, from: f32, to: f32) -> f32 {
        (to - from) + (self.extra_time(to) - self.extra_time(from))
    }
}

/// Duration multiplier at the slowest point of [`CrownPlay::linger`].
pub const LINGER: f32 = 1.4;
/// Timetable milliseconds spent easing in and out, inside each end of the linger.
pub const LINGER_RAMP: u32 = 200;

/// The play for a tap that turns the page dark (dusk) or light (dawn).
pub fn crown_play(to_dark: bool) -> CrownPlay {
    if to_dark { DUSK } else { DAWN }
}

/// How many times slower than its timetable the play is performed. The timetable above, and every
/// front's own smaller timings, are written at the pace the play was composed at; each front
/// multiplies its clock by this, so a figure of 1000 is 3000 ms on the glass. Only what answers
/// the reader's own hand keeps real time: the cross's answer to the tap ([`CROSS_PRESS`] and the
/// figures beside it), [`TAP_APART`] and [`RUSH`].
pub const PACE: f32 = 3.0;

/// The front in the head of the arch: quickest in its middle, and a long time coming to rest on
/// the horizon (or in the point).
pub const FRONT_EASE: Ease = [0.4, 0.0, 0.3, 1.0];
/// The spread's shape: near enough even, since it starts from nothing under the frieze and ends
/// at the screen's corner.
pub const SPREAD_EASE: Ease = [0.4, 0.0, 0.5, 1.0];
/// How much longer the spread runs on a screen wider than 700, in ms.
pub const SPREAD_WIDE: u32 = 100;
/// The feather of the spread's edge, in card widths where the spread begins: wide, so the light
/// fills the room and no line crosses it.
pub const SPREAD_FEATHER: f32 = 0.42;
/// The spread's shape has reached every place by this share of the spread's length, and grows
/// by an even ratio bent a little toward its start ([`SPREAD_BEND`]: size = first x (last /
/// first)^(t^bend)).
pub const SPREAD_SHAPE_PART: f32 = 0.45;
pub const SPREAD_BEND: f32 = 0.8;
/// The page's own opacity rises over this share of the spread's length, so every place begins
/// early and none is done before the end.
pub const SPREAD_GLOW_PART: f32 = 0.96;
/// The veil's shape runs this much larger than the page's, and is over the whole page by this
/// share of the spread, while the veil is still next to nothing: the shade deepens everywhere
/// from rest and no edge of it crosses the page.
pub const VEIL_LEAD: f32 = 1.4;
pub const VEIL_PART: f32 = 0.18;
/// The veil thins outward from the arch to this share of itself at the screen's edge.
pub const VEIL_FAR: f32 = 0.7;
/// A line's ink changes hands in this long (old ink out and new ink in, never both), in ms.
pub const INK_HANDOVER: u32 = 140;
/// The sky's pigments, fresco earths: the afterglow is yellow ochre with red ochre only at the
/// horizon, its ember on the night sky burnt sienna; first light is lime white, parted from the
/// sky's teal by a rose-lilac.
pub const SKY_OCHRE: Rgb = [201, 151, 63];
pub const SKY_RED_OCHRE: Rgb = [181, 101, 63];
pub const SKY_EMBER: Rgb = [160, 86, 62];
pub const SKY_LIME: Rgb = [244, 232, 223];
pub const SKY_ROSE_LILAC: Rgb = [196, 163, 166];
/// Dawn's first warmth on the horizon, before any lime: a peach of red ochre and lime white. And
/// the sky's own teal, lifted: what the night turns to before the rose.
pub const SKY_PEACH: Rgb = [214, 160, 128];
pub const SKY_TEAL: Rgb = [72, 112, 118];
/// The cross's ember gold: the last light it keeps at dusk, the first it takes at dawn (deep
/// enough to stand on cream plaster, where leaf alone is lost).
pub const CROSS_EMBER: Rgb = [186, 118, 52];
/// The same cross ember veiled during Passiontide: slate-plum legible on both plaster and night sky,
/// so tapping the veiled cross never flashes gold during the veiled fortnight.
pub const CROSS_EMBER_VEILED: Rgb = [141, 127, 156];

/// The cross answers the hand at once, in real ms from the tap (not slowed by [`PACE`]): it
/// gives a little under the finger, [`CROSS_PRESS`] of its size and back in [`CROSS_PRESS_LEN`],
/// and catches the light, at its brightest [`CROSS_CATCH_PEAK`] of the way through
/// [`CROSS_CATCH_LEN`]. At dusk it takes its ember gold in [`CROSS_EMBER_IN`] from
/// [`CROSS_EMBER_AT`], over the paint and before the afterglow, and keeps it until the ending
/// beat, when the gold gives way to the night's leaf.
pub const CROSS_PRESS: f32 = 0.9;
pub const CROSS_PRESS_LEN: u32 = 260;
pub const CROSS_CATCH_LEN: u32 = 900;
pub const CROSS_CATCH_PEAK: f32 = 0.2;
pub const CROSS_EMBER_AT: u32 = 30;
pub const CROSS_EMBER_IN: u32 = 240;

/// The stars come by magnitude (stars.json's `r`), each from the change of look ([`CrownPlay::turn`]).
/// Dusk: the evening star, the one nearest the cross, kindles alone as the dark first reaches it
/// and stands alone for [`EVENING_STAR_ALONE`]; then the [`STARS_BRIGHT`] brightest, one at a
/// time, [`STARS_BRIGHT_APART`] apart; then the field, brightest to faintest, through the spread
/// until the page is still. None before the dark has reached it. Dawn is the same told backwards:
/// the field goes out faintest first from the turn until [`DAWN_FIELD_OUT`] of the way to the
/// page's rest, then the brightest one at a time, none more than [`DAWN_STAR_LINGER`] after the
/// plaster's front has reached it (a star pales on the warming sky before it goes), and the
/// morning star stays for the ending beat.
/// Each kindles in [`STAR_KINDLE`], to [`STAR_OVER`] of its size and back; each goes out in
/// [`STAR_SNUFF`]. Nothing twinkles.
pub const STAR_KINDLE: u32 = 600;
pub const STAR_OVER: f32 = 1.1;
pub const STAR_SNUFF: u32 = 650;
pub const EVENING_STAR_ALONE: u32 = 760;
pub const STARS_BRIGHT: u32 = 5;
pub const STARS_BRIGHT_APART: u32 = 150;
pub const DAWN_FIELD_OUT: f32 = 0.62;
pub const DAWN_STAR_LINGER: u32 = 250;
/// The ending beat. When everything is still the play holds its breath for [`BEAT_HOLD`], and
/// then one thing happens, in [`BEAT_LEN`]: at dusk the cross lets its ember gold go to the
/// night's leaf as the last, faintest star kindles; at dawn the morning star goes out and the
/// cross turns from gold to its red. The phones mark it with a soft tick, the tap's answer.
pub const BEAT_HOLD: u32 = 120;
pub const BEAT_LEN: u32 = 600;
/// A second tap on the cross while the page is turning is kept, once, and plays the way back at
/// the settle; a tap closer than this to the last (ms) is the same tap's flurry, not a change of
/// mind.
pub const TAP_APART: u32 = 450;
/// A touch elsewhere while it plays does not cut it: what is left runs out in this long (ms).
pub const RUSH: u32 = 300;

#[cfg(test)]
mod tests {
    use super::ThemeChoice::{Apse, Default, Nave};
    use super::*;

    #[test]
    fn default_turns_to_the_device_opposite() {
        assert_eq!(after_crown_tap(Default, false, None), CrownTap { choice: Apse, restore: Some(Default) });
        assert_eq!(after_crown_tap(Default, true, None), CrownTap { choice: Nave, restore: Some(Default) });
    }

    #[test]
    fn a_look_matching_the_device_is_saved_as_default() {
        assert_eq!(after_crown_tap(Apse, false, None).choice, Default);
        assert_eq!(after_crown_tap(Nave, true, None).choice, Default);
    }

    #[test]
    fn the_tap_back_restores_the_choice_it_turned_from() {
        for device_dark in [false, true] {
            for start in [Default, Nave, Apse] {
                let there = after_crown_tap(start, device_dark, None);
                assert_ne!(there.choice.dark(device_dark), start.dark(device_dark));
                let back = after_crown_tap(there.choice, device_dark, there.restore);
                assert_eq!(back, CrownTap { choice: start, restore: None }, "{start:?} on dark={device_dark}");
            }
        }
    }

    #[test]
    fn a_stale_restore_on_the_wrong_look_is_ignored() {
        // The device turned dark between taps: restoring Nave would not turn the look over.
        assert_eq!(after_crown_tap(Default, true, Some(Apse)).choice, Nave);
    }

    #[test]
    fn the_linger_changes_speed_continuously_and_keeps_one_clock() {
        for play in [DUSK, DAWN] {
            let a = play.linger.at as f32;
            let b = a + play.linger.len as f32;
            let ramp = LINGER_RAMP as f32;
            assert!(2.0 * ramp < b - a);
            for (at, rate) in [
                (a, 1.0),
                (a + ramp / 2.0, (1.0 + LINGER) / 2.0),
                (a + ramp, LINGER),
                (b - ramp, LINGER),
                (b - ramp / 2.0, (1.0 + LINGER) / 2.0),
                (b, 1.0),
            ] {
                for start in [at - 1.0, at] {
                    assert!((play.performed(start, start + 1.0) - rate).abs() < 0.002, "at {start}");
                }
            }
            // Starting at the tap, the change of theme or either ramp gives the same position.
            for start in [0.0, play.turn as f32, a + 37.5, b - 37.5] {
                assert_eq!(play.advance(start, -1.0), start);
                assert_eq!(play.advance(start, 0.0), start);
                for end in start.ceil() as u32..=play.end + SPREAD_WIDE {
                    let end = end as f32;
                    let elapsed = play.performed(start, end);
                    assert!((play.advance(start, elapsed) - end).abs() < 0.001, "{start} to {end}");
                }
            }
        }
    }

    #[test]
    fn the_play_keeps_its_order() {
        for play in [DUSK, DAWN] {
            // The look turns before the front shows; the page begins while the front is still
            // crossing the head (the room darkens because the sky does); the veil starts with
            // the spread, never before it, and is gone by its end.
            assert!(play.turn < play.front.at);
            assert!(play.turn <= play.linger.at);
            assert!(play.front.at < play.spread.at && play.spread.at < play.front.at + play.front.len / 2);
            assert!(play.veil.0 == play.spread.at && play.veil.1 <= play.spread.at + play.spread.len);
            assert!(play.veil_top < play.veil_gone && play.veil_gone <= 1.0);
            assert!(play.veil_peak < 0.9 && (0.0..1.0).contains(&play.ink_at));
            // The veil's inks are shades of the light, low in chroma: no third colour.
            for ink in [play.veil_warm, play.veil_ink] {
                let (hi, lo) = (ink.iter().max().unwrap(), ink.iter().min().unwrap());
                assert!(hi - lo <= 80, "{ink:?} is loud");
            }
            // The warm ink is the lighter: faint, it is a light on the wall, not a shade.
            let sum = |c: Rgb| c.iter().map(|&v| u32::from(v)).sum::<u32>();
            assert!(sum(play.veil_warm) > sum(play.veil_ink));
            // The ending beat has its room after the page is still, even on a wide screen.
            assert!(play.spread.at + play.spread.len + BEAT_HOLD + BEAT_LEN <= play.end);
            for end in [play.end, play.end + SPREAD_WIDE] {
                assert!((10_000.0..=15_000.0).contains(&(play.performed(0.0, end as f32) * PACE)));
            }
            // The colours linger once the cross has answered (its real-time figures are done
            // before the clock slows) and before the page's ending beat.
            assert!(play.linger.at as f32 * PACE >= CROSS_CATCH_LEN as f32);
            assert!(play.linger.at + play.linger.len < play.end - BEAT_HOLD - BEAT_LEN);
            // And it is over before the web tops the page up for its last quarter second (those
            // last animations are made at the play's own pace).
            assert!(play.linger.at + play.linger.len + 250 <= play.spread.at + play.spread.len);
            // Every ramp ends on a tail: an ease's last tenth takes at least a quarter of its time.
            for ease in [play.glow_ease, FRONT_EASE] {
                assert!(ease[2] <= 0.4 && ease[3] == 1.0, "{ease:?} stops short");
            }
        }
        // The land darkens before the wall at dusk and lightens with the last of it at dawn.
        const { assert!(DUSK.frieze.at + DUSK.frieze.len < DUSK.spread.at + DUSK.spread.len / 2) };
        const { assert!(DAWN.frieze.at + DAWN.frieze.len == DAWN.spread.at + DAWN.spread.len) };
        // Light arrives faster than it leaves.
        const { assert!(DAWN.end < DUSK.end) };
        // The cross answers before anything else moves, and well inside a breath.
        const { assert!(CROSS_EMBER_AT + CROSS_EMBER_IN <= 300 && CROSS_PRESS_LEN <= 300) };
        assert_eq!(crown_play(true), DUSK);
        assert_eq!(crown_play(false), DAWN);
    }
}

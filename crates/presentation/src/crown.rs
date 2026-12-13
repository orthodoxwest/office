//! Home's crown: the consecration roundel at the head of the arch. A tap on it turns the page's
//! look over, Nave to Apse or Apse to Nave, and the change plays as dusk or dawn in the arch. It is
//! never announced: the menu's Theme row stays the way to choose, and the crown only answers the
//! reader who finds it. Every front paints the same twilight. Only the small choice rule is
//! mirrored by app.js.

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

/// sRGB pigment, with opacity supplied separately so the painter can retain the plaster grain.
pub type Rgb = [u8; 3];

/// One instant, including the light reflected by the rest of the page. All the intensities
/// are fractions. The nine samples run from the point of the arch to the top of the frieze.
#[derive(Clone, Debug, PartialEq)]
pub struct TwilightFrame {
    pub duration: u32,
    pub sky: [Rgb; 9],
    pub opacity: f32,
    /// Direction at the horizon (a fraction of the arch width), seasonal
    /// spread, and the selected day's deterministic cloud field.
    pub origin: f32,
    pub halo: f32,
    pub seed: u32,
    /// Time in the sky's original colour scale, and the height of the light.
    pub sky_ms: f32,
    pub rise: f32,
    pub horizon: f32,
    pub clouds: f32,
    pub reflection: f32,
    pub glow: f32,
    /// Daylight on the wall and the corresponding ink. Zero is Apse, one is Nave.
    pub daylight: f32,
    pub ink: f32,
    /// The date, feast and prayers change as one inscription, independent of line wrapping.
    pub arch_ink: f32,
    pub gild: f32,
    pub glint: f32,
    pub press: f32,
    /// First star of evening, last of morning, and the field by height.
    pub star: f32,
    /// Minimum light of the star beside the cross during the Epiphany dawn only.
    pub epiphany: f32,
    pub stars: [f32; 9],
    pub shimmer: f32,
}

/// The calendar's fixed feast through its octave day, inclusive. The vigil, even after
/// first Vespers, still shows the sky of the 5th. Use the date being read on every front.
pub fn epiphany_star(month: i32, day: i32) -> bool {
    month == 1 && (6..=13).contains(&day)
}

fn smooth(start: f32, end: f32, x: f32) -> f32 {
    let t = ((x - start) / (end - start)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn pigment(c: [f32; 3]) -> Rgb {
    c.map(|v| v.round() as u8)
}

/// Earths in order of increasing light. The morning passes through indigo, lilac and
/// shell pink. Evening stays in the amber and burnt sienna longer before going violet.
const MORNING: [Rgb; 9] = [
    [23, 34, 49],
    [43, 60, 84],
    [76, 85, 119],
    [132, 116, 148],
    [191, 144, 156],
    [229, 170, 146],
    [246, 199, 156],
    [250, 222, 189],
    [245, 235, 220],
];
const EVENING: [Rgb; 9] = [
    [23, 34, 49],
    [45, 52, 80],
    [79, 70, 106],
    [135, 87, 109],
    [195, 114, 94],
    [225, 151, 92],
    [239, 187, 118],
    [246, 215, 165],
    [246, 237, 222],
];

/// A continuous wash through the year, independent of the liturgical colour and local
/// device time. Blend around the middle of each season, including across New Year.
fn tint(month: i32, day: i32) -> [f32; 3] {
    let m = month.clamp(1, 12) as usize - 1;
    let days = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m];
    let pos = (m as f32 + (day.clamp(1, days) - 1) as f32 / days as f32 + 11.5) / 3.0;
    // Winter silver, spring rose, summer peach, autumn ochre.
    let shifts = [[-10., -2., 15.], [5., -3., 5.], [10., 5., -5.], [6., -6., -15.]];
    let a = shifts[pos as usize % 4];
    let b = shifts[(pos as usize + 1) % 4];
    let mix = smooth(0., 1., pos.fract());
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * mix)
}

/// Cubic interpolation keeps the colour moving through the intermediate pigments.
/// The season appears only in the coloured light. The two resting themes stay exact.
fn sky_at(scale: &[Rgb; 9], light: f32, y: f32, tint: [f32; 3]) -> Rgb {
    let x = light * 8.;
    let j = (x as usize).min(7);
    let t = x - j as f32;
    let weight = 4. * light * (1. - light);
    pigment(std::array::from_fn(|i| {
        let get = |k: usize| f32::from(scale[k][i]);
        let (a, b) = (get(j), get(j + 1));
        let m = (b - get(j.saturating_sub(1))) * 0.5;
        let n = (get((j + 2).min(8)) - a) * 0.5;
        let value = a + t * (m + t * (3. * (b - a) - 2. * m - n + t * (m + n - 2. * (b - a))));
        // A trace of the Apse's low blue remains beneath the purple at night.
        value + weight * tint[i] + [26., 39., 30.][i] * y * y * (1. - light).powi(2)
    }))
}

/// Face east in the morning and west in the evening. Project the approximate solar
/// declination into a 114° window at a fixed 42° N. No location or device clock.
/// Repeat the same sky each calendar year, with Feb 29 halfway to March 1.
fn window(month: i32, day: i32, dusk: bool) -> (u32, f32, f32) {
    let before = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let ordinal = before[(month.clamp(1, 12) - 1) as usize] + day.clamp(1, 31);
    let leap = month == 2 && day == 29;
    let n = ordinal as f32 - if leap { 0.5 } else { 0. };
    let tilt = 23.44_f32.to_radians();
    let declination = tilt * ((n - 81.) * std::f32::consts::TAU / 365.2422).sin();
    let bearing = (declination.sin() / 42_f32.to_radians().cos()).asin() / 114_f32.to_radians();
    let origin = if dusk { 0.5 + bearing } else { 0.5 - bearing };
    (if leap { 366 } else { ordinal as u32 }, origin, declination.sin() / tilt.sin())
}

/// Add time to the coloured middle only. The derivative stays above 0.60
/// throughout and is one at both joins. Never hold a frame at the peak.
fn sky_time(dusk: bool, ms: f32) -> f32 {
    if dusk { ms - 3600. * smooth(3000., 16_600., ms) } else { ms - 3000. * smooth(1500., 13_500., ms) }
}

/// One elapsed clock, in real milliseconds since the tap. The mobile apps
/// sample directly. A cached web page carries samples of this very function.
pub fn twilight_frame(to_dark: bool, month: i32, day: i32, ms: f32) -> TwilightFrame {
    let duration = if to_dark { 18_000 } else { 16_000 };
    let elapsed = ms.clamp(0., duration as f32);
    let t = sky_time(to_dark, elapsed);
    let (seed, origin, season) = window(month, day, to_dark);
    let colour = tint(month, day);
    let scale = if to_dark { &EVENING } else { &MORNING };
    // The same light reaches the foot first at dawn and leaves it last at dusk.
    let light: [f32; 9] = std::array::from_fn(|i| {
        let y = i as f32 / 8.;
        if to_dark { 1. - smooth(250. + 1600. * y, 11_700. + 2300. * y, t) } else { smooth(3300. - 2900. * y, 12_400. - 1800. * y, t) }
    });
    let sky = std::array::from_fn(|i| sky_at(scale, light[i], i as f32 / 8., colour));
    let stars = light.map(|l| 1. - smooth(0.035, 0.52, l));
    let pulse = |from, at, until| smooth(from, at, t) * (1. - smooth(at, until, t));
    let (daylight, star, opacity) = if to_dark {
        (1. - smooth(3200., 11_400., t), smooth(3950., 6400., t), smooth(0., 3600., t) * (1. - smooth(10_400., 14_400., t)))
    } else {
        (smooth(3900., 12_100., t), 1. - smooth(9300., 12_150., t), smooth(0., 3200., t) * (1. - smooth(11_250., 13_000., t)))
    };
    let leaf = if to_dark { pulse(1700., 7300., 12_100.) } else { pulse(2500., 6700., 11_300.) };
    let reflected = if to_dark { pulse(120., 5950., 11_550.) } else { pulse(3500., 8400., 12_980.) };
    // Keep the letters moving in real time. Centre each two-second fade on
    // the same sky or plaster colour as before the longer twilight.
    let ink = |mid: f32, half: f32| {
        let change = smooth(mid - half, mid + half, elapsed);
        if to_dark { 1. - change } else { change }
    };
    TwilightFrame {
        duration,
        sky,
        opacity,
        origin,
        seed,
        halo: 1. + 0.12 * season,
        sky_ms: t,
        rise: if to_dark { 1. - smooth(1100., 12_800., t) } else { smooth(1300., 11_400., t) },
        // Stagger the broad amber wash and the pale edge. If they crest
        // together the combined light reverses at the foot of the arch.
        glow: if to_dark { pulse(400., 8500., 13_000.) } else { pulse(350., 6200., 11_250.) },
        horizon: if to_dark { 0.83 * pulse(30., 4400., 14_400.) } else { 0.77 * pulse(440., 8100., 12_950.) },
        clouds: if to_dark { 0.42 * pulse(600., 6150., 12_500.) } else { 0.36 * pulse(1000., 6700., 12_200.) },
        reflection: reflected * (0.585 + 0.065 * season),
        daylight,
        ink: if to_dark { ink(9386., 1050.) } else { ink(10_156., 1075.) },
        arch_ink: if to_dark { ink(8777., 1040.) } else { ink(6861., 1050.) },
        gild: 0.94 * leaf,
        glint: 0.87 * leaf,
        press: 1. - 0.08 * pulse(0., 95., 360.),
        star,
        epiphany: if !to_dark && epiphany_star(month, day) { 1. - smooth(11_250., 13_000., t) } else { 0. },
        stars,
        shimmer: 0.055 * pulse(1500., if to_dark { 7000. } else { 6900. }, 12_800.),
    }
}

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
    fn both_skies_land_on_the_live_page_without_a_jump() {
        for to_dark in [false, true] {
            let start = twilight_frame(to_dark, 7, 1, 0.);
            let end = twilight_frame(to_dark, 7, 1, start.duration as f32);
            assert_eq!(end.duration, if to_dark { 18_000 } else { 16_000 });
            assert_eq!(twilight_frame(to_dark, 7, 1, -10.), start);
            assert_eq!(twilight_frame(to_dark, 7, 1, 19_000.), end);
            for (frame, day) in [(&start, if to_dark { 1. } else { 0. }), (&end, if to_dark { 0. } else { 1. })] {
                assert_eq!(frame.daylight, day);
                assert_eq!(frame.ink, day);
                assert_eq!(frame.arch_ink, day);
                assert_eq!(frame.star, 1. - day);
                assert_eq!(frame.stars, [1. - day; 9]);
                assert_eq!(
                    frame.opacity + frame.glow + frame.gild + frame.shimmer + frame.glint + frame.horizon + frame.clouds + frame.reflection,
                    0.
                );
                assert_eq!(frame.press, 1.);
            }
        }
    }

    #[test]
    fn the_field_follows_local_light_and_the_wall_changes_once() {
        for to_dark in [false, true] {
            let mut prev = twilight_frame(to_dark, 3, 15, 0.);
            for ms in (16..prev.duration).step_by(16) {
                let f = twilight_frame(to_dark, 3, 15, ms as f32);
                let sign = if to_dark { -1. } else { 1. };
                assert!(sign * (f.daylight - prev.daylight) >= 0.);
                assert!((9.6..=16.01).contains(&(f.sky_ms - prev.sky_ms)));
                assert!((0.0..0.012).contains(&(sign * (f.ink - prev.ink))));
                assert!((0.0..0.012).contains(&(sign * (f.arch_ink - prev.arch_ink))));
                if (0.0..1.0).contains(&f.arch_ink) && f.arch_ink > 0. {
                    assert_eq!(f.opacity, 1.);
                }
                assert!(f.stars.windows(2).all(|s| s[0] >= s[1]));
                for (i, star) in f.stars.iter().enumerate() {
                    assert!(sign * (prev.stars[i] - star) >= 0.);
                    assert!(*star <= f.star);
                    assert!(f.sky[i].iter().zip(prev.sky[i]).all(|(a, b)| a.abs_diff(b) <= 2));
                }
                prev = f;
            }
        }
    }

    #[test]
    fn lettering_fades_once_at_the_same_light_level_in_both_directions() {
        for (dusk, arch, wall, a, w) in [(false, 6861., 10156., 5600., 7725.), (true, 8777., 9386., 7380., 7750.)] {
            assert!((sky_time(dusk, arch) - a).abs() < 1.);
            assert!((sky_time(dusk, wall) - w).abs() < 1.);
            assert_eq!(twilight_frame(dusk, 1, 6, arch).arch_ink, 0.5);
            assert_eq!(twilight_frame(dusk, 1, 6, wall).ink, 0.5);
            for offset in [-950., 950.] {
                for share in [twilight_frame(dusk, 1, 6, arch + offset).arch_ink, twilight_frame(dusk, 1, 6, wall + offset).ink] {
                    assert!(share > 0. && share < 1.);
                }
            }
        }
    }

    #[test]
    fn the_year_tints_the_middle_of_the_play_without_changing_the_clock() {
        for to_dark in [true, false] {
            let ms = if to_dark { 8900. } else { 8600. };
            let winter = twilight_frame(to_dark, 1, 15, ms);
            let summer = twilight_frame(to_dark, 7, 15, ms);
            let autumn = twilight_frame(to_dark, 10, 15, ms);
            assert!(winter.sky[4][2] > summer.sky[4][2]);
            assert!(summer.sky[4][0] > winter.sky[4][0]);
            assert!(autumn.sky[4][2] < summer.sky[4][2]);
            assert_eq!(winter.daylight, summer.daylight);
            assert_eq!(winter.stars, summer.stars);
            assert_eq!(winter.origin < summer.origin, to_dark);
            assert!(winter.halo < summer.halo);
            assert!(winter.glow > 0. && winter.gild > 0.85 && winter.glint > 0.6 && winter.star == 1.);
        }
    }

    #[test]
    fn only_the_epiphany_star_stays_longer_and_only_through_the_octave() {
        for day in 1..=31 {
            let on = (6..=13).contains(&day);
            assert_eq!(epiphany_star(1, day), on);
            assert!(!epiphany_star(2, day));
            let dawn = twilight_frame(false, 1, day, 15_300.);
            assert_eq!(dawn.epiphany > 0.25, on);
            assert_eq!(dawn.star, 0.);
            assert_eq!(twilight_frame(false, 1, day, 9000.).star, 1.);
            assert_eq!(twilight_frame(true, 1, day, 5000.).epiphany, 0.);
            assert_eq!(dawn.stars, [0.; 9]);
            assert_eq!(twilight_frame(false, 1, day, 16_000.).epiphany, 0.);
        }
    }
}

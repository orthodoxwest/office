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
    /// Light centred just below the frieze (50%, 104%), falling to zero over 72% × 40%.
    pub sun: Rgb,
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

/// One elapsed clock, in real milliseconds since the tap. Sampling is stateless, so a late
/// frame, a resumed display or a hurried finish gives exactly the same light at the same time.
/// The mobile apps sample directly. A cached web page carries samples of this very function.
pub fn twilight_frame(to_dark: bool, month: i32, day: i32, ms: f32) -> TwilightFrame {
    let duration = if to_dark { 14_400 } else { 13_000 };
    let t = ms.clamp(0., duration as f32);
    let colour = tint(month, day);
    let scale = if to_dark { &EVENING } else { &MORNING };
    // The same light reaches the foot first at dawn and leaves it last at dusk.
    let light: [f32; 9] = std::array::from_fn(|i| {
        let y = i as f32 / 8.;
        if to_dark { 1. - smooth(250. + 1600. * y, 11_700. + 2300. * y, t) } else { smooth(3300. - 2900. * y, 12_400. - 1800. * y, t) }
    });
    let sky = std::array::from_fn(|i| sky_at(scale, light[i], i as f32 / 8., colour));
    let stars = light.map(|l| 1. - smooth(0.035, 0.52, l));
    let peak = if to_dark { 7000. } else { 6900. };
    let pulse = |from, at, until| smooth(from, at, t) * (1. - smooth(at, until, t));
    let (daylight, glow, star, opacity) = if to_dark {
        (
            1. - smooth(3200., 11_400., t),
            0.29 * pulse(350., 5700., 13_950.),
            smooth(3950., 6400., t),
            smooth(0., 3600., t) * (1. - smooth(10_400., 14_400., t)),
        )
    } else {
        let last = 1. - smooth(9300., 12_150., t);
        (smooth(3900., 12_100., t), 0.31 * pulse(410., 4300., 9700.), last, smooth(0., 3200., t) * (1. - smooth(11_250., 13_000., t)))
    };
    let warmth = if to_dark { [249., 155., 87.] } else { [255., 192., 152.] };
    TwilightFrame {
        duration,
        sky,
        opacity,
        sun: pigment(std::array::from_fn(|i| warmth[i] + colour[i] * 0.8)),
        glow,
        daylight,
        ink: smooth(0.423, 0.477, daylight),
        // As the sky behind the text reaches mid-tone, turn every line together.
        // At dawn this is well before the plaster below has caught the light.
        arch_ink: if to_dark { 1. - smooth(7200., 8000., t) } else { smooth(5200., 6000., t) },
        gild: 0.9 * pulse(3500., peak, 10_600.),
        glint: 0.8 * pulse(0., 170., 920.) + 0.65 * pulse(4600., peak, 9200.) + 0.34 * pulse(10_250., 11_500., 12_900.),
        press: 1. - 0.08 * pulse(0., 95., 360.),
        star,
        epiphany: if !to_dark && epiphany_star(month, day) { 1. - smooth(11_250., 13_000., t) } else { 0. },
        stars,
        shimmer: 0.055 * pulse(1500., peak, 12_800.),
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
            assert!((10_000..=15_000).contains(&end.duration));
            assert_eq!(twilight_frame(to_dark, 7, 1, -10.), start);
            assert_eq!(twilight_frame(to_dark, 7, 1, 16_000.), end);
            for (frame, day) in [(&start, if to_dark { 1. } else { 0. }), (&end, if to_dark { 0. } else { 1. })] {
                assert_eq!(frame.daylight, day);
                assert_eq!(frame.ink, day);
                assert_eq!(frame.arch_ink, day);
                assert_eq!(frame.star, 1. - day);
                assert_eq!(frame.stars, [1. - day; 9]);
                assert_eq!(frame.opacity + frame.glow + frame.gild + frame.shimmer + frame.glint, 0.);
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
                assert!(sign * (f.ink - prev.ink) >= 0.);
                assert!((0.0..0.031).contains(&(sign * (f.arch_ink - prev.arch_ink))));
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
    fn the_year_tints_the_middle_of_the_play_without_changing_the_clock() {
        for to_dark in [true, false] {
            let winter = twilight_frame(to_dark, 1, 15, 6900.);
            let summer = twilight_frame(to_dark, 7, 15, 6900.);
            let autumn = twilight_frame(to_dark, 10, 15, 6900.);
            assert!(winter.sky[4][2] > summer.sky[4][2]);
            assert!(summer.sky[4][0] > winter.sky[4][0]);
            assert!(autumn.sky[4][2] < summer.sky[4][2]);
            assert_eq!(winter.daylight, summer.daylight);
            assert_eq!(winter.stars, summer.stars);
            assert!(winter.glow > 0. && winter.gild > 0.85 && winter.glint > 0.6 && winter.star == 1.);
        }
    }

    #[test]
    fn only_the_epiphany_star_stays_longer_and_only_through_the_octave() {
        for day in 1..=31 {
            let on = (6..=13).contains(&day);
            assert_eq!(epiphany_star(1, day), on);
            assert!(!epiphany_star(2, day));
            let dawn = twilight_frame(false, 1, day, 12_300.);
            assert_eq!(dawn.epiphany > 0.25, on);
            assert_eq!(dawn.star, 0.);
            assert_eq!(twilight_frame(false, 1, day, 9000.).star, 1.);
            assert_eq!(twilight_frame(true, 1, day, 5000.).epiphany, 0.);
            assert_eq!(dawn.stars, [0.; 9]);
            assert_eq!(twilight_frame(false, 1, day, 13_000.).epiphany, 0.);
        }
    }
}

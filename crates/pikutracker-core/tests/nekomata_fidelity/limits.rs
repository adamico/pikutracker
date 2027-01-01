use crate::comparison::Difference;
use std::fmt;

#[derive(Clone, Copy, Debug)]
pub enum Limit {
    Within(Difference),
    NotBuiltYet { ticket: u16 },
}

const fn within(bands_db: f64, level_db: f64) -> Limit {
    Limit::Within(Difference { bands_db, level_db })
}

const fn not_built_yet(ticket: u16) -> Limit {
    Limit::NotBuiltYet { ticket }
}

pub const LIMITS: &[(&str, Limit)] = &[
    ("triangle", within(0.3, 0.4)),
    ("tilted_saw", within(0.3, 0.4)),
    ("saw", within(0.8, 0.3)),
    ("square", within(0.6, 0.3)),
    ("pulse", within(0.8, 0.3)),
    ("organ", within(0.3, 0.3)),
    ("noise", within(1.9, 0.5)),
    ("phaser", within(0.6, 0.9)),
    ("noise_transposed", within(2.0, 0.5)),
    ("noiz", not_built_yet(239)),
    ("noise_dampen_1", within(2.0, 0.3)),
    ("noise_dampen_2", within(2.8, 0.2)),
    ("square_buzz", within(0.8, 0.3)),
    ("saw_buzz", within(2.0, 0.3)),
    ("saw_detune_1", within(1.6, 0.7)),
    ("saw_detune_2", within(1.5, 0.4)),
    ("triangle_detune_1", within(0.3, 0.4)),
    ("triangle_detune_2", within(0.3, 0.4)),
    ("saw_reverb", within(3.6, 0.5)),
    ("saw_dampen_1", within(0.9, 0.3)),
    ("saw_dampen_2", within(1.2, 0.5)),
    ("slide", within(0.9, 0.3)),
    ("vibrato", within(1.1, 0.3)),
    ("drop", within(3.5, 0.2)),
    ("fades", within(0.7, 0.4)),
    ("fast_arpeggio", within(0.6, 0.3)),
    ("slow_arpeggio", within(0.5, 0.3)),
    ("noise_arpeggio", within(3.3, 0.9)),
    ("triangle_effects", within(0.7, 0.4)),
    ("waveform", within(0.2, 0.4)),
    ("waveform_bass", within(0.2, 0.4)),
    ("waveform_filtered", within(0.3, 0.3)),
    ("waveform_bass_filtered", within(0.4, 0.4)),
    ("sfx", within(0.6, 0.4)),
    ("sfx_looping", within(0.8, 0.4)),
    ("sfx_dampen", within(0.8, 0.5)),
    ("sfx_vibrato", within(1.0, 0.4)),
    ("sfx_transposed", within(0.8, 0.4)),
    ("sfx_held", within(0.6, 0.4)),
    ("sfx_drop", within(0.8, 0.4)),
    ("sfx_after_vibrato", within(1.0, 0.4)),
    ("sfx_slide", within(5.6, 0.3)),
    ("sfx_arpeggio", within(0.6, 0.4)),
    ("sfx_held_arpeggio", within(0.7, 0.4)),
    ("sfx_long_note", within(0.7, 0.4)),
    ("sfx_held_into_loop", within(0.8, 0.4)),
    ("advent26", within(1.1, 0.3)),
];

impl Limit {
    pub fn excesses(self, measured: Difference) -> Vec<String> {
        let Self::Within(limit) = self else {
            return Vec::new();
        };
        [
            ("band", measured.bands_db, limit.bands_db),
            ("level", measured.level_db.abs(), limit.level_db),
        ]
        .into_iter()
        .filter(|(_, measured, limit)| measured > limit)
        .map(|(kind, measured, limit)| {
            let over = measured - limit;
            format!("{over:.2} dB over its {kind} limit of {limit:.1} dB")
        })
        .collect()
    }
}

impl fmt::Display for Limit {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Within(limit) => write!(
                formatter,
                "limits {:.1} and {:.1}",
                limit.bands_db, limit.level_db
            ),
            Self::NotBuiltYet { ticket } => write!(formatter, "not built yet (#{ticket})"),
        }
    }
}

mod tests {
    use super::*;

    const MEASURED: Difference = Difference {
        bands_db: 1.3,
        level_db: -0.9,
    };

    #[test]
    fn a_project_within_its_limits_has_no_excess() {
        assert!(within(1.3, 0.9).excesses(MEASURED).is_empty());
    }

    #[test]
    fn a_project_over_its_limits_says_by_how_much() {
        assert_eq!(
            within(1.0, 0.5).excesses(MEASURED),
            [
                "0.30 dB over its band limit of 1.0 dB",
                "0.40 dB over its level limit of 0.5 dB"
            ]
        );
    }

    #[test]
    fn a_project_whose_feature_is_not_built_has_no_excess() {
        assert!(not_built_yet(1).excesses(MEASURED).is_empty());
    }
}

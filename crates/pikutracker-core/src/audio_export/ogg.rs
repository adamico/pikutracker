use crate::synth::SAMPLE_RATE;
use std::num::{NonZeroU8, NonZeroU32};
use std::ops::Range;
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder, VorbisError};

const RATE: NonZeroU32 = NonZeroU32::new(SAMPLE_RATE).unwrap();
const MONO: NonZeroU8 = NonZeroU8::MIN;
const STREAM_SERIAL: i32 = 1;
const Q6: f32 = 0.6;
const BLOCK_SAMPLES: usize = 4096;

pub fn encode(samples: &[f32], loop_samples: Option<Range<usize>>) -> Vec<u8> {
    encoded(samples, loop_samples).expect("a mono render always encodes into memory")
}

fn encoded(samples: &[f32], loop_samples: Option<Range<usize>>) -> Result<Vec<u8>, VorbisError> {
    let mut builder = VorbisEncoderBuilder::new_with_serial(RATE, MONO, Vec::new(), STREAM_SERIAL);
    builder.bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
        target_quality: Q6,
    });
    if let Some(loop_samples) = loop_samples {
        builder.comment_tags([
            ("LOOPSTART", loop_samples.start.to_string()),
            ("LOOPLENGTH", loop_samples.len().to_string()),
        ])?;
    }
    let mut encoder = builder.build()?;
    for block in samples.chunks(BLOCK_SAMPLES) {
        encoder.encode_audio_block([block])?;
    }
    encoder.finish()
}

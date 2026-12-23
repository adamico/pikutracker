use crate::synth::SAMPLE_RATE;
use std::num::{NonZeroU8, NonZeroU32};
use vorbis_rs::{VorbisBitrateManagementStrategy, VorbisEncoderBuilder, VorbisError};

const RATE: NonZeroU32 = NonZeroU32::new(SAMPLE_RATE).unwrap();
const MONO: NonZeroU8 = NonZeroU8::MIN;
const STREAM_SERIAL: i32 = 1;
const Q6: f32 = 0.6;
const BLOCK_SAMPLES: usize = 4096;

pub fn encode(samples: &[f32]) -> Vec<u8> {
    encoded(samples).expect("a mono render always encodes into memory")
}

fn encoded(samples: &[f32]) -> Result<Vec<u8>, VorbisError> {
    let mut encoder = VorbisEncoderBuilder::new_with_serial(RATE, MONO, Vec::new(), STREAM_SERIAL)
        .bitrate_management_strategy(VorbisBitrateManagementStrategy::QualityVbr {
            target_quality: Q6,
        })
        .build()?;
    for block in samples.chunks(BLOCK_SAMPLES) {
        encoder.encode_audio_block([block])?;
    }
    encoder.finish()
}

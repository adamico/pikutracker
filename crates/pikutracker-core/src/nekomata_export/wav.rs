const PCM: u16 = 1;
const MONO: u16 = 1;
const BYTES_PER_SAMPLE: u16 = 2;
const FORMAT_BYTES: u32 = 16;
const BYTES_BEFORE_DATA: u32 = 36;
const FULL_SCALE: f32 = 32_768.0;

pub(super) fn mono_wav(rate: u32, samples: &[f32]) -> Vec<u8> {
    let data_bytes = samples.len() as u32 * u32::from(BYTES_PER_SAMPLE);
    let mut wav = Vec::new();
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(BYTES_BEFORE_DATA + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&FORMAT_BYTES.to_le_bytes());
    wav.extend_from_slice(&PCM.to_le_bytes());
    wav.extend_from_slice(&MONO.to_le_bytes());
    wav.extend_from_slice(&rate.to_le_bytes());
    wav.extend_from_slice(&(rate * u32::from(BYTES_PER_SAMPLE)).to_le_bytes());
    wav.extend_from_slice(&BYTES_PER_SAMPLE.to_le_bytes());
    wav.extend_from_slice(&(BYTES_PER_SAMPLE * u8::BITS as u16).to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    for &sample in samples {
        wav.extend_from_slice(&((sample * FULL_SCALE).round() as i16).to_le_bytes());
    }
    wav
}

//! In-memory completion tone WAV synthesizer for `KanonRuntime`.

/// The completion tone as a 16-bit mono PCM WAV: a 0.13 s sine sweep
/// from 587.3 Hz to 880 Hz under an exponential envelope
/// (0.05 → 0.001), matching `docs/kanon.html` `playDoneTone`.
pub(crate) fn completion_tone_wav() -> Vec<u8> {
    const SAMPLE_RATE: u32 = 22050;
    const SAMPLES: usize = SAMPLE_RATE as usize * 13 / 100; // 0.13 s.
    const F0: f64 = 587.3;
    const F1: f64 = 880.0;
    const AMP0: f64 = 0.05;
    const AMP1: f64 = 0.001;

    let data_len = (SAMPLES * 2) as u32;
    let mut bytes = Vec::with_capacity(44 + SAMPLES * 2);
    fn push_u32(bytes: &mut Vec<u8>, value: u32) {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    fn push_u16(bytes: &mut Vec<u8>, value: u16) {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes.extend_from_slice(b"RIFF");
    push_u32(&mut bytes, 36 + data_len);
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    push_u32(&mut bytes, 16);
    push_u16(&mut bytes, 1); // PCM.
    push_u16(&mut bytes, 1); // Mono.
    push_u32(&mut bytes, SAMPLE_RATE);
    push_u32(&mut bytes, SAMPLE_RATE * 2); // Byte rate.
    push_u16(&mut bytes, 2); // Block align.
    push_u16(&mut bytes, 16); // Bits per sample.
    bytes.extend_from_slice(b"data");
    push_u32(&mut bytes, data_len);

    let sweep = (F1 / F0).ln();
    let decay = (AMP1 / AMP0).ln();
    let mut phase = 0.0;
    for i in 0..SAMPLES {
        let t = i as f64 / SAMPLES as f64;
        phase += std::f64::consts::TAU * F0 * (sweep * t).exp() / SAMPLE_RATE as f64;
        let sample = phase.sin() * AMP0 * (decay * t).exp();
        let pcm = (sample.clamp(-1.0, 1.0) * i16::MAX as f64) as i16;
        bytes.extend_from_slice(&pcm.to_le_bytes());
    }
    bytes
}

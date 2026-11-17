//! Lecture minimale des WAV produits par cd-paranoia (PCM 16 bits stéréo 44,1 kHz).

use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum WavError {
    #[error("WAV invalide : {0}")]
    Invalid(&'static str),
    #[error("format non supporté : {0} canaux, {1} bits, {2} Hz (attendu 2 / 16 / 44100)")]
    Format(u16, u16, u32),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}

/// Échantillons stéréo (gauche dans les 16 bits faibles), tels qu'utilisés par AccurateRip.
pub fn read_frames(path: &Path) -> Result<Vec<u32>, WavError> {
    let bytes = std::fs::read(path)?;
    frames_from_bytes(&bytes)
}

pub fn frames_from_bytes(b: &[u8]) -> Result<Vec<u32>, WavError> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err(WavError::Invalid("en-tête RIFF/WAVE absent"));
    }
    let u16_at = |o: usize| u16::from_le_bytes([b[o], b[o + 1]]);
    let u32_at = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let mut pos = 12;
    let mut format_ok = false;
    while pos + 8 <= b.len() {
        let id = &b[pos..pos + 4];
        let len = u32_at(pos + 4) as usize;
        let body = pos + 8;
        match id {
            b"fmt " if body + 16 <= b.len() => {
                let (tag, ch, rate, bits) = (
                    u16_at(body),
                    u16_at(body + 2),
                    u32_at(body + 4),
                    u16_at(body + 14),
                );
                if tag != 1 || ch != 2 || bits != 16 || rate != 44_100 {
                    return Err(WavError::Format(ch, bits, rate));
                }
                format_ok = true;
            }
            b"data" => {
                if !format_ok {
                    return Err(WavError::Invalid("bloc data avant fmt"));
                }
                // Taille éventuellement fausse (flux interrompu) : bornée au fichier.
                let end = body.saturating_add(len).min(b.len());
                let data = &b[body..end];
                return Ok(data
                    .chunks_exact(4)
                    .map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                    .collect());
            }
            _ => {}
        }
        pos = body.saturating_add(len + (len & 1));
    }
    Err(WavError::Invalid("bloc data absent"))
}

/// Construit un WAV CD (tests et outils).
pub fn wav_bytes(frames: &[u32]) -> Vec<u8> {
    let data_len = frames.len() * 4;
    let mut v = Vec::with_capacity(44 + data_len);
    v.extend_from_slice(b"RIFF");
    v.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    v.extend_from_slice(b"WAVEfmt ");
    v.extend_from_slice(&16u32.to_le_bytes());
    v.extend_from_slice(&1u16.to_le_bytes());
    v.extend_from_slice(&2u16.to_le_bytes());
    v.extend_from_slice(&44_100u32.to_le_bytes());
    v.extend_from_slice(&(44_100u32 * 4).to_le_bytes());
    v.extend_from_slice(&4u16.to_le_bytes());
    v.extend_from_slice(&16u16.to_le_bytes());
    v.extend_from_slice(b"data");
    v.extend_from_slice(&(data_len as u32).to_le_bytes());
    for f in frames {
        v.extend_from_slice(&f.to_le_bytes());
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_errors() {
        let frames = vec![1u32, 0xFFFF_0000, 42];
        assert_eq!(frames_from_bytes(&wav_bytes(&frames)).unwrap(), frames);
        assert!(frames_from_bytes(b"RIFF....WAVX").is_err());
        let mut mono = wav_bytes(&frames);
        mono[22] = 1;
        assert!(matches!(
            frames_from_bytes(&mono),
            Err(WavError::Format(1, 16, 44100))
        ));
        let truncated = &wav_bytes(&frames)[..50];
        assert_eq!(frames_from_bytes(truncated).unwrap(), vec![1]);
    }
}

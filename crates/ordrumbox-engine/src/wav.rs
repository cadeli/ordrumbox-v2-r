//! WAV decoding (RIFF/WAVE): integer PCM 8/16/24/32 bits, float 32/64 bits,
//! plain or `WAVE_FORMAT_EXTENSIBLE`. Channels beyond the first two are dropped.

use std::fmt;

use ordrumbox_dsp::SampleBuffer;

/// Why a WAV file cannot be read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WavError {
    /// Not a RIFF/WAVE file.
    NotWave,
    /// A chunk the file must have (`fmt `, `data`) is not there.
    MissingChunk(&'static str),
    /// A format, or a value of the `fmt ` chunk, that cannot be read or written.
    Unsupported(String),
    /// More samples than the 4 GiB a WAV file can hold.
    TooLong,
}

impl fmt::Display for WavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotWave => f.write_str("not a RIFF/WAVE file"),
            Self::MissingChunk(chunk) => write!(f, "no \"{chunk}\" chunk"),
            Self::Unsupported(what) => write!(f, "unsupported WAV: {what}"),
            Self::TooLong => f.write_str("too long for a WAV file (over 4 GiB)"),
        }
    }
}

impl std::error::Error for WavError {}

const FORMAT_PCM: u16 = 1;
const FORMAT_FLOAT: u16 = 3;
const FORMAT_EXTENSIBLE: u16 = 0xFFFE;

/// The bytes of the header written before the samples.
const HEADER_BYTES: usize = 44;
/// The bytes of the `RIFF` chunk's id and size, not counted in its size.
const CHUNK_HEAD_BYTES: usize = 8;
/// The bytes of the signature chunk before its text: `LIST`, its size,
/// `INFO`, `ISFT` and its size.
const SIGNATURE_HEAD_BYTES: usize = 20;

struct Format {
    code: u16,
    channels: usize,
    sample_rate: u32,
    block_align: usize,
    bits: u16,
}

fn u16_at(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

/// Decode a whole WAV file.
pub fn decode(bytes: &[u8]) -> Result<SampleBuffer, WavError> {
    if bytes.get(0..4) != Some(b"RIFF") || bytes.get(8..12) != Some(b"WAVE") {
        return Err(WavError::NotWave);
    }
    let mut format = None;
    let mut data: Option<&[u8]> = None;
    let mut at = 12;
    while let (Some(id), Some(size)) = (bytes.get(at..at + 4), u32_at(bytes, at + 4)) {
        let start = at + 8;
        // Past `usize` (a 16-bit system): longer than any file, so to its end.
        let size = usize::try_from(size).unwrap_or(usize::MAX);
        // A data chunk longer than the file (truncated download) keeps what is there.
        let end = start.saturating_add(size).min(bytes.len());
        let body = &bytes[start..end];
        match id {
            b"fmt " => format = Some(parse_format(body)?),
            b"data" => data = Some(body),
            _ => {}
        }
        at = end + (size & 1); // chunks are word-aligned
    }
    let format = format.ok_or(WavError::MissingChunk("fmt "))?;
    let data = data.ok_or(WavError::MissingChunk("data"))?;
    decode_samples(&format, data)
}

fn parse_format(body: &[u8]) -> Result<Format, WavError> {
    let truncated = || WavError::Unsupported("truncated fmt chunk".into());
    let mut code = u16_at(body, 0).ok_or_else(truncated)?;
    if code == FORMAT_EXTENSIBLE {
        code = u16_at(body, 24).ok_or_else(truncated)?; // first bytes of the sub-format GUID
    }
    Ok(Format {
        code,
        channels: usize::from(u16_at(body, 2).ok_or_else(truncated)?),
        sample_rate: u32_at(body, 4).ok_or_else(truncated)?,
        block_align: usize::from(u16_at(body, 12).ok_or_else(truncated)?),
        bits: u16_at(body, 14).ok_or_else(truncated)?,
    })
}

/// `sample`, or silence for one that is not a finite number: one of them alone
/// would spread to the whole mix through the effects and the master bus.
fn finite(sample: f32) -> f32 {
    if sample.is_finite() { sample } else { 0.0 }
}

fn decode_samples(format: &Format, data: &[u8]) -> Result<SampleBuffer, WavError> {
    let bytes_per_sample = usize::from(format.bits.div_ceil(8));
    let read: fn(&[u8]) -> f32 = match (format.code, format.bits) {
        (FORMAT_PCM, 8) => |b| (f32::from(b[0]) - 128.0) / 128.0,
        (FORMAT_PCM, 16) => |b| f32::from(i16::from_le_bytes([b[0], b[1]])) / 32_768.0,
        (FORMAT_PCM, 24) => |b| (i32::from_le_bytes([0, b[0], b[1], b[2]]) >> 8) as f32 / 8_388_608.0,
        (FORMAT_PCM, 32) => |b| i32::from_le_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0,
        (FORMAT_FLOAT, 32) => |b| finite(f32::from_le_bytes([b[0], b[1], b[2], b[3]])),
        (FORMAT_FLOAT, 64) => |b| finite(f64::from_le_bytes([b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7]]) as f32),
        (code, bits) => return Err(WavError::Unsupported(format!("format {code:#06x}, {bits} bits"))),
    };
    if format.channels == 0 || format.sample_rate == 0 || format.block_align != format.channels * bytes_per_sample {
        return Err(WavError::Unsupported("inconsistent fmt chunk".into()));
    }
    let frames = data.len() / format.block_align;
    let channel = |c: usize| -> Vec<f32> {
        (0..frames).map(|f| read(&data[f * format.block_align + c * bytes_per_sample..])).collect()
    };
    Ok(SampleBuffer::from_channels(channel(0), (format.channels >= 2).then(|| channel(1)), format.sample_rate))
}

/// The software that wrote an exported file, signed in its `ISFT` tag.
pub const SIGNATURE: &str = concat!("orDrumbox ", env!("CARGO_PKG_VERSION"));

/// A `LIST`/`INFO` chunk naming the software (`ISFT`): `SIGNATURE`,
/// zero-terminated and padded to an even length.
fn signature_chunk() -> Vec<u8> {
    let mut text = SIGNATURE.as_bytes().to_vec();
    text.push(0);
    let text_len = text.len() as u32;
    if text.len() % 2 == 1 {
        text.push(0);
    }
    let mut out = Vec::with_capacity(SIGNATURE_HEAD_BYTES + text.len());
    out.extend_from_slice(b"LIST");
    out.extend_from_slice(&(4 + 8 + text.len() as u32).to_le_bytes());
    out.extend_from_slice(b"INFOISFT");
    out.extend_from_slice(&text_len.to_le_bytes());
    out.extend_from_slice(&text);
    out
}

/// A stereo 16-bit PCM WAV file: samples clamped to ±1,
/// negative ones scaled by 32768 and positive ones by 32767, truncated.
/// It is signed by orDrumbox in a `LIST`/`INFO` chunk after the samples,
/// so the 44-byte header stays where readers expect it.
pub fn encode(left: &[f32], right: &[f32], sample_rate: u32) -> Result<Vec<u8>, WavError> {
    let frames = left.len().min(right.len());
    let signature = signature_chunk();
    let mut out = header(Encoding::Pcm16, 2, sample_rate, frames, signature.len())?;
    push_stereo(&mut out, &left[..frames], &right[..frames], pcm16);
    out.extend_from_slice(&signature);
    Ok(out)
}

/// A 16-bit PCM WAV file of `buffer`, mono or stereo as it is, at its sample
/// rate, unsigned: what a kit sample is saved as. Samples are converted as by
/// `encode`.
pub fn encode_pcm16(buffer: &SampleBuffer) -> Result<Vec<u8>, WavError> {
    encode_buffer(buffer, Encoding::Pcm16, pcm16)
}

/// A 32-bit float WAV of `buffer` (mono or stereo, its sample rate): what a
/// processed sample is saved as, without losing precision.
pub fn encode_float(buffer: &SampleBuffer) -> Result<Vec<u8>, WavError> {
    encode_buffer(buffer, Encoding::Float32, f32::to_le_bytes)
}

/// How the samples of a WAV file written are stored.
#[derive(Debug, Clone, Copy)]
enum Encoding {
    Pcm16,
    Float32,
}

impl Encoding {
    /// The format code and the bits of a sample.
    const fn format(self) -> (u16, u16) {
        match self {
            Self::Pcm16 => (FORMAT_PCM, 16),
            Self::Float32 => (FORMAT_FLOAT, 32),
        }
    }
}

/// The WAV file of `buffer` in `encoding`, each sample written by `bytes`.
fn encode_buffer<const N: usize>(
    buffer: &SampleBuffer,
    encoding: Encoding,
    bytes: impl Fn(f32) -> [u8; N],
) -> Result<Vec<u8>, WavError> {
    let Some(right) = buffer.right() else {
        let mut out = header(encoding, 1, buffer.sample_rate(), buffer.left().len(), 0)?;
        for &sample in buffer.left() {
            out.extend_from_slice(&bytes(sample));
        }
        return Ok(out);
    };
    let frames = buffer.left().len().min(right.len());
    let mut out = header(encoding, 2, buffer.sample_rate(), frames, 0)?;
    push_stereo(&mut out, &buffer.left()[..frames], &right[..frames], bytes);
    Ok(out)
}

/// The frames of `left` and `right` interleaved, each sample written by `bytes`.
fn push_stereo<const N: usize>(out: &mut Vec<u8>, left: &[f32], right: &[f32], bytes: impl Fn(f32) -> [u8; N]) {
    for (&l, &r) in left.iter().zip(right) {
        out.extend_from_slice(&bytes(l));
        out.extend_from_slice(&bytes(r));
    }
}

/// One 16-bit PCM sample: clamped to ±1, negative values scaled by 32768 and
/// positive ones by 32767, truncated.
fn pcm16(sample: f32) -> [u8; 2] {
    let s = f64::from(sample).clamp(-1.0, 1.0);
    let value = if s < 0.0 { s * 32768.0 } else { s * 32767.0 };
    (value.trunc() as i16).to_le_bytes()
}

/// The sizes of the `RIFF` and `data` chunks of a WAV file of `frames`
/// frames of `block` bytes, followed by `trailer_len` bytes of other chunks.
fn chunk_sizes(frames: usize, block: usize, trailer_len: usize) -> Result<(u32, u32), WavError> {
    let data_len = frames.checked_mul(block).ok_or(WavError::TooLong)?;
    let riff_len = data_len.checked_add(HEADER_BYTES - CHUNK_HEAD_BYTES + trailer_len).ok_or(WavError::TooLong)?;
    let too_long = |_| WavError::TooLong;
    Ok((u32::try_from(riff_len).map_err(too_long)?, u32::try_from(data_len).map_err(too_long)?))
}

/// The 44-byte header of a WAV file of `frames` frames in `encoding`,
/// followed by `trailer_len` bytes of other chunks; the samples come next. A
/// sample rate whose bytes a second a header cannot hold is refused.
fn header(
    encoding: Encoding,
    channels: u16,
    sample_rate: u32,
    frames: usize,
    trailer_len: usize,
) -> Result<Vec<u8>, WavError> {
    let (format, bits) = encoding.format();
    let block = channels * bits / 8;
    let (riff_len, data_len) = chunk_sizes(frames, usize::from(block), trailer_len)?;
    let byte_rate = sample_rate
        .checked_mul(u32::from(block))
        .ok_or_else(|| WavError::Unsupported(format!("sample rate {sample_rate} Hz")))?;
    let mut out = Vec::with_capacity(HEADER_BYTES + frames * usize::from(block) + trailer_len);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&format.to_le_bytes());
    out.extend_from_slice(&channels.to_le_bytes());
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&block.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    Ok(out)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A WAV file from its fmt fields and raw data (also used by other tests).
    pub(crate) fn wav(code: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let block = channels * bits.div_ceil(8);
        let mut out = Vec::new();
        out.extend(b"RIFF");
        out.extend(((4 + 8 + 16 + 8 + data.len() + 8 + 2) as u32).to_le_bytes());
        out.extend(b"WAVE");
        out.extend(b"LIST");
        out.extend(1u32.to_le_bytes());
        out.extend([0, 0]); // odd chunk + pad byte
        out.extend(b"fmt ");
        out.extend(16u32.to_le_bytes());
        out.extend(code.to_le_bytes());
        out.extend(channels.to_le_bytes());
        out.extend(rate.to_le_bytes());
        out.extend(rate.checked_mul(u32::from(block)).unwrap().to_le_bytes());
        out.extend(block.to_le_bytes());
        out.extend(bits.to_le_bytes());
        out.extend(b"data");
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(data);
        out
    }

    #[test]
    fn a_file_past_4_gib_is_refused_not_wrapped() {
        // The largest data a header holds, with the 36 bytes before it.
        let most = (u32::MAX as usize - 36) / 4;
        assert_eq!(chunk_sizes(most, 4, 0), Ok((u32::MAX - 3, (most * 4) as u32)));
        assert_eq!(chunk_sizes(most + 1, 4, 0), Err(WavError::TooLong));
        assert_eq!(chunk_sizes(most, 4, 8), Err(WavError::TooLong));
        assert_eq!(chunk_sizes(usize::MAX, 4, 0), Err(WavError::TooLong));
    }

    #[test]
    fn pcm_24_mono() {
        let data = [0x00, 0x00, 0x40, 0x00, 0x00, 0xC0, 0xFF, 0xFF, 0x7F];
        let buffer = decode(&wav(1, 1, 44_100, 24, &data)).unwrap();
        assert_eq!(buffer.left(), [0.5, -0.5, 1.0 - 1.0 / 8_388_608.0]);
        assert_eq!((buffer.right(), buffer.sample_rate()), (None, 44_100));
    }

    #[test]
    fn pcm_16_stereo_and_float() {
        let data: Vec<u8> = [16_384i16, -32_768, 0, 8_192].iter().flat_map(|s| s.to_le_bytes()).collect();
        let buffer = decode(&wav(1, 2, 48_000, 16, &data)).unwrap();
        assert_eq!(buffer.left(), [0.5, 0.0]);
        assert_eq!(buffer.right(), Some(&vec![-1.0, 0.25][..]));
        let data: Vec<u8> = [0.25f32, -1.0].iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(decode(&wav(3, 1, 8_000, 32, &data)).unwrap().left(), [0.25, -1.0]);
    }

    #[test]
    fn a_float_sample_that_is_not_finite_reads_as_silence() {
        let bad = [0.25, f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -1.0];
        let data: Vec<u8> = bad.iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(decode(&wav(3, 1, 8_000, 32, &data)).unwrap().left(), [0.25, 0.0, 0.0, 0.0, -1.0]);
        // 1e300 is finite as written, not as an f32.
        let data: Vec<u8> = [0.25, f64::NAN, 1e300].iter().flat_map(|s| s.to_le_bytes()).collect();
        assert_eq!(decode(&wav(3, 1, 8_000, 64, &data)).unwrap().left(), [0.25, 0.0, 0.0]);
    }

    #[test]
    fn a_sample_rate_past_what_a_header_holds_is_refused() {
        let buffer = SampleBuffer::from_channels(vec![0.0], Some(vec![0.0]), u32::MAX / 2);
        assert!(matches!(encode_pcm16(&buffer), Err(WavError::Unsupported(_))));
        assert!(matches!(encode_float(&buffer), Err(WavError::Unsupported(_))));
        assert!(matches!(encode(&[0.0], &[0.0], u32::MAX), Err(WavError::Unsupported(_))));
    }

    #[test]
    fn rejects_what_it_cannot_read() {
        assert_eq!(decode(b"nope"), Err(WavError::NotWave));
        assert!(matches!(decode(&wav(2, 1, 8_000, 4, &[0])), Err(WavError::Unsupported(_))));
        let mut no_data = wav(1, 1, 8_000, 16, &[]);
        no_data.truncate(no_data.len() - 8);
        assert_eq!(decode(&no_data), Err(WavError::MissingChunk("data")));
    }

    #[test]
    fn pcm_16_header_and_samples() {
        let bytes = encode(&[0.0, 1.0, -1.0], &[0.5, -0.5, 2.0], 44_100).unwrap();
        let signature_len = signature_chunk().len() as u8;
        #[rustfmt::skip]
        let header: [u8; 44] = [
            b'R', b'I', b'F', b'F', 48 + signature_len, 0, 0, 0, b'W', b'A', b'V', b'E',
            b'f', b'm', b't', b' ', 16, 0, 0, 0,
            1, 0, // PCM
            2, 0, // stereo
            0x44, 0xAC, 0, 0, // 44100 Hz
            0x10, 0xB1, 0x02, 0, // 176400 bytes a second
            4, 0, // block
            16, 0, // bits
            b'd', b'a', b't', b'a', 12, 0, 0, 0,
        ];
        assert_eq!(bytes[..44], header);
        let samples: Vec<i16> = bytes[44..56].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]])).collect();
        // Interleaved left, right; truncated toward zero, 2.0 clamped.
        assert_eq!(samples, [0, 16_383, 32_767, -16_384, -32_768, 32_767]);
        assert_eq!(
            encode(&[0.1, 0.2], &[0.3], 8_000).unwrap().len(),
            44 + 4 + usize::from(signature_len),
            "the shorter channel sets the length"
        );
    }

    #[test]
    fn pcm_16_is_signed_by_ordrumbox() {
        let bytes = encode(&[0.0], &[0.0], 8_000).unwrap();
        let chunk = &bytes[48..];
        assert_eq!(&chunk[..4], b"LIST");
        assert_eq!(u32::from_le_bytes(chunk[4..8].try_into().unwrap()) as usize, chunk.len() - 8);
        assert_eq!(&chunk[8..16], b"INFOISFT");
        let text_len = u32::from_le_bytes(chunk[16..20].try_into().unwrap()) as usize;
        assert_eq!(&chunk[20..20 + text_len], format!("{SIGNATURE}\0").as_bytes());
        assert!(SIGNATURE.starts_with("orDrumbox "));
        assert_eq!(chunk.len() % 2, 0, "chunks are word-aligned");
    }

    #[test]
    fn pcm_16_round_trip() {
        let left: Vec<f32> = (0..40).map(|i| (i as f32 * 0.7).sin() * 1.3).collect();
        let right: Vec<f32> = (0..40).map(|i| (i % 7) as f32 / 3.5 - 1.0).collect();
        let decoded = decode(&encode(&left, &right, 48_000).unwrap()).unwrap();
        let quantized = |channel: &[f32]| -> Vec<f32> {
            let level = |s: f32| {
                let s = s.clamp(-1.0, 1.0);
                if s < 0.0 { (s * 32_768.0).trunc() } else { (s * 32_767.0).trunc() }
            };
            channel.iter().map(|&s| level(s) / 32_768.0).collect()
        };
        assert_eq!(decoded.sample_rate(), 48_000);
        assert_eq!(decoded.left(), quantized(&left));
        assert_eq!(decoded.right(), Some(&quantized(&right)[..]));
        for (got, sent) in decoded.left().iter().zip(&left) {
            assert!((got - sent.clamp(-1.0, 1.0)).abs() <= 2.0 / 32_768.0);
        }
    }

    #[test]
    fn unsigned_pcm_16_keeps_its_channels() {
        let mono = SampleBuffer::mono(vec![0.5, -0.25, 0.0, -1.0], 44_100);
        let bytes = encode_pcm16(&mono).unwrap();
        assert_eq!(bytes.len(), 44 + 4 * 2);
        assert_eq!(decode(&bytes).unwrap(), SampleBuffer::mono(vec![16_383.0 / 32_768.0, -0.25, 0.0, -1.0], 44_100));
        let stereo = SampleBuffer::from_channels(vec![0.25, -0.5], Some(vec![-0.25, 0.0]), 48_000);
        let decoded = decode(&encode_pcm16(&stereo).unwrap()).unwrap();
        assert_eq!(decoded.right(), Some(&vec![-0.25, 0.0][..]));
        assert_eq!(decoded.sample_rate(), 48_000);
    }

    #[test]
    fn float_files_round_trip() {
        let mono = SampleBuffer::mono(vec![0.5, -0.25, 1.5e-7], 22_050);
        assert_eq!(decode(&encode_float(&mono).unwrap()).unwrap(), mono);
        let stereo = SampleBuffer::from_channels(vec![0.1, 0.2], Some(vec![-0.3, 0.4]), 48_000);
        assert_eq!(decode(&encode_float(&stereo).unwrap()).unwrap(), stereo);
    }

    #[test]
    fn samples_spaced_wider_than_they_are_long_are_refused() {
        // 24 bits kept in 4 bytes: the right channel was read a byte early.
        let mut bytes = wav(1, 2, 44_100, 24, &[0; 16]);
        let at = bytes.windows(4).position(|w| w == b"fmt ").unwrap() + 8 + 12;
        bytes[at..at + 2].copy_from_slice(&8u16.to_le_bytes());
        assert!(matches!(decode(&bytes), Err(WavError::Unsupported(_))));
    }
}

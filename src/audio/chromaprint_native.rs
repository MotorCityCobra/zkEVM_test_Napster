use std::{fs::File, path::Path};
use eyre::{eyre, Result};
use chromaprint_rust::Context;
use symphonia::core::{
    audio::{AudioBufferRef, SignalSpec},
    codecs::DecoderOptions,
    formats::FormatOptions,
    io::MediaSourceStream,
    meta::MetadataOptions,
    probe::Hint,
    sample::Sample,
};
use symphonia::default::{get_codecs, get_probe};

#[derive(Debug, Clone)]
pub struct Fingerprint {
    pub duration_secs: u32,
    pub fp_base64: String,
}

pub fn fingerprint_with_native(path: &Path) -> Result<Fingerprint> {
    let file = File::open(path)?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let hint = Hint::new();

    let probed = get_probe().format(&hint, mss, &FormatOptions::default(), &MetadataOptions::default())?;
    let mut format = probed.format;

    let track = format.tracks().iter()
        .find(|t| t.codec_params.sample_rate.is_some())
        .ok_or_else(|| eyre!("no decodable audio track"))?
        .clone();

    let mut decoder = get_codecs().make(&track.codec_params, &DecoderOptions::default())?;
    let sr = track.codec_params.sample_rate.ok_or_else(|| eyre!("missing sample_rate"))?;
    let ch = track.codec_params.channels.map(|c| c.count()).unwrap_or(1) as usize;

    let mut ctx = Context::default();
    ctx.start(sr as u32, ch as u16)?;

    let mut total_frames: u64 = 0;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(e) if e.is_eof() => break,
            Err(e) => return Err(e.into()),
        };

        let decoded = match decoder.decode(&packet) {
            Ok(b) => b,
            Err(e) if e.is_decode_error() => continue,
            Err(e) => return Err(e.into()),
        };

        match decoded {
            AudioBufferRef::U8(b)  => feed_i16(&mut ctx, b, &mut total_frames)?,
            AudioBufferRef::U16(b) => feed_i16(&mut ctx, b, &mut total_frames)?,
            AudioBufferRef::U24(b) => feed_i16(&mut ctx, b, &mut total_frames)?,
            AudioBufferRef::U32(b) => feed_i16(&mut ctx, b, &mut total_frames)?,
            AudioBufferRef::S8(b)  => feed_i16(&mut ctx, b, &mut total_frames)?,
            AudioBufferRef::S16(b) => feed_i16(&mut ctx, b, &mut total_frames)?,
            AudioBufferRef::S24(b) => feed_i16(&mut ctx, b, &mut total_frames)?,
            AudioBufferRef::S32(b) => feed_i16(&mut ctx, b, &mut total_frames)?,
            AudioBufferRef::F32(b) => feed_i16(&mut ctx, b, &mut total_frames)?,
            AudioBufferRef::F64(b) => feed_i16(&mut ctx, b, &mut total_frames)?,
        }
    }

    ctx.finish()?;
    let fp_b64 = ctx.get_fingerprint_base64()?.to_string();
    let duration_secs = (total_frames as f64 / sr as f64).round() as u32;

    Ok(Fingerprint { duration_secs, fp_base64: fp_b64 })
}

fn feed_i16<S: Sample>(
    ctx: &mut Context,
    buf: &symphonia::core::audio::AudioBuffer<S>,
    total_frames: &mut u64,
) -> Result<()> {
    let spec = SignalSpec::new(buf.spec().rate, buf.spec().channels);
    let mut tmp = symphonia::core::audio::SampleBuffer::<i16>::new(buf.capacity() as u64, spec);
    tmp.copy_interleaved_ref(buf);
    ctx.feed(tmp.samples())?;
    *total_frames += tmp.frames() as u64;
    Ok(())
}

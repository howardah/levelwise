use ebur128::{EbuR128, Mode};
use serde::Serialize;
use std::{fs::File, io::ErrorKind, path::Path};
use symphonia::core::{
    audio::{AudioBuffer, AudioBufferRef, Signal, SignalSpec},
    codecs::DecoderOptions,
    errors::Error as SymphoniaError,
    formats::FormatOptions,
    io::MediaSourceStream,
    meta::MetadataOptions,
    probe::Hint,
};

use crate::waveform::WaveformBuilder;

const WAVEFORM_BARS: usize = 160;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Analysis {
    /// `None` when the recording is silent or too short to pass the BS.1770 gate.
    integrated_lufs: Option<f64>,
    loudness_range: f64,
    true_peak_dbtp: f64,
    duration_seconds: f64,
    sample_rate: u32,
    channels: u32,
    /// Evenly spaced linear peaks, used to draw the seek bar without decoding the file again.
    waveform: Vec<f32>,
}

fn db(value: f64) -> f64 {
    if value <= 0.0 {
        -120.0
    } else {
        20.0 * value.log10()
    }
}

struct Measurement {
    meter: EbuR128,
    waveform: WaveformBuilder,
    spec: SignalSpec,
    frames: u64,
}

impl Measurement {
    fn new(spec: SignalSpec) -> Result<Self, String> {
        let channels = spec.channels.count() as u32;
        if channels == 0 || channels > 8 {
            return Err("Only audio files with 1 to 8 channels are supported".into());
        }
        let meter = EbuR128::new(channels, spec.rate, Mode::I | Mode::LRA | Mode::TRUE_PEAK)
            .map_err(|error| format!("Could not initialize loudness meter: {error}"))?;
        Ok(Self {
            meter,
            waveform: WaveformBuilder::default(),
            spec,
            frames: 0,
        })
    }

    fn add(&mut self, buffer: &AudioBuffer<f32>) -> Result<(), String> {
        let planes = buffer.planes();
        let planes = planes.planes();
        self.meter
            .add_frames_planar_f32(planes)
            .map_err(|error| format!("Loudness measurement failed: {error}"))?;
        self.waveform.add(planes);
        self.frames += buffer.frames() as u64;
        Ok(())
    }

    fn finish(self) -> Result<Analysis, String> {
        let integrated_lufs = self
            .meter
            .loudness_global()
            .map_err(|error| format!("Unable to calculate integrated loudness: {error}"))?;
        let channels = self.meter.channels();
        let true_peak = (0..channels)
            .map(|channel| self.meter.true_peak(channel).unwrap_or(0.0))
            .fold(0.0, f64::max);
        Ok(Analysis {
            integrated_lufs: integrated_lufs.is_finite().then_some(integrated_lufs),
            loudness_range: self.meter.loudness_range().unwrap_or(0.0),
            true_peak_dbtp: db(true_peak),
            duration_seconds: self.frames as f64 / f64::from(self.spec.rate),
            sample_rate: self.spec.rate,
            channels,
            waveform: self.waveform.finish(WAVEFORM_BARS),
        })
    }
}

/// Decode one local file and measure it with the ITU-R BS.1770 / EBU R128 algorithm.
pub(crate) fn measure_file(
    mut progress: impl FnMut(u8),
    is_cancelled: impl Fn() -> bool,
    path: &Path,
) -> Result<Analysis, String> {
    let file = File::open(path).map_err(|error| format!("Unable to open file: {error}"))?;
    let file_size = file.metadata().map(|metadata| metadata.len()).unwrap_or(0);
    let media_source = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(extension) = path.extension().and_then(|extension| extension.to_str()) {
        hint.with_extension(extension);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            media_source,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|error| format!("Unsupported audio file: {error}"))?;
    let mut format = probed.format;
    let track = format.default_track().ok_or("No audio track was found")?;
    let track_id = track.id;
    let total_frames = track.codec_params.n_frames.filter(|frames| *frames > 0);
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|error| format!("Unsupported audio codec: {error}"))?;

    // Some containers (notably M4A) only reveal their channel layout once a packet is decoded.
    let mut measurement: Option<Measurement> = None;
    // Most compressed formats decode to f32. Other formats reuse this conversion buffer.
    let mut converted: Option<AudioBuffer<f32>> = None;
    let mut bytes_read: u64 = 0;
    let mut last_progress = 0;

    loop {
        if is_cancelled() {
            return Err("Analysis cancelled".into());
        }
        let packet = match format.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(error)) if error.kind() == ErrorKind::UnexpectedEof => {
                break
            }
            Err(SymphoniaError::ResetRequired) => {
                return Err("This stream requires a decoder reset".into())
            }
            Err(error) => return Err(format!("Error reading audio data: {error}")),
        };
        if packet.track_id() != track_id {
            continue;
        }
        bytes_read += packet.buf().len() as u64;
        let decoded = match decoder.decode(&packet) {
            Ok(decoded) => decoded,
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(error) => return Err(format!("Error decoding audio: {error}")),
        };
        if decoded.frames() == 0 {
            continue;
        }

        let spec = *decoded.spec();
        let current = match &mut measurement {
            Some(current) if current.spec != spec => {
                return Err("The sample rate or channel layout changes mid-file".into())
            }
            Some(current) => current,
            None => measurement.insert(Measurement::new(spec)?),
        };
        match decoded {
            AudioBufferRef::F32(buffer) => current.add(&buffer)?,
            decoded => {
                if converted
                    .as_ref()
                    .is_none_or(|buffer| buffer.capacity() < decoded.capacity())
                {
                    converted = Some(AudioBuffer::new(decoded.capacity() as u64, spec));
                }
                let buffer = converted
                    .as_mut()
                    .expect("conversion buffer is initialized");
                decoded.convert(buffer);
                current.add(buffer)?;
            }
        }

        // Fall back to the compressed size when the container does not state its length.
        let (done, total) = match total_frames {
            Some(total_frames) => (current.frames, total_frames),
            None => (bytes_read, file_size.max(1)),
        };
        let percentage = (done.saturating_mul(100) / total).min(99) as u8;
        if percentage > last_progress {
            progress(percentage);
            last_progress = percentage;
        }
    }

    let analysis = measurement
        .ok_or("No audio could be decoded from this file")?
        .finish()?;
    progress(100);
    Ok(analysis)
}

#[cfg(test)]
mod tests {
    use super::{db, measure_file, Analysis, WAVEFORM_BARS};
    use std::{
        f32::consts::TAU,
        fs,
        path::{Path, PathBuf},
    };

    const RATE: u32 = 48_000;

    /// Writes a 16-bit stereo WAV that is removed when dropped.
    struct TestWav(PathBuf);

    impl TestWav {
        fn new(name: &str, seconds: u32, sample: impl Fn(u32) -> f32) -> Self {
            let path =
                std::env::temp_dir().join(format!("levelwise-{}-{name}", std::process::id()));
            let data: Vec<u8> = (0..RATE * seconds)
                .flat_map(|frame| {
                    let bytes = ((sample(frame) * 32_767.0) as i16).to_le_bytes();
                    [bytes[0], bytes[1], bytes[0], bytes[1]]
                })
                .collect();
            let mut wav = Vec::with_capacity(44 + data.len());
            wav.extend(b"RIFF");
            wav.extend((36 + data.len() as u32).to_le_bytes());
            wav.extend(b"WAVEfmt ");
            wav.extend(16_u32.to_le_bytes());
            wav.extend(1_u16.to_le_bytes());
            wav.extend(2_u16.to_le_bytes());
            wav.extend(RATE.to_le_bytes());
            wav.extend((RATE * 4).to_le_bytes());
            wav.extend(4_u16.to_le_bytes());
            wav.extend(16_u16.to_le_bytes());
            wav.extend(b"data");
            wav.extend((data.len() as u32).to_le_bytes());
            wav.extend(data);
            fs::write(&path, wav).expect("test audio is writable");
            Self(path)
        }
    }

    impl Drop for TestWav {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn measure(path: &Path) -> Result<Analysis, String> {
        measure_file(|_| {}, || false, path)
    }

    #[test]
    fn measures_a_reference_tone() {
        // EBU Tech 3341: a stereo 1 kHz sine peaking at -23 dBFS reads -23 LUFS.
        let amplitude = 10_f32.powf(-23.0 / 20.0);
        let wav = TestWav::new("tone.wav", 5, |frame| {
            amplitude * (TAU * 1_000.0 * frame as f32 / RATE as f32).sin()
        });
        let mut updates = Vec::new();
        let analysis = measure_file(|value| updates.push(value), || false, &wav.0).unwrap();
        assert!((analysis.integrated_lufs.unwrap() - -23.0).abs() < 0.1);
        assert!((analysis.true_peak_dbtp - -23.0).abs() < 0.2);
        assert_eq!(analysis.duration_seconds, 5.0);
        assert_eq!((analysis.sample_rate, analysis.channels), (RATE, 2));
        assert_eq!(analysis.waveform.len(), WAVEFORM_BARS);
        assert!(updates.is_sorted());
        assert_eq!(updates.last(), Some(&100));
    }

    #[test]
    fn silence_has_no_integrated_loudness() {
        let wav = TestWav::new("silence.wav", 1, |_| 0.0);
        assert_eq!(measure(&wav.0).unwrap().integrated_lufs, None);
    }

    #[test]
    fn measures_m4a_without_a_declared_channel_layout() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/tone.m4a");
        let analysis = measure(&path).unwrap();
        assert_eq!(analysis.channels, 2);
        assert!(analysis.integrated_lufs.is_some());
    }

    #[test]
    fn stops_when_cancelled() {
        let wav = TestWav::new("cancelled.wav", 1, |_| 0.0);
        let error = measure_file(|_| {}, || true, &wav.0).unwrap_err();
        assert_eq!(error, "Analysis cancelled");
    }

    #[test]
    fn decibels_have_a_safe_floor() {
        assert_eq!(db(0.0), -120.0);
        assert_eq!(db(-1.0), -120.0);
    }

    #[test]
    fn converts_linear_amplitude_to_decibels() {
        assert!((db(1.0) - 0.0).abs() < f64::EPSILON);
        assert!((db(0.5) - -6.020_599_913).abs() < 1e-9);
    }

    #[test]
    fn missing_files_return_a_useful_error() {
        let error = measure(Path::new("definitely-not-an-audio-file.wav"))
            .expect_err("a missing file should fail");
        assert!(error.starts_with("Unable to open file:"));
    }
}

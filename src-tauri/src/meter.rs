use crate::waveform::WaveformBuilder;
use ebur128::{Channel, EbuR128, Mode};
use std::{
    sync::{
        mpsc::{sync_channel, Receiver, SyncSender},
        Arc, Mutex,
    },
    thread::{self, JoinHandle},
};

const BLOCK_FRAMES: usize = 32_768;
/// Frames repeated from the previous block. This covers the longest true peak filter (24 frames),
/// so that blocks measured separately give exactly the peak of one continuous measurement.
const CONTEXT_FRAMES: usize = 32;
/// Blocks waiting per stage, which bounds memory use when decoding outpaces measuring.
const QUEUED_BLOCKS: usize = 4;
/// True peak detection is the most expensive stage.
const PEAK_THREADS: usize = 2;

pub(crate) struct Levels {
    pub(crate) integrated_lufs: f64,
    pub(crate) loudness_range: f64,
    /// Linear, not dB.
    pub(crate) true_peak: f64,
    pub(crate) waveform: WaveformBuilder,
}

/// One buffer per channel, starting with `context` frames that were already measured.
struct Block {
    planes: Vec<Vec<f32>>,
    context: usize,
}

impl Block {
    fn new(channels: usize) -> Self {
        Self {
            planes: vec![Vec::with_capacity(CONTEXT_FRAMES + BLOCK_FRAMES); channels],
            context: 0,
        }
    }

    fn frames(&self) -> usize {
        self.planes[0].len() - self.context
    }

    fn new_frames(&self) -> Vec<&[f32]> {
        self.planes.iter().map(|p| &p[self.context..]).collect()
    }

    fn context_frames(&self) -> Vec<&[f32]> {
        self.planes.iter().map(|p| &p[..self.context]).collect()
    }

    /// An empty block that continues where this one ends.
    fn next(&self) -> Self {
        let mut next = Self::new(self.planes.len());
        for (next_plane, plane) in next.planes.iter_mut().zip(&self.planes) {
            next_plane.extend(&plane[plane.len().saturating_sub(CONTEXT_FRAMES)..]);
        }
        next.context = next.planes[0].len();
        next
    }
}

type LoudnessResult = Result<(EbuR128, WaveformBuilder), ebur128::Error>;

/// Measures loudness and true peak on background threads while the caller keeps decoding.
pub(crate) struct ParallelMeter {
    block: Block,
    loudness_sender: SyncSender<Arc<Block>>,
    peak_sender: SyncSender<Arc<Block>>,
    loudness: JoinHandle<LoudnessResult>,
    peaks: Vec<JoinHandle<Result<f64, ebur128::Error>>>,
}

impl ParallelMeter {
    pub(crate) fn new(channels: u32, sample_rate: u32) -> Result<Self, String> {
        let describe = |error| format!("Could not initialize loudness meter: {error}");
        let meter = EbuR128::new(channels, sample_rate, Mode::I | Mode::LRA).map_err(describe)?;
        let (loudness_sender, blocks) = sync_channel(QUEUED_BLOCKS);
        let loudness = thread::spawn(move || measure_loudness(meter, &blocks));

        let (peak_sender, blocks) = sync_channel(QUEUED_BLOCKS);
        let blocks = Arc::new(Mutex::new(blocks));
        let peaks = (0..PEAK_THREADS)
            .map(|_| {
                let mut meter = EbuR128::new(channels, sample_rate, Mode::TRUE_PEAK)?;
                // Unused channels skip the loudness filters, but still have their peaks measured.
                meter.set_channel_map(&vec![Channel::Unused; channels as usize])?;
                let blocks = Arc::clone(&blocks);
                Ok(thread::spawn(move || measure_true_peak(meter, &blocks)))
            })
            .collect::<Result<_, _>>()
            .map_err(describe)?;

        Ok(Self {
            block: Block::new(channels as usize),
            loudness_sender,
            peak_sender,
            loudness,
            peaks,
        })
    }

    pub(crate) fn add(&mut self, planes: &[&[f32]]) -> Result<(), String> {
        let frames = planes[0].len();
        let mut start = 0;
        while start < frames {
            let end = frames.min(start + BLOCK_FRAMES - self.block.frames());
            for (target, plane) in self.block.planes.iter_mut().zip(planes) {
                target.extend_from_slice(&plane[start..end]);
            }
            start = end;
            if self.block.frames() == BLOCK_FRAMES {
                self.send_block()?;
            }
        }
        Ok(())
    }

    fn send_block(&mut self) -> Result<(), String> {
        let next = self.block.next();
        let block = Arc::new(std::mem::replace(&mut self.block, next));
        self.loudness_sender
            .send(Arc::clone(&block))
            .and_then(|()| self.peak_sender.send(block))
            .map_err(|_| "Loudness measurement stopped unexpectedly".into())
    }

    pub(crate) fn finish(mut self) -> Result<Levels, String> {
        let describe = |error| format!("Loudness measurement failed: {error}");
        let crashed = |_| String::from("Loudness measurement stopped unexpectedly");
        if self.block.frames() > 0 {
            self.send_block()?;
        }
        // Closing the queues lets the threads finish.
        drop(self.loudness_sender);
        drop(self.peak_sender);

        let (meter, waveform) = self.loudness.join().map_err(crashed)?.map_err(describe)?;
        let mut true_peak = 0.0_f64;
        for peak in self.peaks {
            true_peak = true_peak.max(peak.join().map_err(crashed)?.map_err(describe)?);
        }
        Ok(Levels {
            integrated_lufs: meter.loudness_global().map_err(describe)?,
            loudness_range: meter.loudness_range().map_err(describe)?,
            true_peak,
            waveform,
        })
    }
}

fn measure_loudness(mut meter: EbuR128, blocks: &Receiver<Arc<Block>>) -> LoudnessResult {
    let mut waveform = WaveformBuilder::default();
    for block in blocks {
        let frames = block.new_frames();
        meter.add_frames_planar_f32(&frames)?;
        waveform.add(&frames);
    }
    Ok((meter, waveform))
}

/// Returns once the block is taken, so the lock is not held while measuring it.
fn next_block(blocks: &Mutex<Receiver<Arc<Block>>>) -> Option<Arc<Block>> {
    blocks.lock().ok()?.recv().ok()
}

fn measure_true_peak(
    mut meter: EbuR128,
    blocks: &Mutex<Receiver<Arc<Block>>>,
) -> Result<f64, ebur128::Error> {
    while let Some(block) = next_block(blocks) {
        if block.context > 0 {
            meter.seed_frames_planar_f32(&block.context_frames())?;
        }
        meter.add_frames_planar_f32(&block.new_frames())?;
    }
    (0..meter.channels()).try_fold(0.0, |peak: f64, channel| {
        Ok(peak.max(meter.true_peak(channel)?))
    })
}

#[cfg(test)]
mod tests {
    use super::{ParallelMeter, BLOCK_FRAMES};
    use ebur128::{EbuR128, Mode};

    /// Noise whose level changes slowly, from a fixed linear congruential generator.
    fn noise(mut seed: u32, frames: usize) -> Vec<f32> {
        (0..frames)
            .map(|frame| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let level = 0.5 + 0.4 * (frame as f32 / 90_000.0).sin();
                level * (seed as f32 / u32::MAX as f32 * 2.0 - 1.0)
            })
            .collect()
    }

    fn assert_matches_single_meter(channels: usize, rate: u32, peak_frame: Option<usize>) {
        let frames = BLOCK_FRAMES * 9 + 4_321;
        let mut planes: Vec<_> = (0..channels as u32).map(|c| noise(c + 1, frames)).collect();
        if let Some(frame) = peak_frame {
            // Two equal samples at a block border create an intersample peak across it.
            planes[channels - 1][frame - 1] = 1.0;
            planes[channels - 1][frame] = 1.0;
        }
        let mut single =
            EbuR128::new(channels as u32, rate, Mode::I | Mode::LRA | Mode::TRUE_PEAK).unwrap();
        let mut parallel = ParallelMeter::new(channels as u32, rate).unwrap();
        for start in (0..frames).step_by(1_152) {
            let end = frames.min(start + 1_152);
            let packet: Vec<_> = planes.iter().map(|plane| &plane[start..end]).collect();
            single.add_frames_planar_f32(&packet).unwrap();
            parallel.add(&packet).unwrap();
        }
        let levels = parallel.finish().unwrap();
        let true_peak = (0..channels as u32)
            .map(|channel| single.true_peak(channel).unwrap())
            .fold(0.0, f64::max);
        assert_eq!(levels.true_peak, true_peak);
        // On some CPUs the filters round tiny values at the end of every call, so allow for that.
        let loudness = single.loudness_global().unwrap();
        assert!((levels.integrated_lufs - loudness).abs() < 1e-9);
        assert!((levels.loudness_range - single.loudness_range().unwrap()).abs() < 1e-9);
    }

    #[test]
    fn matches_a_single_meter_exactly() {
        assert_matches_single_meter(2, 44_100, None);
        assert_matches_single_meter(1, 96_000, None);
        assert_matches_single_meter(6, 48_000, None);
        assert_matches_single_meter(2, 192_000, None);
    }

    #[test]
    fn finds_intersample_peaks_between_blocks() {
        assert_matches_single_meter(2, 44_100, Some(BLOCK_FRAMES));
        assert_matches_single_meter(2, 96_000, Some(BLOCK_FRAMES * 4));
    }
}

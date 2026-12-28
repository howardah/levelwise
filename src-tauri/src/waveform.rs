/// Collects a peak overview of a stream of unknown length in constant memory.
///
/// Peaks start out covering a few frames each. Whenever the buffer fills up, neighbours are merged
/// so that every peak covers twice as many frames.
pub(crate) struct WaveformBuilder {
    peaks: Vec<f32>,
    frames_per_peak: usize,
    current_peak: f32,
    current_frames: usize,
}

const MAX_PEAKS: usize = 8192;

impl Default for WaveformBuilder {
    fn default() -> Self {
        Self {
            peaks: Vec::with_capacity(MAX_PEAKS),
            frames_per_peak: 32,
            current_peak: 0.0,
            current_frames: 0,
        }
    }
}

impl WaveformBuilder {
    pub(crate) fn add(&mut self, planes: &[&[f32]]) {
        let frames = planes.first().map_or(0, |plane| plane.len());
        let mut start = 0;
        while start < frames {
            let end = frames.min(start + self.frames_per_peak - self.current_frames);
            for plane in planes {
                self.current_peak = plane[start..end]
                    .iter()
                    .fold(self.current_peak, |peak, sample| peak.max(sample.abs()));
            }
            self.current_frames += end - start;
            start = end;
            if self.current_frames == self.frames_per_peak {
                self.push_current();
            }
        }
    }

    fn push_current(&mut self) {
        self.peaks.push(self.current_peak);
        self.current_peak = 0.0;
        self.current_frames = 0;
        if self.peaks.len() == MAX_PEAKS {
            for index in 0..MAX_PEAKS / 2 {
                self.peaks[index] = self.peaks[index * 2].max(self.peaks[index * 2 + 1]);
            }
            self.peaks.truncate(MAX_PEAKS / 2);
            self.frames_per_peak *= 2;
        }
    }

    /// Resample the collected peaks to exactly `bars` values.
    pub(crate) fn finish(mut self, bars: usize) -> Vec<f32> {
        if self.current_frames > 0 {
            self.push_current();
        }
        let count = self.peaks.len();
        if count == 0 {
            return vec![0.0; bars];
        }
        (0..bars)
            .map(|bar| {
                let start = bar * count / bars;
                let end = ((bar + 1) * count / bars).max(start + 1);
                // JSON cannot represent infinity, which float files may contain.
                self.peaks[start..end]
                    .iter()
                    .fold(0.0_f32, |peak, value| peak.max(*value))
                    .min(f32::MAX)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{WaveformBuilder, MAX_PEAKS};

    #[test]
    fn keeps_the_position_of_peaks_in_long_streams() {
        let mut builder = WaveformBuilder::default();
        let quiet = vec![0.1_f32; 1000];
        let loud = vec![-0.9_f32; 1000];
        for block in 0..4000 {
            let samples = if block < 2000 { &quiet } else { &loud };
            builder.add(&[samples, &quiet]);
        }
        assert!(builder.peaks.len() < MAX_PEAKS);
        assert_eq!(builder.finish(4), [0.1, 0.1, 0.9, 0.9]);
    }

    #[test]
    fn handles_streams_shorter_than_the_bar_count() {
        let mut builder = WaveformBuilder::default();
        builder.add(&[&[0.5; 10]]);
        assert_eq!(builder.finish(3), [0.5; 3]);
        assert_eq!(WaveformBuilder::default().finish(2), [0.0; 2]);
    }
}

//! Real-time FFT audio spectrum analyzer powered by `rustfft`.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex;
use serde::{Deserialize, Serialize};
use std::f32::consts::PI;

/// Smoothed frequency spectrum frame shared with both Widgets and Live Wallpapers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SpectrumFrame {
    /// Normalized frequency bands (0.0–1.0), logarithmically spaced.
    pub bands: Vec<f32>,
    /// Low-frequency bass energy (0.0–1.0).
    pub bass: f32,
    /// Mid-frequency energy (0.0–1.0).
    pub mid: f32,
    /// High-frequency treble energy (0.0–1.0).
    pub treble: f32,
    /// Overall peak level (0.0–1.0).
    pub peak: f32,
}

/// Real-time Hann-windowed FFT analyzer with attack/decay smoothing.
pub struct AudioSpectrumAnalyzer {
    fft_size: usize,
    band_count: usize,
    sample_rate: f32,
    planner: FftPlanner<f32>,
    window: Vec<f32>,
    smoothed: Vec<f32>,
    attack: f32,
    decay: f32,
}

impl std::fmt::Debug for AudioSpectrumAnalyzer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioSpectrumAnalyzer")
            .field("fft_size", &self.fft_size)
            .field("band_count", &self.band_count)
            .field("sample_rate", &self.sample_rate)
            .finish()
    }
}

impl AudioSpectrumAnalyzer {
    /// Creates an FFT analyzer (e.g., `fft_size = 1024`, `band_count = 32`, `sample_rate = 48_000.0`).
    #[must_use]
    pub fn new(fft_size: usize, band_count: usize, sample_rate: f32) -> Self {
        let size = fft_size.next_power_of_two().max(64);
        let bands = band_count.clamp(4, 128);
        let window: Vec<f32> = (0..size)
            .map(|i| 0.5 * (1.0 - (2.0 * PI * i as f32 / (size - 1) as f32).cos()))
            .collect();
        Self {
            fft_size: size,
            band_count: bands,
            sample_rate: sample_rate.max(8_000.0),
            planner: FftPlanner::new(),
            window,
            smoothed: vec![0.0; bands],
            attack: 0.65,
            decay: 0.18,
        }
    }

    /// Computes normalized spectrum bands from mono PCM audio samples (`-1.0..=1.0`).
    pub fn analyze(&mut self, samples: &[f32]) -> SpectrumFrame {
        let mut buffer: Vec<Complex<f32>> = Vec::with_capacity(self.fft_size);
        for (i, &w) in self.window.iter().enumerate().take(self.fft_size) {
            let s = samples.get(i).copied().unwrap_or(0.0) * w;
            buffer.push(Complex { re: s, im: 0.0 });
        }

        let fft = self.planner.plan_fft_forward(self.fft_size);
        fft.process(&mut buffer);

        let nyquist_bins = self.fft_size / 2;
        let min_freq = 32.0_f32;
        let max_freq = (self.sample_rate * 0.45).min(16_000.0);
        let log_min = min_freq.ln();
        let log_max = max_freq.ln();

        let mut bands = vec![0.0_f32; self.band_count];
        for (b, slot) in bands.iter_mut().enumerate() {
            let t0 = b as f32 / self.band_count as f32;
            let t1 = (b + 1) as f32 / self.band_count as f32;
            let f0 = (log_min + (log_max - log_min) * t0).exp();
            let f1 = (log_min + (log_max - log_min) * t1).exp();
            let bin0 = ((f0 * self.fft_size as f32) / self.sample_rate) as usize;
            let bin1 = (((f1 * self.fft_size as f32) / self.sample_rate).ceil() as usize)
                .max(bin0 + 1)
                .min(nyquist_bins);

            let mut sum = 0.0_f32;
            let mut count = 0usize;
            for c in &buffer[bin0.min(nyquist_bins.saturating_sub(1))..bin1] {
                sum += c.norm() / (self.fft_size as f32 * 0.25);
                count += 1;
            }
            let raw = if count > 0 {
                (sum / count as f32).sqrt().clamp(0.0, 1.0)
            } else {
                0.0
            };
            let prev = self.smoothed[b];
            let next = if raw > prev {
                prev + (raw - prev) * self.attack
            } else {
                prev + (raw - prev) * self.decay
            };
            self.smoothed[b] = next;
            *slot = next;
        }

        let third = (self.band_count / 3).max(1);
        let bass = avg(&bands[..third]);
        let mid = avg(&bands[third..(third * 2).min(self.band_count)]);
        let treble = avg(&bands[(third * 2).min(self.band_count)..]);
        let peak = bands.iter().copied().fold(0.0_f32, f32::max);

        SpectrumFrame {
            bands,
            bass,
            mid,
            treble,
            peak,
        }
    }
}

fn avg(slice: &[f32]) -> f32 {
    if slice.is_empty() {
        return 0.0;
    }
    slice.iter().sum::<f32>() / slice.len() as f32
}

/// Generates a synthetic harmonic demo waveform for visualizer previews.
#[must_use]
pub fn generate_demo_samples(count: usize, phase_secs: f32, sample_rate: f32) -> Vec<f32> {
    (0..count)
        .map(|i| {
            let t = phase_secs + i as f32 / sample_rate.max(1.0);
            let sub = (2.0 * PI * 68.0 * t).sin() * (0.5 + 0.5 * (t * 2.1).sin());
            let mid = (2.0 * PI * 420.0 * t).sin() * 0.35 * (0.5 + 0.5 * (t * 1.3).cos());
            let air = (2.0 * PI * 3200.0 * t).sin() * 0.18 * (0.5 + 0.5 * (t * 4.0).sin());
            (sub * 0.55 + mid + air).clamp(-1.0, 1.0)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fft_detects_energy_in_synthetic_signal() {
        let mut analyzer = AudioSpectrumAnalyzer::new(512, 16, 48_000.0);
        let samples = generate_demo_samples(512, 0.25, 48_000.0);
        let frame = analyzer.analyze(&samples);
        assert_eq!(frame.bands.len(), 16);
        assert!(frame.peak > 0.05);
        assert!(frame.bass > 0.0);
    }
}

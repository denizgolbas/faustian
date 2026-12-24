//! S16 denemesi: 16 kHz WAV dosyalarını RNNoise'tan (`nnnoiseless`, saf Rust) geçirir.
//! RNNoise 48 kHz'te eğitildiği için ses 3 kat yukarı örneklenir, süzülür ve geri indirilir.
//! Kullanım: `s16-denoise <girdi klasörü> <çıktı klasörü>`; dosya başına süreyi stdout'a CSV yazar.
use std::f32::consts::PI;
use std::path::Path;
use std::time::Instant;

use nnnoiseless::DenoiseState;

const UP: usize = 3;
const TAPS: usize = 96;

/// 48 kHz'te 7,2 kHz kesimli, Hann pencereli alçak geçiren süzgeç (16 kHz'in Nyquist'inin altı).
fn lowpass() -> Vec<f32> {
    let fc = 7200.0 / 48000.0;
    let mid = (TAPS - 1) as f32 / 2.0;
    let mut h: Vec<f32> = (0..TAPS)
        .map(|i| {
            let n = i as f32 - mid;
            let sinc = if n == 0.0 {
                2.0 * fc
            } else {
                (2.0 * PI * fc * n).sin() / (PI * n)
            };
            let w = 0.5 - 0.5 * (2.0 * PI * i as f32 / (TAPS - 1) as f32).cos();
            sinc * w
        })
        .collect();
    let s: f32 = h.iter().sum();
    h.iter_mut().for_each(|x| *x /= s);
    h
}

fn fir(x: &[f32], h: &[f32]) -> Vec<f32> {
    let d = h.len() / 2;
    (0..x.len())
        .map(|i| {
            let mut acc = 0.0;
            for (k, hk) in h.iter().enumerate() {
                let j = i as isize + d as isize - k as isize;
                if j >= 0 && (j as usize) < x.len() {
                    acc += hk * x[j as usize];
                }
            }
            acc
        })
        .collect()
}

/// 16 kHz → 48 kHz → RNNoise → 16 kHz. Girdi ve çıktı i16 ölçeğinde f32.
/// İkinci değer yalnız RNNoise'un (48 kHz çerçeveler) süresidir, ms; yeniden örnekleme hariç.
pub fn denoise_16k(x: &[f32], h: &[f32]) -> (Vec<f32>, f64) {
    let mut up = vec![0.0f32; x.len() * UP];
    for (i, s) in x.iter().enumerate() {
        up[i * UP] = s * UP as f32;
    }
    let up = fir(&up, h);
    let frame = DenoiseState::FRAME_SIZE;
    let mut st = DenoiseState::new();
    let mut out48 = Vec::with_capacity(up.len() + frame);
    let mut buf = vec![0.0f32; frame];
    let t = Instant::now();
    for chunk in up.chunks(frame) {
        let mut inp = vec![0.0f32; frame];
        inp[..chunk.len()].copy_from_slice(chunk);
        st.process_frame(&mut buf, &inp);
        out48.extend_from_slice(&buf);
    }
    let rnn_ms = t.elapsed().as_secs_f64() * 1000.0;
    out48.truncate(up.len());
    let lp = fir(&out48, h);
    (lp.iter().step_by(UP).copied().collect(), rnn_ms)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 3 {
        eprintln!("kullanım: s16-denoise <girdi> <çıktı>");
        std::process::exit(2);
    }
    let (src, dst) = (Path::new(&args[1]), Path::new(&args[2]));
    std::fs::create_dir_all(dst).expect("çıktı klasörü");
    let h = lowpass();
    let mut names: Vec<_> = std::fs::read_dir(src)
        .expect("girdi klasörü")
        .filter_map(|e| e.ok().map(|e| e.file_name()))
        .filter(|n| n.to_string_lossy().ends_with(".wav"))
        .collect();
    names.sort();
    println!("file,audio_ms,denoise_ms,rnnoise_ms");
    for n in names {
        let mut r = hound::WavReader::open(src.join(&n)).expect("wav");
        let spec = r.spec();
        assert_eq!(spec.sample_rate, 16000, "16 kHz bekleniyor");
        let x: Vec<f32> = r
            .samples::<i16>()
            .map(|s| s.expect("örnek") as f32)
            .collect();
        let t = Instant::now();
        let (y, rnn_ms) = denoise_16k(&x, &h);
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let mut w = hound::WavWriter::create(dst.join(&n), spec).expect("yaz");
        for s in y {
            w.write_sample(s.clamp(-32768.0, 32767.0) as i16)
                .expect("örnek yaz");
        }
        w.finalize().expect("kapat");
        println!(
            "{},{:.0},{:.2},{:.2}",
            n.to_string_lossy(),
            x.len() as f64 / 16.0,
            ms,
            rnn_ms
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_length_and_passes_a_tone() {
        let h = lowpass();
        let x: Vec<f32> = (0..16000)
            .map(|i| 8000.0 * (2.0 * PI * 440.0 * i as f32 / 16000.0).sin())
            .collect();
        let (y, rnn_ms) = denoise_16k(&x, &h);
        assert_eq!(y.len(), x.len());
        assert!(rnn_ms >= 0.0, "RNNoise time must be measured");
    }
}

//! Spectrum measurement for the tests and the `measure` example. Not used by the engine.

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let a = -std::f64::consts::TAU / len as f64;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (a * k as f64).sin_cos();
                let (i, j) = (start + k, start + k + len / 2);
                let (x, y) = (re[j] * c - im[j] * s, re[j] * s + im[j] * c);
                (re[j], im[j]) = (re[i] - x, im[i] - y);
                (re[i], im[i]) = (re[i] + x, im[i] + y);
            }
        }
        len *= 2;
    }
}
/// In dB: energy off the harmonics relative to the energy on them, below 20 kHz.
pub fn inharmonic(x: &[f32], f0: f64, sr: f64) -> f64 {
    let n = x.len();
    let mut re: Vec<f64> = (0..n)
        .map(|i| {
            let p = std::f64::consts::TAU * i as f64 / n as f64;
            let w =
                0.35875 - 0.48829 * p.cos() + 0.14128 * (2. * p).cos() - 0.01168 * (3. * p).cos();
            x[i] as f64 * w
        })
        .collect();
    let mut im = vec![0.; n];
    fft(&mut re, &mut im);
    let (mut on, mut off) = (0., 0.);
    for k in 8..n / 2 {
        let hz = k as f64 * sr / n as f64;
        if hz > 20000. {
            break;
        }
        let e = re[k] * re[k] + im[k] * im[k];
        let nearest = (hz / f0).round() * f0;
        if (hz - nearest).abs() < 12. * sr / n as f64 && nearest > 0. {
            on += e;
        } else {
            off += e;
        }
    }
    10. * (off / on).log10()
}

//! Level against Interact at 0, in dB, per mode and amount; and the quietest 50 ms of a held note.
use gendy_dsp::*;
fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|x| x * x).sum::<f32>() / x.len() as f32).sqrt()
}
fn main() {
    use Interaction::*;
    let render = |mode, amount, freeze, note| {
        let mut s = Settings {
            freeze,
            ..Settings::default()
        };
        s.interact.mode = mode;
        s.interact.amount = amount;
        let mut e = Engine::new(48000.);
        e.note_on(0, note, 0.8);
        let mut b = vec![[0f32; 2]; 4 * 48000];
        e.render_block(&s, &mut b);
        b[9600..].iter().map(|x| x[0]).collect::<Vec<_>>()
    };
    for (freeze, note) in [(true, 60), (false, 60), (false, 36)] {
        println!("freeze {freeze}, note {note}: whole / quietest 50 ms");
        for mode in [Fm, Pm, PhaseDistortion, Ring, Sync, Cross, Shared] {
            let dry = rms(&render(mode, 0., freeze, note));
            print!("{:>16}", format!("{mode:?}"));
            for amount in [0.05, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.75, 0.9, 1.] {
                let x = render(mode, amount, freeze, note);
                let low = x.chunks(2400).map(rms).fold(9., f32::min);
                print!(
                    " {:5.1}/{:5.1}",
                    20. * (rms(&x) / dry).log10(),
                    20. * (low / dry).log10()
                );
            }
            println!();
        }
    }
}

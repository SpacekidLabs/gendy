//! Prints a hash of the factory sounds, to compare the copy with the original.
use gendy_dsp::*;
fn main() {
    for k in 0..11 {
        let s = factory_preset(k);
        let mut e = Engine::new(48000.);
        let mut h = 1u64;
        let mut b = [[0f32; 2]; 64];
        for block in 0..3000 {
            if block == 10 {
                for n in [40, 52, 59] {
                    e.note_on(0, n, 0.8)
                }
            }
            if block == 2000 {
                for n in [40, 52, 59] {
                    e.note_off(0, n)
                }
            }
            e.render_block(&s, &mut b);
            for f in b {
                for x in f {
                    h = h.rotate_left(5) ^ x.to_bits() as u64;
                    h = h.wrapping_mul(0x9e3779b97f4a7c15);
                }
            }
        }
        println!("{k} {h:x}");
    }
}

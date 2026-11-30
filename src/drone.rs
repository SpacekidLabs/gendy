//! The pitch the drone holds: the last note played before it was switched on.
use nih_plug::params::persist::PersistentField;
use std::sync::atomic::{AtomicU32, Ordering};

/// C3, when nothing has been played yet.
pub const DEFAULT_NOTE: u8 = 48;

/// A note and its MIDI channel (MTS-ESP tunings can differ per channel). Saved with the
/// session, and written on the audio thread without a lock.
pub struct DronePitch(AtomicU32);
impl Default for DronePitch {
    fn default() -> Self {
        Self(AtomicU32::new(DEFAULT_NOTE as u32))
    }
}
impl DronePitch {
    /// Channel and note.
    pub fn get(&self) -> (u8, u8) {
        let value = self.0.load(Ordering::Relaxed);
        ((value >> 7) as u8 & 15, value as u8 & 127)
    }
    /// A note was played. While the drone sounds it keeps its pitch, so you can play over it.
    pub fn played(&self, channel: u8, note: u8, drone_on: bool) {
        if !drone_on && channel < 16 && note < 128 {
            self.0
                .store((channel as u32) << 7 | note as u32, Ordering::Relaxed);
        }
    }
}
impl PersistentField<'_, u32> for DronePitch {
    fn set(&self, new_value: u32) {
        self.0.store(new_value & 0x7ff, Ordering::Relaxed);
    }
    fn map<F, R>(&self, f: F) -> R
    where
        F: Fn(&u32) -> R,
    {
        f(&self.0.load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::GendyParams;
    use nih_plug::prelude::Params;
    #[test]
    fn holds_the_last_note_and_c3_before_any() {
        let p = DronePitch::default();
        assert_eq!(p.get(), (0, 48));
        p.played(3, 64, false);
        p.played(15, 127, false);
        assert_eq!(p.get(), (15, 127));
        // Playing over the drone doesn't move it; after it stops, notes count again.
        p.played(0, 40, true);
        assert_eq!(p.get(), (15, 127));
        p.played(0, 40, false);
        assert_eq!(p.get(), (0, 40));
        p.played(16, 60, false);
        p.played(0, 200, false);
        assert_eq!(p.get(), (0, 40));
    }
    #[test]
    fn the_pitch_is_saved_with_the_session() {
        let a = GendyParams::default();
        a.drone_pitch.played(2, 71, false);
        let fields = a.serialize_fields();
        let b = GendyParams::default();
        b.deserialize_fields(&fields);
        assert_eq!(b.drone_pitch.get(), (2, 71));
    }
}

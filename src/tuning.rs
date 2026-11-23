//! Exclusive ownership of the official ODDSound client. All queries run on the
//! processing thread; construction/destruction (and dynamic loading) do not.
use std::{
    ffi::{c_char, c_void},
    ptr::NonNull,
};
unsafe extern "C" {
    fn MTS_RegisterClient() -> *mut c_void;
    fn MTS_DeregisterClient(client: *mut c_void);
    fn MTS_HasMaster(client: *mut c_void) -> bool;
    fn MTS_ShouldFilterNote(client: *mut c_void, note: c_char, channel: i8) -> bool;
    fn MTS_NoteToFrequency(client: *mut c_void, note: c_char, channel: i8) -> f64;
}
pub struct MtsClient(Option<NonNull<c_void>>);
// SAFETY: The client has no thread affinity and has exactly one owner. Queries
// require &mut self, preventing concurrent use. The editor only reads atomics.
unsafe impl Send for MtsClient {}
impl MtsClient {
    pub fn new() -> Self {
        // SAFETY: Official API returns an owned opaque client; Drop releases it.
        Self(NonNull::new(unsafe { MTS_RegisterClient() }))
    }
    pub fn connected(&mut self) -> bool {
        self.0.is_some_and(|c| unsafe { MTS_HasMaster(c.as_ptr()) })
    }
    pub fn frequency(&mut self, note: u8, channel: u8, enabled: bool) -> Option<f32> {
        if note > 127 || channel > 15 {
            return None;
        }
        if enabled {
            if let Some(c) = self.0 {
                // SAFETY: Live, exclusively borrowed client and validated MIDI indices.
                unsafe {
                    if MTS_ShouldFilterNote(c.as_ptr(), note as c_char, channel as i8) {
                        return None;
                    }
                    let hz = MTS_NoteToFrequency(c.as_ptr(), note as c_char, channel as i8);
                    return (hz.is_finite() && (0.001..=1_000_000.).contains(&hz))
                        .then_some(hz as f32);
                }
            }
        }
        Some(gendy_dsp::equal_tempered(note))
    }
}
impl Drop for MtsClient {
    fn drop(&mut self) {
        if let Some(c) = self.0 {
            unsafe {
                MTS_DeregisterClient(c.as_ptr());
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_os = "macos")]
    #[test]
    #[ignore = "Run scripts/test-mts-integration.sh with its isolated runtime"]
    fn isolated_master_lifecycle_and_live_channel_tuning() {
        use std::ffi::CString;
        unsafe extern "C" {
            fn dlopen(path: *const c_char, flags: i32) -> *mut c_void;
            fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
            fn dlclose(handle: *mut c_void) -> i32;
        }
        let path = CString::new(
            std::env::var("GENDY_MTS_TEST_LIBRARY").expect("isolated fixture path required"),
        )
        .unwrap();
        // SAFETY: This test loads only our fixture and checks each symbol before
        // converting it to the exact signature defined in mts_runtime_fixture.cpp.
        unsafe {
            let handle = dlopen(path.as_ptr(), 2);
            assert!(!handle.is_null());
            let master_ptr = dlsym(handle, c"gendy_mts_test_master".as_ptr());
            let frequency_ptr = dlsym(handle, c"gendy_mts_test_frequency".as_ptr());
            let clients_ptr = dlsym(handle, c"gendy_mts_test_clients".as_ptr());
            assert!(!master_ptr.is_null() && !frequency_ptr.is_null() && !clients_ptr.is_null());
            let master: unsafe extern "C" fn(bool) = std::mem::transmute(master_ptr);
            let frequency: unsafe extern "C" fn(i32, i32, f64) = std::mem::transmute(frequency_ptr);
            let clients: unsafe extern "C" fn() -> i32 = std::mem::transmute(clients_ptr);
            assert_eq!(clients(), 0);
            let mut mts = MtsClient::new();
            assert_eq!(clients(), 1, "client must use the isolated runtime");
            assert!(!mts.connected());
            assert_eq!(mts.frequency(69, 0, true), Some(440.));
            frequency(69, -1, 432.125);
            frequency(69, 3, 444.5);
            master(true);
            assert!(mts.connected());
            assert_eq!(mts.frequency(69, 0, true), Some(432.125));
            assert_eq!(mts.frequency(69, 3, true), Some(444.5));
            assert_eq!(mts.frequency(61, 0, true), None);
            assert_eq!(mts.frequency(62, 3, true), None);
            assert!(mts.frequency(61, 3, true).is_some());
            frequency(69, -1, 445.25);
            assert_eq!(mts.frequency(69, 0, true), Some(445.25));
            assert_eq!(mts.frequency(69, 0, false), Some(440.));
            let second = MtsClient::new();
            assert_eq!(clients(), 2);
            drop(second);
            assert_eq!(clients(), 1);
            master(false);
            assert!(!mts.connected());
            assert_eq!(mts.frequency(69, 0, true), Some(440.));
            drop(mts);
            assert_eq!(clients(), 0);
            dlclose(handle);
        }
    }
    #[test]
    fn bypass_is_equal_tempered_and_midi_indices_are_checked() {
        let mut mts = MtsClient::new();
        for channel in 0..16 {
            for note in 0..128 {
                assert_eq!(
                    mts.frequency(note, channel, false),
                    Some(gendy_dsp::equal_tempered(note))
                );
            }
        }
        assert_eq!(mts.frequency(128, 0, true), None);
        assert_eq!(mts.frequency(60, 16, true), None);
        // Read-only smoke test against the installed runtime, whether or not a
        // user's master is present. Never register a master or change its tuning.
        let _ = mts.connected();
        if let Some(hz) = mts.frequency(69, 0, true) {
            assert!(hz.is_finite() && hz > 0.);
        }
    }
}

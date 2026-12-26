//! The window size chosen last, so that new instances open with it. A saved session keeps the
//! size it was saved with.
use crate::editor::{window_size_for, HEIGHT, WIDTH};
use std::path::{Path, PathBuf};

fn file() -> Option<PathBuf> {
    crate::update_check::settings_file("GENDY").map(|f| f.with_file_name("window.txt"))
}
/// The size for a new instance.
pub fn last() -> (u32, u32) {
    let width = file().and_then(|f| load(&f)).unwrap_or(WIDTH);
    window_size_for(on_screen(width, widest_on_a_display()))
}
/// You chose this size. If saving it fails, only the next instance won't have it.
pub fn chosen(width: u32) {
    if let Some(file) = file() {
        save(&file, width);
    }
}
fn save(file: &Path, width: u32) {
    if let Some(folder) = file.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    let _ = std::fs::write(file, width.to_string());
}
fn load(file: &Path) -> Option<f32> {
    let width: u32 = std::fs::read_to_string(file).ok()?.trim().parse().ok()?;
    Some(width as f32)
}
/// A size from a larger display may not fit here, with the corner that changes it out of reach.
fn on_screen(width: f32, widest: Option<f32>) -> f32 {
    widest.map_or(width, |widest| width.min(widest))
}
/// The widest window that fits on one of the displays, with room for the host's title bar and
/// the menu bar.
fn widest(displays: &[(f64, f64)]) -> Option<f32> {
    displays
        .iter()
        .map(|&(w, h)| (w as f32).min((h as f32 - 110.) * WIDTH / HEIGHT))
        .reduce(f32::max)
}
#[cfg(target_os = "macos")]
fn widest_on_a_display() -> Option<f32> {
    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Bounds {
        x: f64,
        y: f64,
        width: f64,
        height: f64,
    }
    #[link(name = "CoreGraphics", kind = "framework")]
    extern "C" {
        fn CGGetActiveDisplayList(most: u32, displays: *mut u32, count: *mut u32) -> i32;
        fn CGDisplayBounds(display: u32) -> Bounds;
    }
    let (mut ids, mut count) = ([0u32; 16], 0u32);
    // SAFETY: at most 16 ids are written, and `count` says how many.
    let found = unsafe { CGGetActiveDisplayList(16, ids.as_mut_ptr(), &mut count) };
    if found != 0 {
        return None;
    }
    let displays: Vec<_> = ids
        .iter()
        .take(count as usize)
        .map(|&id| unsafe { CGDisplayBounds(id) })
        .map(|b| (b.width, b.height))
        .collect();
    widest(&displays)
}
#[cfg(not(target_os = "macos"))]
fn widest_on_a_display() -> Option<f32> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_remembered_and_nonsense_is_not() {
        let folder = std::env::temp_dir().join(format!("gendy-window-{}", std::process::id()));
        let file = folder.join("GENDY/window.txt");
        assert_eq!(load(&file), None);
        save(&file, 1300);
        assert_eq!(load(&file), Some(1300.));
        for text in ["", "wide", "-5", "1300.5", "99999999999999"] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(load(&file), None, "{text}");
        }
        let _ = std::fs::remove_dir_all(&folder);
    }
    #[test]
    fn a_new_window_fits_on_a_display() {
        let laptop = widest(&[(1512., 982.)]);
        assert_eq!(window_size_for(on_screen(1300., laptop)), (1246, 872));
        assert_eq!(on_screen(1000., laptop), 1000.);
        // It may go on the larger one of two.
        let both = widest(&[(1512., 982.), (3840., 2160.)]);
        assert_eq!(on_screen(2000., both), 2000.);
        assert_eq!(on_screen(2000., widest(&[])), 2000.);
        let (w, h) = last();
        assert!((700..=2000).contains(&w) && (490..=1400).contains(&h));
    }
}

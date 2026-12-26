//! GENDY patch. CLAP (and through it AU) hosts keep an enum's automation as its number. Interact
//! mode had three entries until GENDY 1.2.2: 0 FM, 1 PM, 2 Phase distortion. The four new ones come
//! after them for these hosts, whatever their order in the enum, which suits VST3 (`src/interact.rs`).
use crate::prelude::ParamPtr;

const NAME: &str = "Interact mode";
/// The place in the enum of the host's 0, 1, 2...
const PLACE: [usize; 7] = [0, 3, 6, 1, 2, 4, 5];

unsafe fn steps(param: &ParamPtr) -> (f64, bool) {
    let steps = param.step_count();
    let ordered = steps == Some(PLACE.len() - 1) && param.name() == NAME;
    (steps.unwrap_or(1) as f64, ordered)
}
/// The host's value as a normalized one.
pub unsafe fn from_host(param: &ParamPtr, value: f64) -> f32 {
    let (steps, ordered) = steps(param);
    if ordered {
        return PLACE[(value.round().max(0.) as usize).min(PLACE.len() - 1)] as f32 / steps as f32;
    }
    value as f32 / steps as f32
}
/// A normalized value as the host's.
pub unsafe fn to_host(param: &ParamPtr, normalized: f64) -> f64 {
    let (steps, ordered) = steps(param);
    let value = normalized * steps;
    if ordered {
        let place = value.round() as usize;
        return PLACE.iter().position(|p| *p == place).unwrap_or(0) as f64;
    }
    value
}

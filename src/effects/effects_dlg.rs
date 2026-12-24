//! Effects with their own settings dialogs.

#[path = "skew.rs"]
mod skew;
#[path = "speech_bubble.rs"]
mod speech_bubble;
#[path = "stained_glass.rs"]
mod stained_glass;
#[path = "tilt_shift.rs"]
mod tilt_shift;

pub(crate) use skew::{SkewParams, skew_shear};
#[cfg(test)]
pub(crate) use speech_bubble::BUBBLE_TAILS;
pub(crate) use speech_bubble::{BUBBLE_SHAPES, BubbleParams, speech_bubble};
pub(crate) use stained_glass::{StainedParams, stained_glass};
pub(crate) use tilt_shift::{TILT_MODES, TiltParams, tilt_shift};

#[cfg(test)]
#[path = "effects_dlg_tests.rs"]
mod effects_dlg_tests;

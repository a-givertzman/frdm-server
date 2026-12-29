use crate::{RotateCtx, algorithm::{
        CroppingCtx, GrayCtx, auto_correction::{AutoBrightnessAndContrastCtx, AutoGammaCtx},
    }}
;

///
/// Normalize algorithms results, cropp, auto gamma, brightness, contast, gray etc...
#[derive(Debug, Clone)]
pub struct NormalizedCtx {
    /// Rotated image
    pub(super) rotate: RotateCtx,
    /// Cropped image
    pub(super) cropping: CroppingCtx,
    /// Gamma-corrected image
    pub(super) auto_gamma: AutoGammaCtx,
    /// Image with corrected brightness and contrast
    pub(super) auto_brightness_and_contrast: AutoBrightnessAndContrastCtx,
    /// Gray scale image
    pub(super) gray: GrayCtx,
}
//
//
impl Default for NormalizedCtx {
    fn default() -> Self {
        Self {
            rotate: RotateCtx::default(),
            cropping: CroppingCtx::default(),
            auto_gamma: AutoGammaCtx::default(),
            auto_brightness_and_contrast: AutoBrightnessAndContrastCtx::default(),
            gray: GrayCtx::default(),
        }
    }
}


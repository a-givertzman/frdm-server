use std::str::FromStr;

use sal_core::dbg::Dbg;
use sal_sync::services::{conf::{ConfAngle, ConfTree, ConfTreeGet}, entity::Name};
use crate::{algorithm::CroppingConf, conf::GammaConf};

///
/// ## Configuration for `Contour dectection` algorithm
/// 
/// ### Example:
/// ```yaml
/// normalize:
///     rotate: 90deg           # Optional. Rotates the input image before cropping, if specified.
///     cropping:
///         x: 230              # New left edge
///         y: 300              # New top edge
///         width: 1410         # New image width
///         height: 1000        # New image height
///     gamma:
///         factor: 120.0       # Percent of influence of [AutoGamma] algorythm bigger the value more the effect of [AutoGamma] algorythm, %
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NormalizeConf {
    /// Configuration for `Rotation` operator
    pub rotate: Option<ConfAngle>,
    /// Configuration for `Cropping` operator
    pub cropping: CroppingConf,
    /// Configuration for `Gamma auto correction` algorithm
    pub gamma: GammaConf,
    // // /// Configuration for `Brightness and contrast auto correction`
    // // pub brightness_contrast: BrightnessContrastConf,
}
//
// 
impl NormalizeConf {
    ///
    /// Returns [NormalizeConf] built from `ConfTree`:
    pub fn new(parent: impl Into<String>, conf: ConfTree) -> Self {
        let parent = parent.into();
        let me = "NormalizeConf";
        let dbg = Dbg::new(&parent, me);
        log::trace!("{}.new | conf: {:?}", dbg, conf);
        let name = Name::new(parent, me);
        log::trace!("{}.new | name: {:?}", dbg, name);
        let rotate: Option<ConfTree> = conf.get("rotate");
        let rotate = rotate.map(|r| r.conf.as_str().expect(&format!("{dbg}.new | 'rotate' - wrong configuration in '{:?}', expecting string like '90deg'", r.conf)).to_string());
        let rotate = rotate.map(|r| ConfAngle::from_str(&r).expect(&format!("{dbg}.new | 'rotate' - wrong configuration in '{r}'")));
        log::trace!("{dbg}.new | rotate: {:#?}", rotate);
        let cropping = conf.get("cropping").expect(&format!("{dbg}.new | 'cropping' - not found or wrong configuration"));
        let cropping = CroppingConf::new(&name, cropping);
        log::trace!("{dbg}.new | cropping: {:#?}", cropping);
        let gamma = conf.get("gamma").expect(&format!("{dbg}.new | 'gamma' - not found or wrong configuration"));
        let gamma = GammaConf::new(&name, gamma);
        log::trace!("{dbg}.new | gamma: {:#?}", gamma);
        Self {
            rotate,
            cropping,
            gamma,
        }
    }
}
//
//
impl Default for NormalizeConf {
    fn default() -> Self {
        Self {
            rotate: None,
            cropping: CroppingConf::default(),
            gamma: GammaConf::default(),
        }
    }
}

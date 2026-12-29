use crate::domain::Image;
///
/// Cropped image
#[derive(Debug, Clone)]
pub struct RotateCtx {
    pub result: Option<Image>,
}
//
//
impl Default for RotateCtx {
    fn default() -> Self {
        Self { 
            result: None
         }
    }
}

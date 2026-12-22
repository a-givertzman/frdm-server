use opencv::core::{BorderTypes, MatTraitConst, Point2f, RotateFlags};
use opencv::imgproc::InterpolationFlags;
use sal_core::error::Error;
use sal_sync::services::conf::ConfAngle;
use crate::RotateCtx;
use crate::algorithm::{
    ContextWrite,
    ContextRead,
    EvalResult,
    ResultCtx,
};
use crate::{Eval, domain::Image};
///
/// Takes source [Image]
/// Return ratated [Image]
pub struct Rotate {
    /// Ratation angle
    angle: ConfAngle,
    ctx: Box<dyn Eval<Image, EvalResult> + Send + Sync>,
    debug: bool,
}
//
//
impl Rotate {
    ///
    /// Rotate source image (from `ctx`) using specified parameters
    /// - `angle` - Ratation angle
    pub fn new(angle: ConfAngle, ctx: impl Eval<Image, EvalResult> + Send + Sync + 'static, debug: bool) -> Self {
        Self { 
            angle,
            ctx: Box::new(ctx),
            debug,
        }
    }
}
//
//
impl Eval<Image, EvalResult> for Rotate {
    fn eval(&self, frame: Image) -> EvalResult {
        let error = Error::new("Rotate", "eval");
        let ctx = self.ctx.eval(frame).map_err(|err| error.pass(err))?;
        let (mat, meta, result) = {

            let result: &ResultCtx<Image> = ctx.read();
            let frame = &result.val;
            let rot_flag = match self.angle.as_deg() % 360.0 {
                0.0 => Some(None), // 0° — поворот не нужен
                90.0 | -270.0 => Some(Some(RotateFlags::ROTATE_90_CLOCKWISE)),
                180.0 | -180.0 => Some(Some(RotateFlags::ROTATE_180)),
                270.0 | -90.0 => Some(Some(RotateFlags::ROTATE_90_COUNTERCLOCKWISE)),
                _ => None, // Не кратно 90°
            };
            let mut dst = opencv::core::Mat::default();
            if let Some(flag_opt) = rot_flag {
                // Блок 1: Строго кратно 90°
                let Some(flag) = flag_opt else {
                    return Ok(ctx)
                };
                opencv::core::rotate(&frame.mat, &mut dst, flag as i32)
                    .map_err(|err| error.pass(err.to_string()))?;
            } else {
                // Блок 2: Все остальные углы
                let deg = self.angle.as_deg();
                let cols = frame.mat.cols();
                let rows = frame.mat.rows();
                let center = Point2f::new((cols - 1) as f32 / 2.0, (rows - 1) as f32 / 2.0);
                let rot_mat = opencv::imgproc::get_rotation_matrix_2d(center, -deg, 1.0)
                    .map_err(|err| error.pass(err.to_string()))?;
                opencv::imgproc::warp_affine(
                    &frame.mat,
                    &mut dst,
                    &rot_mat,
                    opencv::core::Size::new(cols, rows),
                    InterpolationFlags::INTER_LINEAR as i32,
                    BorderTypes::BORDER_CONSTANT as i32,
                    opencv::core::Scalar::default(),
                ).map_err(|err| error.pass(err.to_string()))?;
            };
            (
                dst,
                frame.meta,
                RotateCtx { result: self.debug.then(|| frame.clone()) }
            )
        };
        let ctx = ctx.write(result).map_err(|err| error.pass(err))?;
        let frame = Image::from(mat, meta);
        ctx.write(ResultCtx { val: frame })
    }
}
///
/// Basic Tests
#[cfg(test)]
mod tests {
    use opencv::core::{Mat, MatTraitConst};
    use sal_sync::services::conf::{ConfAngle, ConfAngleUnit};
    use crate::{
        algorithm::{ContextRead, Initial, InitialCtx, ResultCtx},
        domain::{Eval, Image},
    };
    use super::Rotate;

    /// Поворачивает матрицу CV_8UC1 на заданный угол
    fn rotate(mat: Mat, angle: ConfAngle) -> Image {
        let frame = Image::from(mat, Some(42));
        let ctx = Rotate::new(angle, Initial::new(InitialCtx::new()), false)
            .eval(frame)
            .unwrap();
        let result: &ResultCtx<Image> = ctx.read();
        result.val.clone()
    }

    /// Сверяет размер и попиксельно содержимое матрицы CV_8UC1
    fn assert_pixels(image: &Image, expected: &[&[u8]]) {
        assert_eq!(image.mat.rows() as usize, expected.len());
        assert_eq!(image.mat.cols() as usize, expected[0].len());
        for (row, expected_row) in expected.iter().enumerate() {
            for (col, expected_value) in expected_row.iter().enumerate() {
                let value = *image.mat.at_2d::<u8>(row as i32, col as i32).unwrap();
                assert_eq!(value, *expected_value, "pixel ({row}, {col})");
            }
        }
    }

    #[test]
    fn rotate_0_deg_keeps_image() {
        let image = rotate(
            Mat::from_slice_2d(&[[1u8, 2, 3], [4, 5, 6]]).unwrap(),
            ConfAngle::new(0.0, ConfAngleUnit::Degrees),
        );
        assert_pixels(&image, &[&[1, 2, 3], &[4, 5, 6]]);
        assert_eq!(image.meta, Some(42));
    }

    #[test]
    fn rotate_90_deg_clockwise() {
        let image = rotate(
            Mat::from_slice_2d(&[[1u8, 2, 3], [4, 5, 6]]).unwrap(),
            ConfAngle::new(90.0, ConfAngleUnit::Degrees),
        );
        assert_pixels(&image, &[&[4, 1], &[5, 2], &[6, 3]]);
        assert_eq!(image.meta, Some(42));
    }

    #[test]
    fn rotate_180_deg() {
        let image = rotate(
            Mat::from_slice_2d(&[[1u8, 2, 3], [4, 5, 6]]).unwrap(),
            ConfAngle::new(180.0, ConfAngleUnit::Degrees),
        );
        assert_pixels(&image, &[&[6, 5, 4], &[3, 2, 1]]);
    }

    #[test]
    fn rotate_270_deg_clockwise() {
        let image = rotate(
            Mat::from_slice_2d(&[[1u8, 2, 3], [4, 5, 6]]).unwrap(),
            ConfAngle::new(270.0, ConfAngleUnit::Degrees),
        );
        assert_pixels(&image, &[&[3, 6], &[2, 5], &[1, 4]]);
    }

    #[test]
    fn rotate_minus_90_deg_equals_270_clockwise() {
        let image = rotate(
            Mat::from_slice_2d(&[[1u8, 2, 3], [4, 5, 6]]).unwrap(),
            ConfAngle::new(-90.0, ConfAngleUnit::Degrees),
        );
        assert_pixels(&image, &[&[3, 6], &[2, 5], &[1, 4]]);
    }

    #[test]
    fn rotate_90_deg_in_radians() {
        let image = rotate(
            Mat::from_slice_2d(&[[1u8, 2, 3], [4, 5, 6]]).unwrap(),
            ConfAngle::new(std::f64::consts::FRAC_PI_2, ConfAngleUnit::Radians),
        );
        assert_pixels(&image, &[&[4, 1], &[5, 2], &[6, 3]]);
    }

    #[test]
    fn rotate_45_deg_keeps_size_and_meta() {
        let image = rotate(
            Mat::from_slice_2d(&[[128u8; 10]; 10]).unwrap(),
            ConfAngle::new(45.0, ConfAngleUnit::Degrees),
        );
        assert_eq!(image.mat.rows(), 10);
        assert_eq!(image.mat.cols(), 10);
        assert_eq!(*image.mat.at_2d::<u8>(5, 5).unwrap(), 128);
        assert_eq!(image.meta, Some(42));
    }
}

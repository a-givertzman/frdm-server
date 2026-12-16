use std::time::Instant;
use opencv::core::Mat;
use sal_core::error::Error;
use crate::algorithm::{
    ContextWrite, EvalResult, AutoGammaCtx, ContextRead, ResultCtx,
};
use crate::{Eval, domain::Image};
///
/// Takes source [Image]
/// Return [Image] with corrected gamma
/// 
/// Reference: [Automatic contrast and brightness adjustment of a color photo of a sheet of paper with OpenCV](https://stackoverflow.com/questions/56905592/automatic-contrast-and-brightness-adjustment-of-a-color-photo-of-a-sheet-of-pape)
pub struct AutoGamma {
    factor: f64,
    ctx: Box<dyn Eval<Image, EvalResult> + Send + Sync>,
    debug: bool,
}
impl AutoGamma {
    ///
    /// Максимальное усиление тёмных тонов для inv_gamma
    /// 
    /// Рекомендуемые пределы: 0.55–0.75.
    /// Ниже 0.60 — шум фона усиливается (на 80 мкс и грязном фоне детектор видит фон);
    /// выше 0.75 — тёмная кромка теряется (проверено: 0.70 → fine l 91, 0.80 → miss 5.8%, cov 64%).
    /// 0.65 — оптимум.
    const MAX_GAIN: f64 = 0.65;
    ///
    /// Returns [AutoGamma] new instance
    /// - `factor` - percent of influence of [AutoGamma] algorythm
    ///     bigger the value more the effect of [AutoGamma] algorythm
    ///     - exposure 35: beatter percent - 60 %
    ///     - exposure 95: beatter percent - 95 %
    pub fn new(factor: f64, ctx: impl Eval<Image, EvalResult> + Send + Sync + 'static, debug: bool) -> Self {
        Self { 
            factor: factor,
            ctx: Box::new(ctx),
            debug,
        }
    }
}
//
//
impl Eval<Image, EvalResult> for AutoGamma {
    fn eval(&self, frame: Image) -> EvalResult {
        let error = Error::new("AutoGamma", "eval");
        match self.ctx.eval(frame) {
            Ok(ctx) => {
                // build a lookup table mapping the pixel values [0, 255] to
                // their adjusted gamma values
                let t = Instant::now();
                let result: &ResultCtx<Image> = ctx.read();
                let frame = &result.val;
                let factor = self.factor / 100.0;
                let mid = 0.5f64;
                match opencv::core::mean(&frame.mat, &Mat::default()){
                    Ok(mean_result) => {
                        let mean = (mean_result.into_iter().take(3).map(|v| v as f64).sum::<f64>() / 3.0).max(1.0);
                        let gamma: f64 = (mid * 255.0).ln()/mean.ln();
                        // Ограничение максимального усиления: для кадров с mean < 6.6 DN
                        // (factor 0.6) inv_gamma не ниже 0.65, иначе 1 DN фона превращается
                        // в 40-80 DN и детектор видит шум фона.
                        let inv_gamma = (1.0 / (factor * gamma)).max(Self::MAX_GAIN).clamp(0.65, 1.0);
                        let table: Vec<_> = (0..256).map(|i| (255.0 * ((i as f64 / 255.0).powf(inv_gamma))) as u8 ).collect();
                        //log::debug!("AutoGamma.eval | Lut table: {:?}", table);
                        match Mat::from_slice(&table){
                            Ok(table_mat) => {
                                let mut dst = Mat::default();
                                match opencv::core::lut(&frame.mat, &table_mat, &mut dst){
                                    Ok(_) =>{
                                        let frame = Image {
                                            meta: frame.meta,
                                            mat: dst,
                                        };
                                        let ctx = if self.debug {
                                            let result = AutoGammaCtx { result: frame.clone() };
                                            ctx.write(result).map_err(|err| error.pass(err))?
                                        } else {
                                            ctx
                                        };
                                        let result = ResultCtx { val: frame };
                                        log::trace!("AutoGamma.eval | Elapsed: {:?}", t.elapsed());
                                        ctx.write(result)
                                    }
                                    Err(err) => Err(error.pass(err.to_string())),
                                }
                            }
                            Err(err) => Err(error.pass(err.to_string())),
                        }
 
                    }
                    Err(err) => Err(error.pass(err.to_string())),
                }
            }
            Err(err) => Err(error.pass(err)),
        }
    }
}
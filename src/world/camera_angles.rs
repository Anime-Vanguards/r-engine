// Studio 0.747, camera_steps and camera_float_steps. On other hosts round each function once
// to float32. This matches the Windows results on all 512 reads and 764 writes in the probes.
#[inline]
pub(super) fn tan(angle: f32) -> f32 {
    if cfg!(target_os = "windows") { angle.tan() } else { f64::from(angle).tan() as f32 }
}

#[inline]
pub(super) fn atan(tangent: f32) -> f32 {
    if cfg!(target_os = "windows") { tangent.atan() } else { f64::from(tangent).atan() as f32 }
}

//! What the crate `base` has of `world::frame`, which itself is in `world`

use glam::Affine3A;
use rbx_dom_weak::types as dom;

pub fn from_affine(transform: &Affine3A) -> dom::CFrame {
    let m = transform.matrix3;
    let t = transform.translation;
    dom::CFrame::new(
        dom::Vector3::new(t.x, t.y, t.z),
        dom::Matrix3::new(
            dom::Vector3::new(m.x_axis.x, m.y_axis.x, m.z_axis.x),
            dom::Vector3::new(m.x_axis.y, m.y_axis.y, m.z_axis.y),
            dom::Vector3::new(m.x_axis.z, m.y_axis.z, m.z_axis.z),
        ),
    )
}

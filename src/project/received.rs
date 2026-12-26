//! A model as a client receives it from the server. Models, snapshots and bundles reach a playing client through
//! replication: the server loads them and sends their instances. So a client script reads each stored rotation as the
//! server's load stores it and the network carries it, not as the file holds it.
//!
//! Measured in a playing client (Studio 0.746, 2026-11-07). The sample was 2,347 rotations of 23 of the
//! game's bundles: the server loaded them from a place file, and a client read them after they replicated.
//! - **The server's load.** A part's CFrame more than 1e-5 off orthonormal is stored as `CFrame:Orthonormalize()` gives
//!   it, as a script's write is (`world::frame::stored_rotation`). A joint's C0 and an attachment's or bone's CFrame are
//!   orthonormalized even within that tolerance. A bone's last bits differ from Gram-Schmidt's in about half of them.
//!   A part's PivotOffset and a model's pivot keep the file's rotation.
//! - **Replication.** A rotation whose first two columns each hold an entry of exactly 1 or -1 crosses as an orientation
//!   id: each column as the axis that entry names, the third column rebuilt as their cross product. Any other crosses
//!   as a quaternion:
//!   - made unit, then the largest component is dropped, with the sign made positive;
//!   - the other three, times sqrt 2, are rounded to steps of 1/16383 (15 bits);
//!   - the client rebuilds the largest from the others and makes a matrix of the quaternion ([`replicated`]).
//!
//!   So the client's rotation is orthonormal to float precision, and within about 1e-4 of the server's. Positions
//!   cross exactly. The same form carries a CFrame through a remote and a replicated property (loopback/wire.rs).
//!
//! From the file's value, 2,328 of the 2,347 come out to the bit. The others are 18 bones, within 5e-7 (an ulp or two),
//! and one pivot that is 1.7e-4 off. That pivot's quaternion had four components all within 1e-5 of 0.5, and the
//! network dropped another one than the largest.
//!
//! Instances a client makes itself (`Instance.new`, `Clone`, which copies a rotation exactly) are not received this
//! way. A property not listed here (a camera's CFrame, say) keeps the file's value.

use rbx_dom_weak::{
    Ustr, WeakDom,
    types::{self as dom, Variant},
};
use rustc_hash::FxHashMap;

#[doc(hidden)]
pub type Rot = [[f32; 3]; 3];

/// What a property of an instance is, for its load
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Part,
    Joint,
    Attachment,
    Model,
    Other,
}

/// Every rotation of `dom` that a client would receive, as it receives it ([`received`] for each)
pub fn as_received(dom: &mut WeakDom) {
    let database = rbx_reflection_database::get().ok();
    // (each class looked up once, by its interned name)
    let mut by_class: FxHashMap<Ustr, Kind> = FxHashMap::default();
    let mut kinds: Vec<(dom::Ref, Kind)> = Vec::new();
    for instance in dom.descendants() {
        let kind = *by_class.entry(instance.class).or_insert_with(|| kind_of(database, instance.class.as_str()));
        if kind != Kind::Other {
            kinds.push((instance.referent(), kind));
        }
    }
    for (referent, kind) in kinds {
        let Some(instance) = dom.get_by_ref_mut(referent) else { continue };
        for (name, value) in instance.properties.iter_mut() {
            let property = name.as_str();
            let load = match (kind, property) {
                (Kind::Part, "CFrame") => Load::Part,
                (Kind::Part, "PivotOffset") | (Kind::Model, "WorldPivotData") => Load::Kept,
                (Kind::Joint, "C0" | "C1") | (Kind::Attachment, "CFrame") => Load::Orthonormalized,
                _ => continue,
            };
            match value {
                Variant::CFrame(cframe) => *cframe = received_cframe(cframe, load),
                Variant::OptionalCFrame(Some(cframe)) => *cframe = received_cframe(cframe, load),
                _ => {}
            }
        }
    }
}

/// How the server's load stores a rotation
#[derive(Clone, Copy)]
pub enum Load {
    /// A part's CFrame: orthonormalized past 1e-5
    Part,
    /// A joint's C0 / C1, an attachment's or bone's CFrame: orthonormalized
    Orthonormalized,
    /// A part's PivotOffset, a model's pivot: as stored
    Kept,
}

fn received_cframe(cframe: &dom::CFrame, load: Load) -> dom::CFrame {
    let o = &cframe.orientation;
    // (rbx-dom's Matrix3 holds rows)
    let rows = [[o.x.x, o.x.y, o.x.z], [o.y.x, o.y.y, o.y.z], [o.z.x, o.z.y, o.z.z]];
    let out = received(rows, load);
    if out == rows {
        return *cframe;
    }
    let row = |r: [f32; 3]| dom::Vector3::new(r[0], r[1], r[2]);
    dom::CFrame::new(cframe.position, dom::Matrix3::new(row(out[0]), row(out[1]), row(out[2])))
}

/// A stored rotation as a client reads it: the server's load, then replication
pub fn received(rows: Rot, load: Load) -> Rot {
    use lune_roblox::datatypes::types::float32;
    let loaded = match load {
        Load::Part => crate::world::frame::stored_rotation(rows),
        Load::Orthonormalized if !axis_aligned(&rows) => {
            let normal = float32::orthonormalize(&rows);
            if normal.iter().flatten().all(|value| value.is_finite()) { normal } else { float32::IDENTITY }
        }
        Load::Orthonormalized | Load::Kept => rows,
    };
    replicated(loaded)
}

/// Every entry 0 or 1 or -1 (the server's load keeps such a rotation as it is)
fn axis_aligned(rows: &Rot) -> bool {
    rows.iter().flatten().all(|&value| value == 0.0 || value.abs() == 1.0)
}

/// The axis a rotation's column names on the network: the first of its entries (x, y, z) that is exactly 1 or -1, with that
/// sign. Measured (Studio 0.747, a play session's server and client, tools/parity/probes/loopback/cframe_wire.luau): a column
/// (1, 0.5, 0) or (2, 1, 0) names +X and +Y, a near-axis rotation whose entries round to 1 in float32 (a turn of 2e-4 rad)
/// crosses exactly and one of 3e-4 does not.
fn unit_axis(rows: &Rot, column: usize) -> Option<(usize, f32)> {
    (0..3).find_map(|row| match rows[row][column] {
        1.0 => Some((row, 1.0)),
        -1.0 => Some((row, -1.0)),
        _ => None,
    })
}

/// An orientation id's rotation: columns X and Y the two axes (zeros positive), Z their cross product in float32, its signed
/// zeros kept (a rotation of +Y and -X reads R12 -0); two equal axes give a zero third column, as a client reads it
fn from_axes(x: (usize, f32), y: (usize, f32)) -> Rot {
    let axis = |(index, sign): (usize, f32)| {
        let mut vector = [0.0f32; 3];
        vector[index] = sign;
        vector
    };
    let (x, y) = (axis(x), axis(y));
    let z = [x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]];
    [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]]
}

/// A rotation as it crosses the network (a replicated property, a remote's argument or result): as an orientation id when
/// its first two columns name axes ([`unit_axis`], [`from_axes`]), else as a 15-bit quaternion. The quaternion
/// ([`quat_from_rot`]) is made unit, its largest component dropped (the first of equal ones) and the other three, made
/// positive with it and times sqrt 2, rounded to steps of 1/16383 (one that is not a number as 0). The client takes each as
/// `(n / 16383) * (1 / sqrt 2)`, the largest as `sqrt(1 - ((a² + b²) + c²))`, and makes the matrix ([`rot_from_quat`]). All in
/// single precision, as measured to the bit: a matrix that is no rotation (a scaled or leaning column, zeros, NaN) arrives as
/// the rotation of its unit quaternion (tools/parity/probes/loopback/cframe_wire.luau).
pub fn replicated(rows: Rot) -> Rot {
    if let (Some(x), Some(y)) = (unit_axis(&rows, 0), unit_axis(&rows, 1)) {
        return from_axes(x, y);
    }
    let q = quat_from_rot(&rows);
    let dot = (q[0] * q[0] + q[1] * q[1]) + (q[2] * q[2] + q[3] * q[3]);
    let k = 1.0 / dot.sqrt();
    let mut q = q.map(|value| value * k);
    // (the first of equal largest)
    let mut big = 0;
    for i in 1..4 {
        if q[i].abs() > q[big].abs() {
            big = i;
        }
    }
    if q[big] < 0.0 {
        q = q.map(|value| -value);
    }
    const STEPS: f32 = 16383.0;
    let scale = STEPS * std::f32::consts::SQRT_2;
    let mut out = [0.0f32; 4];
    let mut squares = 0.0f32;
    let mut first = true;
    for i in 0..4 {
        if i == big {
            continue;
        }
        let steps = (q[i] * scale + 0.5).floor();
        let steps = if steps.is_nan() { 0.0 } else { steps };
        out[i] = (steps / STEPS) * std::f32::consts::FRAC_1_SQRT_2;
        // ((a² + b²) + c², in index order)
        squares = if first { out[i] * out[i] } else { squares + out[i] * out[i] };
        first = false;
    }
    out[big] = (1.0 - squares).max(0.0).sqrt();
    rot_from_quat(out)
}

/// A rotation held by an attribute as it replicates: as an orientation id ([`from_axes`]) when its three columns are each an
/// axis (one entry 1 or -1, the others 0) and the three are different axes, a mirror too (diag(-1, 1, 1) arrives as a half turn
/// about Y); else exactly as it is, a near-axis, skewed or zero one too (measured: tools/parity/probes/loopback/cframe_wire.luau)
pub fn attribute_replicated(rows: Rot) -> Rot {
    let axis = |column: usize| {
        let at = unit_axis(&rows, column)?;
        (0..3).all(|row| row == at.0 || rows[row][column] == 0.0).then_some(at)
    };
    match (axis(0), axis(1), axis(2)) {
        (Some(x), Some(y), Some(z)) if x.0 != y.0 && x.0 != z.0 && y.0 != z.0 => from_axes(x, y),
        _ => rows,
    }
}

/// A CFrame as it crosses the network: its position exactly, its rotation [`replicated`] (`attribute`: as an attribute's,
/// [`attribute_replicated`])
pub fn replicated_cframe(cframe: &dom::CFrame, attribute: bool) -> dom::CFrame {
    let o = &cframe.orientation;
    let rows = [[o.x.x, o.x.y, o.x.z], [o.y.x, o.y.y, o.y.z], [o.z.x, o.z.y, o.z.z]];
    let out = if attribute { attribute_replicated(rows) } else { replicated(rows) };
    let row = |r: [f32; 3]| dom::Vector3::new(r[0], r[1], r[2]);
    dom::CFrame::new(cframe.position, dom::Matrix3::new(row(out[0]), row(out[1]), row(out[2])))
}

/// A rotation's quaternion (x, y, z, w), as the engine takes it: the trace branch, else the largest diagonal term's,
/// subtracting the other two diagonal terms in index order (lune-roblox's float32 port, measured through CFrame:Lerp; ties as
/// the network breaks them)
fn quat_from_rot(r: &Rot) -> [f32; 4] {
    let trace = (r[0][0] + r[1][1]) + r[2][2];
    if trace > 0.0 {
        let s = (trace + 1.0).sqrt();
        let k = 0.5 / s;
        return [(r[2][1] - r[1][2]) * k, (r[0][2] - r[2][0]) * k, (r[1][0] - r[0][1]) * k, s * 0.5];
    }
    // (ties go to the later axis: a zero matrix crosses as a half turn about Z, measured)
    let i = if r[0][0] > r[1][1] && r[0][0] > r[2][2] {
        0
    } else if r[1][1] > r[2][2] {
        1
    } else {
        2
    };
    let (j, k3) = ((i + 1) % 3, (i + 2) % 3);
    let (first, second) = (j.min(k3), j.max(k3));
    let s = (((1.0 + r[i][i]) - r[first][first]) - r[second][second]).sqrt();
    let mut q = [0.0f32; 4];
    q[i] = s * 0.5;
    let k = 0.5 / s;
    q[3] = (r[k3][j] - r[j][k3]) * k;
    q[j] = (r[j][i] + r[i][j]) * k;
    q[k3] = (r[k3][i] + r[i][k3]) * k;
    q
}

/// A rotation taken through the engine's quaternion and back ([`quat_from_rot`], [`rot_from_quat`]), in single precision: how a
/// Motor6D's Transform turns its joint (world/joints.rs motor_transform)
pub fn through_quaternion(rows: Rot) -> Rot {
    rot_from_quat(quat_from_rot(&rows))
}

/// A quaternion's rotation, normalized first (lune-roblox's float32 port)
fn rot_from_quat(q: [f32; 4]) -> Rot {
    let dot = (q[0] * q[0] + q[1] * q[1]) + (q[2] * q[2] + q[3] * q[3]);
    let k = 1.0 / dot.sqrt();
    let [x, y, z, w] = q.map(|c| c * k);
    let (x2, y2, z2) = (x + x, y + y, z + z);
    let (xx, xy, xz) = (x * x2, x * y2, x * z2);
    let (yy, yz, zz) = (y * y2, y * z2, z * z2);
    let (wx, wy, wz) = (w * x2, w * y2, w * z2);
    [[1.0 - (yy + zz), xy - wz, xz + wy], [xy + wz, 1.0 - (xx + zz), yz - wx], [xz - wy, yz + wx, 1.0 - (xx + yy)]]
}

/// What a class's stored rotations are: a part's, a joint's, an attachment's (bones too) or a model's
fn kind_of(database: Option<&rbx_reflection::ReflectionDatabase<'_>>, class: &str) -> Kind {
    let Some(database) = database else { return Kind::Other };
    let mut current = Some(class.to_string());
    while let Some(name) = current {
        match name.as_str() {
            "BasePart" => return Kind::Part,
            "JointInstance" => return Kind::Joint,
            "Attachment" => return Kind::Attachment,
            "Model" => return Kind::Model,
            _ => {}
        }
        current = database.classes.get(name.as_str()).and_then(|descriptor| descriptor.superclass.as_ref().map(|s| s.to_string()));
    }
    Kind::Other
}


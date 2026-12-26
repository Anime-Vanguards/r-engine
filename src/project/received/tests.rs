#[allow(unused_imports)]
use r_engine::lua::shared_table::EntriesInLualib as _;
#[allow(unused_imports)]
use r_engine::lua::shared_table::TrieInLualib as _;
use rbx_dom_weak::{InstanceBuilder, ustr};

use super::*;

const IDENTITY: Rot = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

fn rot(v: &[f32; 9]) -> Rot {
    [[v[0], v[1], v[2]], [v[3], v[4], v[5]], [v[6], v[7], v[8]]]
}

/// Rotations stored in the game's bundles, and what a playing client read of them once the server had loaded and
/// sent them (Studio 0.746, 2026-11-07). They are one case of each property, each side of the 1e-5
/// tolerance and each branch of the quaternion, from the probe's 2,347 (2,328 of which come out to the bit).
#[test]
fn a_received_rotation_is_what_a_client_read() {
    let cases: &[(&str, Load, [f32; 9], [f32; 9])] = &[
        ("Part.PivotOffset within 1e-5, aligned", Load::Kept, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        ("Part.CFrame within 1e-5, aligned", Load::Part, [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        ("MeshPart.PivotOffset within 1e-5, aligned", Load::Kept, [0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0]),
        ("MeshPart.CFrame within 1e-5, aligned", Load::Part, [0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0], [0.0, 0.0, -1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0]),
        ("Model.WorldPivotData within 1e-5, trace", Load::Kept, [1.0000036, -4.3711548e-08, 1.5293252e-06, 4.3711548e-08, 1.0000036, 6.697148e-14, 1.3544795e-06, -1.2238457e-16, 1.0], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        ("Part.CFrame within 1e-5, trace", Load::Part, [-1.7302833e-06, 3.977943e-20, 1.0000043, -7.5633185e-14, 1.0000043, 3.977943e-20, -1.0, 7.5633185e-14, 1.7302833e-06], [-1.1920929e-07, 0.0, 1.0000001, 0.0, 1.0, 0.0, -1.0000001, 0.0, -1.1920929e-07]),
        ("MeshPart.CFrame within 1e-5, trace", Load::Part, [-1.9051296e-06, -1.6292138e-07, 1.0000043, -7.551072e-14, 1.0000043, 1.6292138e-07, -1.0, -1.7765733e-13, 1.5554377e-06], [-1.1920929e-07, 0.0, 1.0000001, 0.0, 1.0, 0.0, -1.0000001, 0.0, -1.1920929e-07]),
        ("Part.CFrame within 1e-5, y", Load::Part, [-2.2726538e-06, -0.99999994, 1.6917397e-07, -1.0000049, -2.257308e-06, 5.96051e-08, 6.079698e-06, 1.6918005e-07, -1.0000025], [-1.1920929e-07, -1.0000001, 0.0, -1.0000001, -1.1920929e-07, -0.0, 0.0, 0.0, -1.0000002]),
        ("MeshPart.CFrame within 1e-5, y", Load::Part, [-0.99999976, -3.1936645e-12, 1.1535215e-06, 3.5198437e-12, 1.0000024, -4.0134046e-07, 1.1535215e-06, -1.6292097e-07, -1.0000024], [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0]),
        ("Model.WorldPivotData past 1e-5, trace", Load::Kept, [-0.38257182, -0.59908104, -0.7033804, 0.13209905, 0.7180127, -0.68338513, 0.91443366, -0.35436055, -0.19554947], [-0.38259804, -0.5990837, -0.70336145, 0.13211401, 0.7179862, -0.6834045, 0.9144203, -0.35439318, -0.19555283]),
        ("MeshPart.CFrame within 1e-5, x", Load::Part, [2.4662108e-07, -1.0, -3.084651e-08, -0.05233595, -4.3711434e-08, 0.9986302, -0.9986302, 3.320915e-07, -0.05233595], [9.417534e-06, -1.0, -8.910894e-06, -0.05238864, -9.417534e-06, 0.9986268, -0.9986268, -8.910894e-06, -0.052388668]),
        ("MeshPart.CFrame within 1e-5, z", Load::Part, [1.5724592e-07, -1.37468755e-14, -1.0, -4.371142e-08, -1.0000007, -1.8337555e-14, -1.0000007, 4.371142e-08, 4.1951435e-07], [-1.1920929e-07, -0.0, -1.0000001, 0.0, -1.0000002, 0.0, -1.0000001, 0.0, -1.1920929e-07]),
        ("Model.WorldPivotData past 1e-5, x", Load::Kept, [2.3537157e-07, 0.999981, 3.382643e-05, 1.0000284, 5.40194e-08, -0.00022615946, -0.00020939222, 3.8824455e-06, -1.0000455], [-1.1920929e-07, 1.0000001, 6.103889e-05, 1.0000001, -1.1920929e-07, -0.00018311667, -0.00018311667, 6.103889e-05, -1.0000002]),
        ("Model.WorldPivotData past 1e-5, y", Load::Kept, [-1.0, 0.0, 4.3257132e-06, 0.0, 1.0000107, 0.0, 4.325713e-06, 0.0, -1.0000107], [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0]),
        ("Part.PivotOffset past 1e-5, trace", Load::Kept, [1.0000064, -6.7800283e-06, 2.603978e-06, 7.376075e-06, 1.0000004, 4.2347237e-06, -2.8014183e-06, -4.340429e-06, 1.0000031], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        ("Part.PivotOffset within 1e-5, trace", Load::Kept, [1.0000033, -6.7055225e-06, 2.0861626e-06, 7.033348e-06, 1.0, 4.2077154e-06, -1.5646219e-06, -4.2170286e-06, 1.0000018], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        ("MeshPart.PivotOffset past 1e-5, trace", Load::Kept, [1.0, 1.2212513e-14, -5.7676425e-06, 1.2212513e-14, 1.0000143, 1.01566586e-14, -5.7676425e-06, 1.01566586e-14, 1.0000143], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        ("Part.CFrame within 1e-5, z", Load::Part, [-0.01906173, -0.18858126, 0.9818732, 0.8104693, -0.5779824, -0.09527477, 0.58547175, 0.7939608, 0.16385646], [-0.019019604, -0.1886166, 0.98186654, 0.81046295, -0.57798076, -0.095330805, 0.585481, 0.7939533, 0.16385978]),
        ("Bone.CFrame within 1e-5, trace", Load::Orthonormalized, [1.0, 0.0, 0.0, 0.0, 0.9805145, -0.19642639, -0.0, 0.19642639, 0.9805145], [1.0, 0.0, 0.0, 0.0, 0.980513, -0.19645438, 0.0, 0.19645438, 0.980513]),
        ("Part.CFrame past 1e-5, trace", Load::Part, [0.98480225, 0.17364502, 0.0, -0.17364502, 0.98480225, 0.0, 0.0, 0.0, 1.0], [0.9848125, 0.17362115, 0.0, -0.17362115, 0.9848125, -0.0, -0.0, 0.0, 1.0]),
        ("Weld.C0 past 1e-5, trace", Load::Orthonormalized, [0.9848175, -0.17364502, 0.0, 0.17364502, 0.9848175, 0.0, 0.0, 0.0, 1.0], [0.9848125, -0.17362115, 0.0, 0.17362115, 0.9848125, 0.0, 0.0, 0.0, 1.0]),
        ("MeshPart.CFrame past 1e-5, z", Load::Part, [-0.028747559, 0.016601562, 0.9994507, -0.5, -0.86602783, 0.0, 0.8655548, -0.49972534, 0.033203125], [-0.02873671, 0.016608536, 0.999449, -0.49998397, -0.86603475, 1.5690923e-05, 0.8655578, -0.49970806, 0.033190966]),
        ("Motor6D.C0 within 1e-5, x", Load::Orthonormalized, [-0.0, 0.0, 1.0, -0.5, -0.86602783, -0.0, 0.86602783, -0.5, 0.0], [-2.0623207e-05, 5.528331e-06, 0.99999994, -0.49997455, -0.86604, -5.528331e-06, 0.86604005, -0.49997455, 2.0623207e-05]),
        ("Bone.CFrame within 1e-5, x", Load::Orthonormalized, [1.0, 0.0, 0.0, -0.0, -0.99812317, 0.061187744, 0.0, -0.061187744, -0.99812317], [1.0, 0.0, 0.0, 0.0, -0.9981272, 0.061173644, 0.0, -0.061173644, -0.9981272]),
        ("Bone.CFrame past 1e-5, trace", Load::Orthonormalized, [1.0, -0.0, -0.0, 0.0, 0.9921417, 0.12516785, -0.0, -0.12516785, 0.9921417], [1.0, -0.0, -0.0, 0.0, 0.99213415, 0.12517901, 0.0, -0.12517901, 0.99213415]),
        ("MeshPart.CFrame past 1e-5, y", Load::Part, [-0.848053, -0.52919006, -0.027740479, 0.0, 0.052337646, -0.9986267, 0.5299225, -0.8468933, -0.044387817], [-0.8480631, -0.5291705, -0.027701318, -1.642108e-05, 0.052303195, -0.99863124, 0.52989507, -0.8469019, -0.04436505]),
        ("MeshPart.CFrame past 1e-5, trace", Load::Part, [1.0, 0.0, 0.0, 0.0, -0.34202576, -0.93969727, 0.0, 0.93969727, -0.34202576], [1.0, 0.0, 0.0, 0.0, -0.34204268, -0.9396844, 0.0, 0.9396844, -0.34204268]),
        ("MeshPart.CFrame past 1e-5, x", Load::Part, [0.309021, 0.8937073, -0.32528687, 0.0, -0.34202576, -0.93969727, -0.9510498, 0.29037476, -0.10569763], [0.30899334, 0.8936955, -0.32531744, -2.2441149e-05, -0.34204936, -0.93968195, -0.95106417, 0.29036278, -0.10567093]),
        ("Part.CFrame past 1e-5, y", Load::Part, [-0.96765137, 0.0, -0.25231934, 0.0, 1.0, 0.0, 0.25231934, 0.0, -0.96765137], [-0.96764266, 0.0, -0.25232473, 0.0, 1.0, 0.0, 0.25232473, 0.0, -0.96764266]),
    ];
    for (name, load, stored, read) in cases {
        assert_eq!(received(rot(stored), *load), rot(read), "{name}");
    }
}

/// Rotations as a play session's client read them after the server sent them (Studio 0.747, a remote's argument and a
/// CFrameValue alike, tools/parity/probes/loopback/cframe_wire.luau): orientation ids from the first entry of exactly 1 or -1
/// in each of the first two columns (the third their cross product, signed zeros kept, two equal axes a zero column), a
/// near-axis turn whose entries round to 1 exactly, any other rotation (one no rotation at all too) as its unit quaternion.
#[test]
fn a_sent_rotation_is_what_a_client_read() {
    let cases: &[(&str, [f32; 9], [f32; 9])] = &[
        ("a turn of 0.5 about X", [1.0, 0.0, 0.0, 0.0, 0.87758255, -0.47942555, 0.0, 0.47942555, 0.87758255], [1.0, 0.0, 0.0, 0.0, 0.877587557, -0.47941637, 0.0, 0.47941637, 0.877587557]),
        ("a quarter turn about Y: R12 -0", [-4.37113883e-08, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, -4.37113883e-08], [0.0, 0.0, 1.0, 0.0, 1.0, -0.0, -1.0, 0.0, 0.0]),
        ("+Y and -X: R12 -0", [0.0, -1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0], [0.0, -1.0, 0.0, 1.0, 0.0, -0.0, 0.0, 0.0, 1.0]),
        ("a mirror's third column rebuilt", [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], [-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0]),
        ("a column (1, 1, 0) names +X twice", [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0], [1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]),
        ("a leaning column (2, 1, 0) names +Y", [1.0, 2.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]),
        ("a zero matrix: a half turn about Z", [0.0; 9], [-1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, 1.0]),
        ("NaN: a half turn about X", [f32::NAN, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], [1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0, 0.0, -1.0]),
        ("a zero column: the unit quaternion's rotation", [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0], [0.599962831, 0.0, 0.800027847, 0.0, 1.0, 0.0, -0.800027847, 0.0, 0.599962831]),
    ];
    for (name, sent, read) in cases {
        let got = replicated(rot(sent));
        let bits = |rows: Rot| rows.map(|row| row.map(f32::to_bits));
        assert_eq!(bits(got), bits(rot(read)), "{name}");
    }
    // (a near-axis turn: 2e-4 rad rounds its entries to 1 and crosses exactly, 3e-4 does not)
    let turn = |angle: f32| rot(&[1.0, 0.0, 0.0, 0.0, angle.cos(), -angle.sin(), 0.0, angle.sin(), angle.cos()]);
    assert_eq!(replicated(turn(2e-4)), IDENTITY);
    assert_ne!(replicated(turn(3e-4)), IDENTITY);
}

/// An attribute's CFrame keeps its rotation unless its three columns are three different axes (then as an id, a mirror
/// too); a near-axis, skewed or zero rotation arrives as it is (Studio 0.747, cframe_wire.luau)
#[test]
fn an_attributes_rotation_crosses_as_it_is_unless_it_is_axes() {
    let mirror = rot(&[-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]);
    assert_eq!(attribute_replicated(mirror), rot(&[-1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0]));
    for kept in [[1.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0], [0.0; 9], [1.0, 0.0, 0.0, 0.0, 0.87758255, -0.47942555, 0.0, 0.47942555, 0.87758255], [1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0]] {
        assert_eq!(attribute_replicated(rot(&kept)), rot(&kept));
    }
}

/// A decoded model's rotations become what a client reads: a part's CFrame (orthonormalized past 1e-5) and
/// PivotOffset, a joint's C0, a bone's CFrame and a model's pivot. Positions, axis-aligned rotations and other
/// classes' CFrames stay as stored.
#[test]
fn a_model_is_received_as_a_client_reads_it() {
    let stored = rot(&[0.98480225, 0.17364502, 0.0, -0.17364502, 0.98480225, 0.0, 0.0, 0.0, 1.0]);
    let row = |r: [f32; 3]| dom::Vector3::new(r[0], r[1], r[2]);
    let skewed = dom::CFrame::new(dom::Vector3::new(1.5, -2.25, 3.0), dom::Matrix3::new(row(stored[0]), row(stored[1]), row(stored[2])));
    let aligned = dom::CFrame::new(dom::Vector3::new(0.25, 0.5, 0.75), dom::Matrix3::identity());
    let mut dom = WeakDom::new(InstanceBuilder::new("DataModel"));
    let root = dom.root_ref();
    let model = dom.insert(root, InstanceBuilder::new("Model").with_property("WorldPivotData", Variant::OptionalCFrame(Some(skewed))));
    let part = dom.insert(model, InstanceBuilder::new("Part").with_property("CFrame", skewed).with_property("PivotOffset", skewed));
    let motor = dom.insert(part, InstanceBuilder::new("Motor6D").with_property("C0", skewed).with_property("C1", aligned));
    let bone = dom.insert(part, InstanceBuilder::new("Bone").with_property("CFrame", skewed));
    let camera = dom.insert(model, InstanceBuilder::new("Camera").with_property("CFrame", skewed));
    as_received(&mut dom);
    let read = |referent, name: &str| match dom.get_by_ref(referent).unwrap().properties.get(&ustr(name)) {
        Some(Variant::CFrame(cframe)) | Some(Variant::OptionalCFrame(Some(cframe))) => *cframe,
        other => panic!("{name}: {other:?}"),
    };
    let rows = |cframe: dom::CFrame| {
        let o = cframe.orientation;
        [[o.x.x, o.x.y, o.x.z], [o.y.x, o.y.y, o.y.z], [o.z.x, o.z.y, o.z.z]]
    };
    let expect = |referent, name: &str, load: Load| {
        let cframe = read(referent, name);
        assert_eq!(rows(cframe), received(stored, load), "{name}");
        assert_eq!(cframe.position, skewed.position, "{name}'s position");
    };
    expect(part, "CFrame", Load::Part);
    expect(part, "PivotOffset", Load::Kept);
    expect(motor, "C0", Load::Orthonormalized);
    expect(bone, "CFrame", Load::Orthonormalized);
    expect(model, "WorldPivotData", Load::Kept);
    assert_ne!(rows(read(part, "CFrame")), stored, "orthonormalized and sent");
    assert_eq!(read(motor, "C1"), aligned);
    assert_eq!(read(camera, "CFrame"), skewed, "not a received rotation");
}

use glam::{Affine3A, DVec3, Vec3};

use super::{Polytope, Rounded, overlap};

/// Thin cylinders make the difference between the exact distance and the last distinct support
/// point visible in both queries (Studio 0.751, query_part_overlap and model_move_lift_cylinder).
#[test]
fn cylinder_overlap_and_lift_stop_at_the_last_distinct_support() {
    let (lua, engine) = crate::world::tests::start();
    crate::world::tests::run(&lua, &engine, r#"
        local floor = Instance.new("Part")
        floor.Size = Vector3.new(20, 2, 20)
        floor.Anchored = true
        floor.Position = Vector3.new(0, -1, 0)
        floor.Parent = workspace
        local model = Instance.new("Model")
        local part = Instance.new("Part")
        part.Shape = Enum.PartType.Cylinder
        part.Anchored = true
        part.Parent = model
        model.PrimaryPart = part
        model.Parent = workspace
        local function edge(size, turn, height)
            part.Size = size
            for _, delta in { -0.000005, 0.000005 } do
                part.CFrame = CFrame.new(0, height + delta, 0) * turn
                assert((workspace:GetPartsInPart(part)[1] == floor) == (delta < 0))
                assert((workspace:GetPartsInPart(floor)[1] == part) == (delta < 0))
            end
        end
        edge(Vector3.new(6, 1, 1), CFrame.Angles(0.4, 0, 0), 0.49976)
        edge(Vector3.new(6, 1, 1), CFrame.Angles(0, 0, 0.05), 0.64663)
        edge(Vector3.one * 0.5, CFrame.Angles(0, 0, 0.5), 0.32119)
        edge(Vector3.one * 0.5, CFrame.Angles(0.4, 0.3, 0.5), 0.32632)
        edge(Vector3.new(6, 1, 1), CFrame.Angles(0, 0, 1), 2.77527)
        edge(Vector3.new(6, 1, 1), CFrame.Angles(0.4, 0.3, 0.5), 2.02840)
        edge(Vector3.new(6, 1, 1), CFrame.Angles(0, 0, 1) * CFrame.Angles(0.7, 0, 0), 2.77527)
        -- The box rim is visible directly at the edge (Studio 0.751, GetPartsInPart).
        floor.Size = Vector3.new(4, 2, 4)
        edge(Vector3.one * 0.1, CFrame.new(0, 0, 2), 0.03637)
        floor.Size = Vector3.new(400, 2, 400)
        edge(Vector3.new(16, 0.1, 0.1), CFrame.Angles(0.4, 0.3, 0.5), 4.36326)
        floor.Size = Vector3.new(20, 2, 20)
        floor.Position = Vector3.new(0, -2, 0)
        local function lift(diameter, tilt, height)
            part.Size = Vector3.new(2, diameter, diameter)
            part.CFrame = CFrame.new(0, 200, 0) * CFrame.Angles(0, 0, tilt)
            model:MoveTo(floor.Position)
            assert(math.abs(part.Position.Y + 1 - height) < 1e-7, tostring(part.Position.Y + 1))
        end
        lift(1, 0, 0.499956489)
        lift(0.6, 0.25, 0.527201831)
        lift(2, 0.75, 1.39269304)
        lift(2, 1, 1.36268258)
        floor.Shape = Enum.PartType.Cylinder
        floor.Size = Vector3.one * 2
        floor.CFrame = CFrame.Angles(0, 0, 0.3)
        for _, delta in { -0.000005, 0.000005 } do
            part.CFrame = CFrame.new(0, 2.32492 + delta, 0) * CFrame.Angles(0.4, 0.3, 0.5)
            assert((workspace:GetPartsInPart(part)[1] == floor) == (delta < 0))
        end
    "#);
}

/// A cylinder of a length and a diameter, tilted, is lifted off a floor until its lowest point is as far under its centre as a
/// client's (tools/parity/probes/model_move_lift_cylinder.luau)
#[test]
fn a_lifted_cylinder_stands_on_its_rounded_rim() {
    let floor = Affine3A::from_translation(Vec3::new(0.0, -1.0, 0.0));
    let floor = Polytope::of_box(&floor, Vec3::new(10.0, 1.0, 10.0));
    for (length, across, tilt, height) in [
        (2.0, 2.0, 0.05, 1.046_321_5),
        (2.0, 2.0, 0.5, 1.339_180_7),
        (2.0, 2.0, 1.0, 1.362_682_6),
        (2.0, 2.0, 1.5, 1.064_821_7),
        (2.0, 1.0, 0.25, 0.721_047_16),
        (4.0, 4.0, 1.0, 2.744_458_2),
    ] {
        let axis = DVec3::new(f64::cos(tilt), f64::sin(tilt), 0.0);
        let meets = |height: f64| overlap(&Rounded::cylinder(DVec3::Y * height, axis, length / 2.0, across / 2.0), &Rounded::Flat(&floor), 0.0);
        assert!(meets(height - 4e-5), "{length} by {across} tilted {tilt} is clear below {height}");
        assert!(!meets(height + 4e-5), "{length} by {across} tilted {tilt} still meets the floor above {height}");
    }
}

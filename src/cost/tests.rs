use super::*;

#[test]
fn a_members_extra_charge_runs_once_per_frame_with_or_without_a_profile() {
    for profile in [false, true] {
        let mut touched = Touched::new(Default::default());
        let totals = std::rc::Rc::new(WorkKinds::default());
        if profile {
            touched.profile_work(Some(totals.clone()));
        }
        let mut expected = 0.0_f64;
        for frame in 1..=3 {
            touched.begin_frame(frame);
            for (kind, base) in [(MemberUse::Read, FIRST_READ), (MemberUse::Call, FIRST_CALL)] {
                let again = AGAIN[kind as usize];
                for name in [7, 139] {
                    let first = touched.first_use_with(kind, name, || 1e-6);
                    let second = touched.first_use_with(kind, name, || panic!("extra on the second use"));
                    let third = touched.first_use_with(kind, name, || panic!("extra on a hot use"));
                    assert_eq!(first.to_bits(), (base + again + 1e-6).to_bits());
                    assert_eq!(second.to_bits(), again.to_bits());
                    assert_eq!(third.to_bits(), 0.0_f64.to_bits());
                    if profile {
                        expected += first;
                        expected += second;
                    }
                }
            }
            let booked = totals.totals()[kind::COLD.trailing_zeros() as usize];
            assert_eq!(booked.to_bits(), expected.to_bits());
        }
    }
}

#[test]
fn class_prices_table_matches_scalar_functions_bit_for_bit() {
    let reflection = Reflection::shared().unwrap();
    let table = ClassPrices::build(&reflection);
    const HANGS: [&str; 8] = ["Attachment", "ParticleEmitter", "Beam", "Trail", "Light", "Decal", "Texture", "DataModelMesh"];
    for class in 0..reflection.class_count() as ClassId {
        let i = class as usize;
        assert_eq!(table.kinds[i], ColdKind::of(&reflection, class), "kind mismatch for class {class}");
        assert_eq!(table.prices[i].to_bits(), cold_touch(&reflection, class).to_bits(), "cold_touch mismatch for class {class}");
        assert_eq!(table.class_prices[i][0].to_bits(), first_cloned(&reflection, class).to_bits());
        assert_eq!(table.class_prices[i][1].to_bits(), first_destroyed(&reflection, class).to_bits());
        assert_eq!(table.class_prices[i][2].to_bits(), clone_cold(&reflection, class).to_bits());
        assert_eq!(table.class_prices[i][3].to_bits(), destroy_live(&reflection, class).to_bits());
        assert_eq!(table.hangs[i], HANGS.iter().any(|k| reflection.is_a(class, k)));
        assert_eq!(table.emitters[i], reflection.is_a(class, "ParticleEmitter"));
        assert_eq!(table.reparented[i].to_bits(), reparented(&reflection, class).to_bits());
        assert_eq!(table.moved[i].to_bits(), moved(&reflection, class).to_bits());
        assert_eq!(table.cloned[i].to_bits(), cloned(&reflection, class).to_bits());
    }
}

use super::*;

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

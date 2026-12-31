use super::*;

#[test]
fn checking_a_buffer_argument_does_not_snapshot_its_contents() {
    let lua = Lua::new().expect("VM");
    let buffer = lua.create_buffer([0, 1, 2]).unwrap();
    let args = Args::new(LuaMultiValue::from(vec![LuaValue::Nil, LuaValue::Buffer(buffer.clone())]));
    let input = buffer_argument(&args, 1).unwrap();
    buffer.write_bytes(1, &[255]).unwrap();
    assert_eq!(input.to_bytes().unwrap(), [0, 255, 2]);
}

#[test]
fn size_reads_the_first_zstd_header_at_its_actual_length() {
    let lua = Lua::new().expect("VM");
    // The longest header declares 42 bytes. Its last byte is required even though it is zero.
    let mut frame = vec![40, 181, 47, 253, 195, 0, 1, 2, 3, 4, 42, 0, 0, 0, 0, 0, 0, 0];
    for len in 0..frame.len() {
        assert_eq!(buffer_decompressed_size(&lua.create_buffer(&frame[..len]).unwrap()), None, "{len}");
    }
    assert_eq!(buffer_decompressed_size(&lua.create_buffer(&frame).unwrap()), Some(42));
    frame.resize(65_536, 255);
    let input = lua.create_buffer(frame).unwrap();
    assert_eq!(buffer_decompressed_size(&input), Some(42));
    input.write_bytes(0, &[0]).unwrap();
    assert_eq!(buffer_decompressed_size(&input), None);
    input.write_bytes(0, &[40]).unwrap();
    input.write_bytes(10, &MAX_DECOMPRESSED.to_le_bytes()).unwrap();
    assert_eq!(buffer_decompressed_size(&input), Some(MAX_DECOMPRESSED));
    input.write_bytes(10, &(MAX_DECOMPRESSED + 1).to_le_bytes()).unwrap();
    assert_eq!(buffer_decompressed_size(&input), None);
    let short = lua.create_buffer([40, 181, 47, 253, 32, 0]).unwrap();
    assert_eq!(buffer_decompressed_size(&short), Some(0));
}

use super::*;

/// Own tones (ffmpeg's libvorbis, sine 440 Hz) and the frames a 0.747 client and server gave them (TimeLength x rate, exact):
/// tests/data/sounds/*.ogg
#[test]
#[allow(clippy::excessive_precision)] // (the client's TimeLength as `%.17g` printed it)
fn lengths_are_the_frames_a_client_plays() {
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests").join("data").join("sounds");
    for (file, frames, rate, seconds) in [
        ("odd_44k_mono.ogg", 12345, 44100, 0.27993197278911564),
        ("odd_48k_stereo.ogg", 50001, 48000, 1.0416875000000001),
        ("odd_22k_mono.ogg", 7777, 22050, 0.35269841269841268),
        ("tiny_44k_mono.ogg", 100, 44100, 0.0022675736961451248),
        ("half_44k_mono.ogg", 22050, 44100, 0.5),
        // (granules 1000 past what the one page's packets hold: the client plays the packets' 12864)
        ("shifted_44k_mono.ogg", 12864, 44100, 0.29170068027210883),
    ] {
        let bytes = std::fs::read(data.join(file)).unwrap();
        let fast = fast_read(&bytes).unwrap_or_else(|| panic!("fast_read declined valid fixture {file}"));
        let symphonia = read_symphonia(bytes.clone()).unwrap();
        assert_eq!(fast, symphonia, "{file}: fast_read vs symphonia");
        let length = read(bytes).unwrap();
        assert_eq!(length, Length { frames, rate }, "{file}");
        assert_eq!(length.seconds().to_bits(), f64::to_bits(seconds), "{file}");
    }
}

#[test]
fn fast_read_declines_corrupt_truncated_and_chained_streams() {
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests").join("data").join("sounds");
    let valid = std::fs::read(data.join("two_44k_mono.ogg")).unwrap();
    assert_eq!(fast_read(&valid), Some(read_symphonia(valid.clone()).unwrap()));

    // Truncated before end of last page: fast_read declines and Symphonia gives the error.
    let truncated = valid[..valid.len() - 10].to_vec();
    assert_eq!(fast_read(&truncated), None);
    assert_eq!(read(truncated.clone()), read_symphonia(truncated));

    // Single bit flipped in an audio page body (CRC mismatch): fast_read declines.
    let mut flipped = valid.clone();
    let mid = flipped.len() - 50;
    flipped[mid] ^= 0x01;
    assert_eq!(fast_read(&flipped), None);
    assert_eq!(read(flipped.clone()), read_symphonia(flipped));

    // Chained physical streams (two copies concatenated): fast_read declines.
    let mut chained = valid.clone();
    chained.extend_from_slice(&valid);
    assert_eq!(fast_read(&chained), None);
    assert_eq!(read(chained.clone()), read_symphonia(chained));

    // Header-only stream (EOS on the comment/setup page, zero audio packets): fast_read declines and Symphonia fails.
    let mut pos = 0usize;
    let _p0 = next_page(&valid, &mut pos).unwrap();
    let p1_start = pos;
    let _p1 = next_page(&valid, &mut pos).unwrap();
    let mut headers_only = valid[..pos].to_vec();
    headers_only[p1_start + 5] |= 0x04;
    headers_only[p1_start + 22..p1_start + 26].fill(0);
    let mut crc = Crc32::new(0);
    crc.process_buf_bytes(&headers_only[p1_start..]);
    headers_only[p1_start + 22..p1_start + 26].copy_from_slice(&crc.crc().to_le_bytes());
    assert_eq!(fast_read(&headers_only), None);
    assert_eq!(read(headers_only.clone()), read_symphonia(headers_only));
}

/// Own MP3 tones (ffmpeg 7.1's libmp3lame, 440 Hz; some edited as named) and the frames a 0.747 client and server gave them
/// (TimeLength x rate, exact; each twice): tests/data/sounds/*.mp3. `audio` is what the encoder was given, for contrast.
#[test]
#[allow(clippy::excessive_precision)] // (the client's TimeLength as `%.17g` printed it)
fn mp3_lengths_are_every_frame_a_client_plays() {
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests").join("data").join("sounds");
    for (file, frames, rate, seconds, audio) in [
        // (12 frames after an Info frame, which plays: 13 x 1152, not the 12,345 frames encoded)
        ("lame_cbr_44k_stereo.mp3", 14976, 44100, 0.3395918367346939, 12345),
        ("lame_cbr_48k_mono.mp3", 10368, 48000, 0.216, 7777),
        // (MPEG-2.5: 576 frames each)
        ("lame_cbr_11k_mono.mp3", 6912, 11025, 0.62693877551020405, 5000),
        // (a Xing frame, which does not play, then 45; the second one's Xing count says 60)
        ("lame_vbr_44k_mono.mp3", 51840, 44100, 1.1755102040816328, 50001),
        ("xing_long_44k_mono.mp3", 51840, 44100, 1.1755102040816328, 50001),
        // (MPEG-2 without a tag or ID3v2: every frame)
        ("noxing_cbr_22k_mono.mp3", 9216, 22050, 0.4179591836734694, 7777),
        // (a VBRI first frame plays, its count of 7 unread)
        ("vbri_44k_stereo.mp3", 14976, 44100, 0.3395918367346939, 12345),
        // (two VBR streams back to back: the first Xing frame does not play, the second does)
        ("concat_xing_44k_stereo.mp3", 28800, 44100, 0.65306122448979587, 24690),
        // (100 bytes of junk before the first frame; an ID3v1 tag after the last; a last frame cut by 60 bytes)
        ("junk_lead_44k_stereo.mp3", 14976, 44100, 0.3395918367346939, 12345),
        ("lame_id3v1_44k_stereo.mp3", 14976, 44100, 0.3395918367346939, 12345),
        ("cut_vbr_44k_mono.mp3", 51840, 44100, 1.1755102040816328, 50001),
    ] {
        let bytes = std::fs::read(data.join(file)).unwrap();
        let length = read(bytes).unwrap_or_else(|why| panic!("{file}: {why}"));
        assert_eq!(length, Length { frames, rate }, "{file} (encoded from {audio})");
        assert_eq!(length.seconds().to_bits(), f64::to_bits(seconds), "{file}");
    }
}

#[test]
fn mp3s_r_engine_cannot_count_have_no_length() {
    let data = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).join("tests").join("data").join("sounds");
    let valid = std::fs::read(data.join("noxing_cbr_22k_mono.mp3")).unwrap();
    let frame = Mp3Frame::at(&valid, 0).unwrap().size;
    // bytes between frames, with more frames after them
    let third = (0..3).fold(0, |at, _| at + Mp3Frame::at(&valid, at).unwrap().size);
    let mut gap = valid[..third].to_vec();
    gap.extend_from_slice(b"junk between frames");
    gap.extend_from_slice(&valid[third..]);
    assert!(read(gap).unwrap_err().contains("between its frames"));
    // a lone Xing frame plays nothing
    let mut xing = valid[..frame].to_vec();
    let side = Mp3Frame::at(&xing, 0).unwrap().side;
    xing[4..].fill(0);
    xing[4 + side..8 + side].copy_from_slice(b"Xing");
    assert!(read(xing).unwrap_err().contains("no audio frames"));
    // an ID3v2 tag before something else; layer II frames (MPEG-1, 128 kb/s, 44.1 kHz)
    let mut tagged = b"ID3\x04\0\0\0\0\0\x04".to_vec();
    tagged.extend_from_slice(b"\0\0\0\0RIFF");
    assert!(read(tagged).unwrap_err().contains("no MPEG audio layer III frames"));
    let layer2 = [0xFF, 0xFD, 0x90, 0x00].repeat(8);
    assert!(read(layer2).unwrap_err().contains("neither Ogg Vorbis nor MP3 (MPEG audio)"));
}

#[test]
fn other_bytes_have_no_length() {
    for (bytes, why) in [
        (b"ID3\x04\0\0\0\0\0\0".to_vec(), "an MP3 tag with no MPEG audio layer III frames"),
        (b"RIFF\0\0\0\0WAVEfmt ".to_vec(), "neither Ogg Vorbis nor MP3 (WAVE)"),
        (b"OggS\0\x02".to_vec(), "does not read"),
        (Vec::new(), "unknown bytes"),
    ] {
        let error = read(bytes).unwrap_err();
        assert!(error.contains(why), "{error}");
    }
}

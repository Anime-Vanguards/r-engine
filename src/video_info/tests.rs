use super::*;
use std::io::Cursor;

fn boxed(kind: &[u8; 4], contents: &[u8]) -> Vec<u8> {
    [&(contents.len() as u32 + 8).to_be_bytes()[..], kind, contents].concat()
}

/// A movie of `duration` ticks of `1 / scale` s: a sound track, then a video track of the size
fn movie(version: u8, scale: u32, duration: u64, width: u32, height: u32) -> Vec<u8> {
    let header = if version == 1 {
        [&[1, 0, 0, 0][..], &[0; 16], &scale.to_be_bytes(), &duration.to_be_bytes(), &[0; 80]].concat()
    } else {
        [&[0; 12][..], &scale.to_be_bytes(), &(duration as u32).to_be_bytes(), &[0; 80]].concat()
    };
    let track = |width: u32, height: u32| boxed(b"trak", &boxed(b"tkhd", &[&[0; 76][..], &(width << 16).to_be_bytes(), &(height << 16).to_be_bytes()].concat()));
    let contents = [boxed(b"mvhd", &header), track(0, 0), track(width, height)].concat();
    [boxed(b"ftyp", b"isom0000"), boxed(b"mdat", &[7; 100]), boxed(b"moov", &contents)].concat()
}

#[test]
fn an_mp4s_headers_give_its_length_and_size() {
    for version in [0, 1] {
        let info = read(&mut Cursor::new(movie(version, 600, 1500, 1280, 720))).unwrap();
        assert_eq!(info, VideoInfo { seconds: 2.5, width: 1280, height: 720 }, "mvhd version {version}");
    }
    assert!(read(&mut Cursor::new(movie(0, 600, 0, 1280, 720))).is_err(), "no length");
    assert!(read(&mut Cursor::new(movie(0, 600, 1500, 0, 0))).is_err(), "no video track");
    let mut cut = movie(0, 600, 1500, 1280, 720);
    cut.truncate(cut.len() - 40);
    assert!(read(&mut Cursor::new(cut)).is_err(), "cut short");
    assert!(read(&mut Cursor::new(b"OggS and the rest of a sound".to_vec())).is_err());
}

#[test]
fn a_webms_headers_give_its_length_and_size() {
    let element = |id: &[u8], contents: &[u8]| [id, &[0x80 | contents.len() as u8], contents].concat();
    for scale in [None, Some(500_000_u32)] {
        let timing = [scale.map(|scale| element(&[0x2A, 0xD7, 0xB1], &scale.to_be_bytes())).unwrap_or_default(), element(&[0x44, 0x89], &2500.0_f32.to_be_bytes())].concat();
        let video = [element(&[0xB0], &640_u16.to_be_bytes()), element(&[0xBA], &360_u16.to_be_bytes())].concat();
        let tracks = [element(&[0xAE], &element(&[0xD7], &[1])), element(&[0xAE], &element(&[0xE0], &video))].concat();
        let segment = [element(&[0x15, 0x49, 0xA9, 0x66], &timing), element(&[0x16, 0x54, 0xAE, 0x6B], &tracks)].concat();
        // (a segment of unknown size, as a stream's)
        let file = [element(&[0x1A, 0x45, 0xDF, 0xA3], b"webm"), [&[0x18, 0x53, 0x80, 0x67, 0xFF][..], &segment].concat()].concat();
        let seconds = if scale.is_some() { 1.25 } else { 2.5 };
        assert_eq!(read(&mut Cursor::new(file)).unwrap(), VideoInfo { seconds, width: 640, height: 360 });
    }
}

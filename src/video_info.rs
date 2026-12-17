//! A video file's length and size, read from its headers alone (nothing is decoded and the file isn't read through: a video can be
//! gigabytes): MP4 and QuickTime files (the two formats Roblox takes uploads in), by ISO/IEC 14496-12's boxes, and WebM, by RFC
//! 9559's Matroska elements.

use std::{
    fs::File,
    io::{BufReader, Read, Seek, SeekFrom},
    path::Path,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VideoInfo {
    pub seconds: f64,
    pub width: u32,
    pub height: u32,
}

pub fn of_file(path: &Path) -> Result<VideoInfo, String> {
    let file = File::open(path).map_err(|error| format!("{}: {error}", path.display()))?;
    read(&mut BufReader::new(file))
}

pub fn read<R: Read + Seek>(from: &mut R) -> Result<VideoInfo, String> {
    let end = from.seek(SeekFrom::End(0)).map_err(|error| error.to_string())?;
    let head: [u8; 8] = bytes_at(from, 0).ok_or("not a video file")?;
    let info = if head[..4] == [0x1A, 0x45, 0xDF, 0xA3] {
        webm(from, end)
    } else if matches!(&head[4..], b"ftyp" | b"moov" | b"mdat" | b"wide" | b"free" | b"skip") {
        mp4(from, end)
    } else {
        return Err("neither MP4, QuickTime nor WebM".into());
    };
    info.filter(|info| info.seconds.is_finite() && info.seconds > 0.0 && info.width > 0 && info.height > 0).ok_or_else(|| "no video track with a length".into())
}

fn bytes_at<const N: usize, R: Read + Seek>(from: &mut R, at: u64) -> Option<[u8; N]> {
    let mut bytes = [0; N];
    from.seek(SeekFrom::Start(at)).ok()?;
    from.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

fn u32_at<R: Read + Seek>(from: &mut R, at: u64) -> Option<u32> {
    bytes_at(from, at).map(u32::from_be_bytes)
}

fn u64_at<R: Read + Seek>(from: &mut R, at: u64) -> Option<u64> {
    bytes_at(from, at).map(u64::from_be_bytes)
}

/// The box at `at`, in a parent that ends at `end`: its kind, and where its contents start and end
fn box_at<R: Read + Seek>(from: &mut R, at: u64, end: u64) -> Option<([u8; 4], u64, u64)> {
    if at.checked_add(8)? > end {
        return None;
    }
    let kind = bytes_at(from, at + 4)?;
    let (header, size) = match u32_at(from, at)? {
        // (a size of 1: the real one follows in 64 bits; of 0: to the end)
        1 => (16, u64_at(from, at + 8)?),
        0 => (8, end - at),
        size => (8, u64::from(size)),
    };
    let after = at.checked_add(size)?;
    (size >= header && after <= end).then_some((kind, at + header, after))
}

/// The boxes of the kind `wanted` in a parent's contents
fn boxes<R: Read + Seek>(from: &mut R, mut at: u64, end: u64, wanted: &[u8; 4]) -> Vec<(u64, u64)> {
    let mut found = Vec::new();
    while let Some((kind, start, after)) = box_at(from, at, end) {
        if kind == *wanted {
            found.push((start, after));
        }
        at = after;
    }
    found
}

/// The movie header's duration, and the size of the first track that has one (a sound track's is 0)
fn mp4<R: Read + Seek>(from: &mut R, end: u64) -> Option<VideoInfo> {
    let &(start, after) = boxes(from, 0, end, b"moov").first()?;
    let &(header, _) = boxes(from, start, after, b"mvhd").first()?;
    let (scale, duration) = if bytes_at::<1, R>(from, header)? == [1] {
        (u32_at(from, header + 20)?, u64_at(from, header + 24)?)
    } else {
        (u32_at(from, header + 12)?, u64::from(u32_at(from, header + 16)?))
    };
    for (start, after) in boxes(from, start, after, b"trak") {
        let Some(&(_, after)) = boxes(from, start, after, b"tkhd").first() else { continue };
        // (the header's last fields, in 16.16 fixed point)
        let (width, height) = (u32_at(from, after - 8)? >> 16, u32_at(from, after - 4)? >> 16);
        if width > 0 && height > 0 {
            return (scale > 0).then(|| VideoInfo { seconds: duration as f64 / f64::from(scale), width, height });
        }
    }
    None
}

/// The element at `at`, in a parent that ends at `end`: its id, and where its contents start and end (one of unknown size, as a
/// live stream's segment is, to its parent's end)
fn element_at<R: Read + Seek>(from: &mut R, at: u64, end: u64) -> Option<(u32, u64, u64)> {
    if at >= end {
        return None;
    }
    let first = bytes_at::<1, R>(from, at)?[0];
    let id_length = u64::from(first.leading_zeros()) + 1;
    if id_length > 4 {
        return None;
    }
    let mut id = u32::from(first);
    for byte in 1..id_length {
        id = id << 8 | u32::from(bytes_at::<1, R>(from, at + byte)?[0]);
    }
    let size_at = at + id_length;
    let first = bytes_at::<1, R>(from, size_at)?[0];
    let size_length = u64::from(first.leading_zeros()) + 1;
    if size_length > 8 {
        return None;
    }
    let mut size = u64::from(first) & ((1 << (8 - size_length)) - 1);
    for byte in 1..size_length {
        size = size << 8 | u64::from(bytes_at::<1, R>(from, size_at + byte)?[0]);
    }
    let start = size_at + size_length;
    let unknown = size == (1 << (7 * size_length)) - 1;
    let after = if unknown { end } else { start.checked_add(size)? };
    (after <= end).then_some((id, start, after))
}

fn elements<R: Read + Seek>(from: &mut R, mut at: u64, end: u64, wanted: u32) -> Option<(u64, u64)> {
    while let Some((id, start, after)) = element_at(from, at, end) {
        if id == wanted {
            return Some((start, after));
        }
        at = after;
    }
    None
}

fn unsigned<R: Read + Seek>(from: &mut R, (start, after): (u64, u64)) -> Option<u64> {
    if after - start > 8 {
        return None;
    }
    let mut value = 0;
    for at in start..after {
        value = value << 8 | u64::from(bytes_at::<1, R>(from, at)?[0]);
    }
    Some(value)
}

fn webm<R: Read + Seek>(from: &mut R, end: u64) -> Option<VideoInfo> {
    let (start, after) = elements(from, 0, end, 0x1853_8067)?;
    let info = elements(from, start, after, 0x1549_A966)?;
    // (the Duration counts TimestampScale nanoseconds, a million where it isn't written)
    let scale = match elements(from, info.0, info.1, 0x2A_D7B1) {
        Some(scale) => unsigned(from, scale)?,
        None => 1_000_000,
    };
    let duration = elements(from, info.0, info.1, 0x4489)?;
    let duration = match duration.1 - duration.0 {
        4 => f64::from(f32::from_be_bytes(bytes_at(from, duration.0)?)),
        8 => f64::from_be_bytes(bytes_at(from, duration.0)?),
        _ => return None,
    };
    let tracks = elements(from, start, after, 0x1654_AE6B)?;
    let mut at = tracks.0;
    while let Some(entry) = elements(from, at, tracks.1, 0xAE) {
        if let Some(video) = elements(from, entry.0, entry.1, 0xE0)
            && let (Some(width), Some(height)) = (elements(from, video.0, video.1, 0xB0), elements(from, video.0, video.1, 0xBA))
        {
            let (width, height) = (u32::try_from(unsigned(from, width)?).ok()?, u32::try_from(unsigned(from, height)?).ok()?);
            return Some(VideoInfo { seconds: duration * scale as f64 / 1e9, width, height });
        }
        at = entry.1;
    }
    None
}

#[cfg(test)]
mod tests {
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
}

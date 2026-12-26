#[allow(unused_imports)]
use r_engine::world::physics::skateboard::BoardInEngine as _;
use super::*;
use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;

const LEN: usize = 1 << 20;

/// `path` with `LEN` bytes of `fill`, none of them in memory (an unbuffered handle drops the file's cached pages)
fn written(path: &Path, fill: u8) {
    use std::io::Write;
    const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
    let mut file = std::fs::File::create(path).unwrap();
    file.write_all(&vec![fill; LEN]).unwrap();
    file.sync_all().unwrap();
    drop(file);
    drop(std::fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_NO_BUFFERING).open(path).unwrap());
}

/// What a view reads for the first time after its file was replaced by a rename, or deleted, is the file it was made of.
#[test]
fn a_view_keeps_its_bytes_when_its_file_is_replaced_or_deleted() {
    let folder = std::env::temp_dir().join(format!("r-engine-mapping-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("mapped");
    let opened: fn(&Path) -> Arc<Mapping> = |path| Mapping::open(path).unwrap();
    let ranged: fn(&Path) -> Arc<Mapping> = |path| Mapping::range(&std::fs::File::open(path).unwrap(), 0, LEN).unwrap();
    for map in [opened, ranged] {
        written(&file, 1);
        let view = map(&file);
        crate::files::write_atomic(&file, &vec![2; LEN]).unwrap();
        assert!(view.bytes().iter().all(|&byte| byte == 1), "replaced");
        assert_eq!(std::fs::read(&file).unwrap()[0], 2, "the new file is in its place");
        drop(view);

        written(&file, 3);
        let view = map(&file);
        std::fs::remove_file(&file).unwrap();
        assert!(view.bytes().iter().all(|&byte| byte == 3), "deleted");
        assert!(!file.exists());
    }
    let _ = std::fs::remove_dir_all(&folder);
}

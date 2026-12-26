use super::*;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("r-engine-token-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// HMAC-SHA256 as RFC 4231 gives it (test cases 2 and 6: a short key, and one longer than a block).
#[test]
fn hmac_matches_the_standard() {
    assert_eq!(hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    assert_eq!(hex(&hmac_sha256(&[0xaa; 131], b"Test Using Larger Than Block-Size Key - Hash Key First")), "60e431591ee0b67f0d8a26aacbf5b77f8e0bc6213728c5140546040f0ee37f54");
}

/// A proof is good for one service at one port: another nonce or port makes another.
#[test]
fn a_proof_names_its_port_and_nonce() {
    let token = "ab".repeat(32);
    let proof = super::proof(&token, 4180, "n1");
    assert_eq!(proof.len(), 64);
    assert!(same(&proof, &super::proof(&token, 4180, "n1")));
    assert!(!same(&proof, &super::proof(&token, 4181, "n1")));
    assert!(!same(&proof, &super::proof(&token, 4180, "n2")));
    assert!(!same(&proof, &super::proof(&"cd".repeat(32), 4180, "n1")));
    assert!(!same(&proof, &proof[..63]));
    // the proof other clients make (Python's hmac, Node's createHmac) for the same token, port and nonce
    assert_eq!(super::proof(&"ab".repeat(32), 4180, "n1"), "25fb76a3ee413e5946c069eb73cf15337af5512c36e40d9714e43a325db199e7");
}

/// The first service makes the token, readable by this account alone; later ones and clients read the same one.
#[test]
fn the_token_is_made_once_and_kept_private() {
    let dir = scratch("made");
    let token = ensure(&dir).unwrap();
    assert_eq!(token.len(), 64);
    assert_eq!(ensure(&dir).unwrap(), token);
    assert_eq!(read(&dir).as_deref(), Some(token.as_str()));
    assert!(os::private_file(&File::open(path(&dir)).unwrap()).unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(path(&dir)).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
    }
    assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|entry| !entry.file_name().to_string_lossy().ends_with(".tmp")), "no temporary file is left");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A token file another account could read (here: one written as any file is, its folder's grants inherited) is
/// replaced by one of this account's alone, as is one that holds no token.
#[test]
fn a_token_file_others_can_read_is_replaced() {
    let dir = scratch("open");
    std::fs::create_dir_all(&dir).unwrap();
    let planted = "0".repeat(64);
    std::fs::write(path(&dir), &planted).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path(&dir), std::fs::Permissions::from_mode(0o644)).unwrap();
    }
    if os::private_file(&File::open(path(&dir)).unwrap()).unwrap() {
        // (a temp folder whose inherited grants are this account's alone: nothing here to replace)
        eprintln!("the temp folder grants this account alone: skipped");
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let token = ensure(&dir).unwrap();
    assert_ne!(token, planted);
    assert!(os::private_file(&File::open(path(&dir)).unwrap()).unwrap());
    assert_eq!(read(&dir).as_deref(), Some(token.as_str()));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Several starts at once agree on one token.
#[test]
fn starts_at_once_agree_on_one_token() {
    let dir = scratch("race");
    let tokens: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..8).map(|_| scope.spawn(|| ensure(&dir).unwrap())).collect();
        handles.into_iter().map(|handle| handle.join().unwrap()).collect()
    });
    assert!(tokens.iter().all(|token| *token == tokens[0]), "{tokens:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

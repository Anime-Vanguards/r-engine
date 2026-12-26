use super::*;

/// A client's decoder (measured: explored with 23 digits of 17 bytes among other characters, cut short and too long)
#[test]
fn user_texts_are_read_as_a_client_reads_them() {
    let digits = "AwECAwQFBgcICQoLDA0ODxAREhMUFRYX";
    let body = &digits[..23];
    let user = parse(format!("U1.{body}").as_bytes()).unwrap();
    assert_eq!((user.domain, user.domain_id, user.id, user.user_id), (3, 0x0102030405060708, 0x090a0b0c0d0e0f10, 0));
    assert_eq!(user.text(), format!("U1.{body}"));
    // (either alphabet, the last digit's two spare bits, a "=" or a NUL and whatever follows)
    for text in ["U1.AwAAAAAAAAAFAAAAAAAAA+w", "U1.AwAAAAAAAAAFAAAAAAAAA-w", "U1.AwAAAAAAAAAFAAAAAAAAA-x=", "U1.AwAAAAAAAAAFAAAAAAAAA-w==A!", "U1.AwAAAAAAAAAFAAAAAAAAA-w\0A"] {
        assert_eq!(parse(text.as_bytes()).unwrap().text(), "U1.AwAAAAAAAAAFAAAAAAAAA-w", "{text:?}");
    }
    // any other character is skipped, but a text of a multiple of four of them with no "=" is refused
    for at in [0, 1, 4, 11, 22, 23] {
        for skipped in 0..10 {
            let text = format!("U1.{}{}{}", &body[..at], "!".repeat(skipped), &body[at..]);
            assert_eq!(parse(text.as_bytes()).is_ok(), skipped % 4 != 1, "{text}");
            assert_eq!(parse(format!("{text}=").as_bytes()).unwrap().text(), format!("U1.{body}"));
        }
    }
    let error = |text: &str| parse(text.as_bytes()).err().unwrap();
    for text in ["", "U1", "U1.", "U1.\0AwAA", "u1.AwAAAAAAAAAFAAAAAAAAAJw", "U2.AwAAAAAAAAAFAAAAAAAAAJw", " U1.AwAAAAAAAAAFAAAAAAAAAJw", "5"] {
        assert_eq!(error(text), "User string is missing required prefix", "{text:?}");
    }
    for length in (1..=32).filter(|&length| length != 23) {
        assert_eq!(error(&format!("U1.{}", &digits[..length])), "User string has invalid payload length", "{length}");
    }
    for text in ["U1.=", "U1.!", "U1.AwAAAAAAAAAF=AAAAAAAAAJw", "U1.AwAAAAAAAAAF\0AAAAAAAAAJw", "U1.AwAAAAAAAAAF.AAAAAAAAAJw"] {
        assert_eq!(error(text), "User string has invalid payload length", "{text:?}");
    }
    for text in ["U1.AAAAAAAAAAAFAAAAAAAAAJw", "U1.AgAAAAAAAAAFAAAAAAAAAJw", "U1.BAAAAAAAAAAFAAAAAAAAAJw", "U1._wAAAAAAAAAFAAAAAAAAAJw"] {
        assert_eq!(error(text), "User string has invalid domain type", "{text:?}");
    }
}

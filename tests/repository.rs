//! The files that add Shuriken's Flatpak repository and install the app
//! (`specs/011-flatpak-repository.md`, FR-3 to FR-5 and Acceptance criteria), and the file that
//! installs its `devel` branch (`specs/014-devel-channel.md`, FR-7).

const PUBLIC_KEY: &str = include_str!("../flatpak/repository-key.asc");
const REPOSITORY_FILE: &str = include_str!("../flatpak/shuriken.flatpakrepo");
const INSTALL_FILE: &str = include_str!("../flatpak/io.github.marc0der.Shuriken.flatpakref");
const DEVEL_INSTALL_FILE: &str =
    include_str!("../flatpak/io.github.marc0der.Shuriken-devel.flatpakref");
const BUILD_SCRIPT: &str = include_str!("../flatpak/build-repository.sh");
const DEVEL_WORKFLOW: &str = include_str!("../.github/workflows/devel.yml");
const REPOSITORY_WORKFLOW: &str = include_str!("../.github/workflows/repository.yml");

const REPOSITORY_URL: &str = "https://marc0der.github.io/shuriken/flatpak/repo/";
const HOMEPAGE: &str = "https://github.com/marc0der/shuriken";
const FLATHUB: &str = "https://dl.flathub.org/repo/flathub.flatpakrepo";

const BEGIN: &str = "-----BEGIN PGP PUBLIC KEY BLOCK-----";
const END: &str = "-----END PGP PUBLIC KEY BLOCK-----";

/// The base64 of the one public key block in the armored text, its lines joined, and the base64
/// of its checksum line without the `=`; `None` unless the text holds that one block and no other.
fn armored_key(armor: &str) -> Option<(String, &str)> {
    if armor.matches("-----BEGIN ").count() != 1 || armor.matches(END).count() != 1 {
        return None;
    }
    let block = armor.split_once(BEGIN)?.1.split_once(END)?.0;
    // Armor headers, such as `Comment:`, end at the first blank line (RFC 4880, 6.2).
    let (_, data) = block.split_once("\n\n")?;
    let mut body = String::new();
    let mut checksum = None;
    for line in data.lines().map(str::trim).filter(|line| !line.is_empty()) {
        match (line.strip_prefix('='), checksum) {
            (Some(sum), None) => checksum = Some(sum),
            (None, None) => body.push_str(line),
            _ => return None,
        }
    }
    Some((body, checksum?))
}

/// The bytes the standard base64 text encodes, or `None` when it holds another character.
fn base64_decode(text: &str) -> Option<Vec<u8>> {
    const ALPHABET: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut bytes = Vec::new();
    let mut buffer = 0u32;
    let mut bits = 0;
    for character in text.trim_end_matches('=').bytes() {
        let value = ALPHABET.iter().position(|&letter| letter == character)?;
        buffer = (buffer << 6) | u32::try_from(value).ok()?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from(buffer >> bits).ok()?);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(bytes)
}

/// The CRC-24 of OpenPGP's ASCII armor (RFC 4880, 6.1).
fn crc24(bytes: &[u8]) -> u32 {
    let mut crc: u32 = 0xB7_04CE;
    for &byte in bytes {
        crc ^= u32::from(byte) << 16;
        for _ in 0..8 {
            crc <<= 1;
            if crc & 0x100_0000 != 0 {
                crc ^= 0x186_4CFB;
            }
        }
    }
    crc & 0xFF_FFFF
}

/// Whether the checksum line's base64 is the CRC-24 of the bytes the body's base64 encodes.
fn checksum_matches(body: &str, checksum: &str) -> bool {
    let (Some(data), Some(sum)) = (base64_decode(body), base64_decode(checksum)) else {
        return false;
    };
    let [high, middle, low] = sum[..] else {
        return false;
    };
    crc24(&data) == u32::from_be_bytes([0, high, middle, low])
}

/// The value of a `key=value` line of a Flatpak key file.
fn value<'a>(file: &'a str, key: &str) -> Option<&'a str> {
    file.lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
}

#[test]
fn crc24_of_nothing_is_its_initial_value() {
    assert_eq!(crc24(b""), 0xB7_04CE);
}

#[test]
fn crc24_of_the_standard_check_input_is_its_check_value() {
    assert_eq!(crc24(b"123456789"), 0x21_CF02);
}

#[test]
fn base64_decode_reads_padded_and_unpadded_text() {
    assert_eq!(base64_decode("TWFu").unwrap(), b"Man");
    assert_eq!(base64_decode("TWE=").unwrap(), b"Ma");
    assert_eq!(base64_decode("TQ==").unwrap(), b"M");
    assert_eq!(base64_decode("+/+/").unwrap(), [0xFB, 0xFF, 0xBF]);
}

#[test]
fn base64_decode_rejects_a_character_outside_the_alphabet() {
    assert_eq!(base64_decode("TW-u"), None);
}

#[test]
fn armored_key_skips_armor_headers_and_joins_the_body_lines() {
    let armor = format!("{BEGIN}\nComment: test\n\nTWFu\nTWFu\n=AAAA\n{END}\n");
    assert_eq!(armored_key(&armor), Some(("TWFuTWFu".to_owned(), "AAAA")));
}

#[test]
fn armored_key_rejects_a_second_block() {
    let secret = "-----BEGIN PGP PRIVATE KEY BLOCK-----\n\nTWFu\n=AAAA\n-----END PGP PRIVATE KEY BLOCK-----\n";
    let armor = format!("{BEGIN}\n\nTWFu\n=AAAA\n{END}\n{secret}");
    assert_eq!(armored_key(&armor), None);
}

#[test]
fn armored_key_rejects_a_body_line_after_the_checksum() {
    let armor = format!("{BEGIN}\n\nTWFu\n=AAAA\nTWFu\n{END}\n");
    assert_eq!(armored_key(&armor), None);
}

#[test]
fn the_public_key_file_holds_one_public_key_block_and_nothing_else() {
    assert!(armored_key(PUBLIC_KEY).is_some(), "{PUBLIC_KEY}");
}

#[test]
fn the_public_key_checksum_matches_its_body() {
    let (body, checksum) = armored_key(PUBLIC_KEY).unwrap();
    assert!(checksum_matches(&body, checksum));
}

#[test]
fn a_changed_key_body_fails_its_checksum() {
    let (body, checksum) = armored_key(PUBLIC_KEY).unwrap();
    let changed = body.replacen('m', "n", 1);
    assert_ne!(changed, body);
    assert!(!checksum_matches(&changed, checksum));
}

#[test]
fn the_repository_file_carries_the_public_key() {
    let (body, _) = armored_key(PUBLIC_KEY).unwrap();
    assert_eq!(value(REPOSITORY_FILE, "GPGKey"), Some(body.as_str()));
}

#[test]
fn the_install_file_carries_the_public_key() {
    let (body, _) = armored_key(PUBLIC_KEY).unwrap();
    assert_eq!(value(INSTALL_FILE, "GPGKey"), Some(body.as_str()));
}

#[test]
fn the_repository_file_adds_the_repository_titled_shuriken() {
    assert_eq!(REPOSITORY_FILE.lines().next(), Some("[Flatpak Repo]"));
    assert_eq!(value(REPOSITORY_FILE, "Title"), Some("Shuriken"));
    assert_eq!(value(REPOSITORY_FILE, "Url"), Some(REPOSITORY_URL));
    assert_eq!(value(REPOSITORY_FILE, "Homepage"), Some(HOMEPAGE));
}

#[test]
fn the_install_file_installs_shuriken_on_stable_from_the_repository() {
    assert_eq!(INSTALL_FILE.lines().next(), Some("[Flatpak Ref]"));
    assert_eq!(
        value(INSTALL_FILE, "Name"),
        Some("io.github.marc0der.Shuriken")
    );
    assert_eq!(value(INSTALL_FILE, "Branch"), Some("stable"));
    assert_eq!(value(INSTALL_FILE, "Url"), Some(REPOSITORY_URL));
    assert_eq!(value(INSTALL_FILE, "SuggestRemoteName"), Some("shuriken"));
    assert_eq!(value(INSTALL_FILE, "IsRuntime"), Some("false"));
}

#[test]
fn the_install_file_takes_the_runtime_from_flathub() {
    assert_eq!(value(INSTALL_FILE, "RuntimeRepo"), Some(FLATHUB));
}

#[test]
fn the_devel_install_file_differs_from_the_install_file_only_by_its_branch() {
    assert_eq!(value(DEVEL_INSTALL_FILE, "Branch"), Some("devel"));
    assert_eq!(
        DEVEL_INSTALL_FILE.replace("Branch=devel", "Branch=stable"),
        INSTALL_FILE
    );
}

#[test]
fn the_site_serves_the_devel_install_file() {
    assert!(BUILD_SCRIPT.contains("\"$folder/$app_id-devel.flatpakref\""));
    let url =
        "https://marc0der.github.io/shuriken/flatpak/io.github.marc0der.Shuriken-devel.flatpakref";
    let devel_line = format!("\n  FLATPAKREF: {url}\n");
    assert!(DEVEL_WORKFLOW.contains(&devel_line), "{devel_line}");
    let repository_line = format!("\n  DEVEL_FLATPAKREF: {url}\n");
    assert!(
        REPOSITORY_WORKFLOW.contains(&repository_line),
        "{repository_line}"
    );
}

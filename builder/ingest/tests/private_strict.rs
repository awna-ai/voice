use std::{
    fs,
    os::unix::fs::{PermissionsExt, symlink},
};
use voice_ingest::private::{Strict, classify, read_private_strict_at_max, write_private_at};

#[test]
fn metadata_requires_regular_owner_only_small_files() {
    for (regular, mode, uid, size, expected) in [
        (true, 0o600, 11, 1, Strict::Owner),
        (true, 0o644, 10, 1, Strict::Mode(0o644)),
        (true, 0o400, 10, 1, Strict::Mode(0o400)),
        (true, 0o700, 10, 1, Strict::Mode(0o700)),
        (false, 0o600, 10, 1, Strict::NotRegular),
        (true, 0o600, 10, 65, Strict::TooBig),
    ] {
        assert_eq!(classify(regular, mode, uid, 10, size, 64), Some(expected));
    }
    assert_eq!(classify(true, 0o600, 10, 10, 64, 64), None);
}

#[test]
fn strict_read_distinguishes_links_modes_missing_and_bytes() {
    let home = std::env::temp_dir().join(format!("voice-strict-{}", std::process::id()));
    fs::create_dir_all(&home).unwrap();
    let path = write_private_at(&home, "wren", Some("growth"), "valid.json", b"{}").unwrap();
    let read = |name| read_private_strict_at_max(&home, "wren", Some("growth"), name, 64).unwrap();
    symlink(&path, path.with_file_name("link.json")).unwrap();
    let link = read("link.json");
    let bytes = read("valid.json");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    let mode = read("valid.json");
    let missing = read("missing.json");
    fs::remove_dir_all(&home).unwrap();
    assert_eq!(link, Strict::Link);
    assert_eq!(mode, Strict::Mode(0o644));
    assert_eq!(missing, Strict::Missing);
    assert_eq!(bytes, Strict::Bytes(b"{}".to_vec()));
}

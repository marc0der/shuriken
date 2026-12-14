const METAINFO: &str = include_str!("../flatpak/io.github.marc0der.Shuriken.metainfo.xml");

/// The `version` attribute of the first `release` element, the newest release by AppStream order.
fn first_release_version(metainfo: &str) -> Option<&str> {
    let release = &metainfo[metainfo.find("<release ")?..];
    let release = &release[..release.find('>')?];
    let version = &release[release.find("version=\"")? + "version=\"".len()..];
    Some(&version[..version.find('"')?])
}

#[test]
fn the_first_metainfo_release_is_the_cargo_version() {
    assert_eq!(
        first_release_version(METAINFO),
        Some(env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn first_release_version_skips_the_releases_element_and_later_releases() {
    let metainfo = r#"<releases>
    <release date="2026-12-20" version="0.2.0"/>
    <release version="0.1.0" date="2026-12-14"/>
  </releases>"#;
    assert_eq!(first_release_version(metainfo), Some("0.2.0"));
}

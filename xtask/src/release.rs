//! The metainfo entry of a release (`specs/010-versioned-releases.md`, FR-3 and FR-7).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// The repository root, which the metainfo path is relative to.
const REPOSITORY_ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/..");
const METAINFO: &str = "flatpak/io.github.marc0der.Shuriken.metainfo.xml";
const RELEASES_TAG: &str = "<releases>";
const RELEASE_TAG: &str = "<release ";

#[derive(Debug, thiserror::Error)]
pub(crate) enum ReleaseError {
    #[error("cannot read the metainfo {}: {source}", metainfo.display())]
    Unreadable {
        metainfo: PathBuf,
        source: io::Error,
    },
    #[error("the metainfo {} has no `{RELEASES_TAG}` element", metainfo.display())]
    NoReleases { metainfo: PathBuf },
    #[error("the metainfo {} lists {version} below its newest release already", metainfo.display())]
    OlderEntry { metainfo: PathBuf, version: String },
    #[error("cannot write the metainfo {}: {source}", metainfo.display())]
    Unwritable {
        metainfo: PathBuf,
        source: io::Error,
    },
}

/// How [`record`] changed the metainfo.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Recorded {
    /// A new entry went on top of `<releases>` (FR-3).
    Added,
    /// The newest entry had the version already and got the new date (FR-7).
    Redated,
}

/// Why [`record`] left the metainfo text alone.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Unrecorded {
    NoReleases,
    /// An entry below the newest one has the version.
    OlderEntry,
}

/// `metainfo` with a release of `version` on `date` (`YYYY-MM-DD`) as its newest entry. When the
/// newest entry has `version` already, it gets `date`; otherwise a new entry goes on top of
/// `<releases>`, at the indent of the entry below it.
pub(crate) fn record(
    metainfo: &str,
    version: &str,
    date: &str,
) -> Result<(String, Recorded), Unrecorded> {
    let releases_end =
        metainfo.find(RELEASES_TAG).ok_or(Unrecorded::NoReleases)? + RELEASES_TAG.len();
    let entries: Vec<(usize, &str)> = metainfo[releases_end..]
        .match_indices(RELEASE_TAG)
        .map(|(offset, _)| releases_end + offset)
        .map(|start| (start, entry_at(metainfo, start)))
        .collect();
    if let Some(&(start, entry)) = entries.first()
        && attribute(entry, "version") == Some(version)
    {
        let redated = with_attribute(entry, "date", date);
        let end = start + entry.len();
        let text = format!("{}{redated}{}", &metainfo[..start], &metainfo[end..]);
        return Ok((text, Recorded::Redated));
    }
    if entries
        .iter()
        .any(|(_, entry)| attribute(entry, "version") == Some(version))
    {
        return Err(Unrecorded::OlderEntry);
    }
    let indent = match entries.first() {
        Some(&(start, _)) => line_indent(metainfo, start).to_owned(),
        None => format!(
            "{}  ",
            line_indent(metainfo, releases_end - RELEASES_TAG.len())
        ),
    };
    let entry = format!("\n{indent}<release version=\"{version}\" date=\"{date}\"/>");
    let text = format!(
        "{}{entry}{}",
        &metainfo[..releases_end],
        &metainfo[releases_end..]
    );
    Ok((text, Recorded::Added))
}

/// The `<release ...>` tag that starts at `start`, up to and with its `>`.
fn entry_at(text: &str, start: usize) -> &str {
    let rest = &text[start..];
    rest.find('>').map_or(rest, |end| &rest[..=end])
}

/// The value of `name="..."` in `entry`.
fn attribute<'a>(entry: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let value = &entry[entry.find(&key)? + key.len()..];
    Some(&value[..value.find('"')?])
}

/// `entry` with `name` set to `value`: replaced where it has one, added after the version where
/// it has none.
fn with_attribute(entry: &str, name: &str, value: &str) -> String {
    let key = format!(" {name}=\"");
    if let Some(start) = entry.find(&key) {
        let value_start = start + key.len();
        if let Some(length) = entry[value_start..].find('"') {
            let value_end = value_start + length;
            return format!("{}{value}{}", &entry[..value_start], &entry[value_end..]);
        }
    }
    format!(
        "{}{key}{value}\"{}",
        RELEASE_TAG.trim_end(),
        &entry[RELEASE_TAG.len() - 1..]
    )
}

/// The whitespace that starts the line holding `position`.
fn line_indent(text: &str, position: usize) -> &str {
    let line_start = text[..position]
        .rfind('\n')
        .map_or(0, |newline| newline + 1);
    let line = &text[line_start..];
    &line[..line.len() - line.trim_start().len()]
}

/// Records a release of `version` on `date` in the repository's metainfo (FR-3 and FR-7).
pub(crate) fn record_in_repository(version: &str, date: &str) -> Result<Recorded, ReleaseError> {
    let metainfo = Path::new(REPOSITORY_ROOT).join(METAINFO);
    let text = fs::read_to_string(&metainfo).map_err(|source| ReleaseError::Unreadable {
        metainfo: metainfo.clone(),
        source,
    })?;
    let (recorded_text, recorded) = record(&text, version, date).map_err(|why| match why {
        Unrecorded::NoReleases => ReleaseError::NoReleases {
            metainfo: metainfo.clone(),
        },
        Unrecorded::OlderEntry => ReleaseError::OlderEntry {
            metainfo: metainfo.clone(),
            version: version.to_owned(),
        },
    })?;
    fs::write(&metainfo, recorded_text)
        .map_err(|source| ReleaseError::Unwritable { metainfo, source })?;
    Ok(recorded)
}

#[cfg(test)]
mod tests {
    use super::*;

    const METAINFO: &str = r#"<component>
  <releases>
    <release version="0.1.0" date="2026-12-14"/>
  </releases>
</component>
"#;

    #[test]
    fn a_new_version_goes_on_top_at_the_entries_indent() {
        let (text, recorded) = record(METAINFO, "0.1.1", "2026-12-20").unwrap();

        assert_eq!(recorded, Recorded::Added);
        assert_eq!(
            text,
            r#"<component>
  <releases>
    <release version="0.1.1" date="2026-12-20"/>
    <release version="0.1.0" date="2026-12-14"/>
  </releases>
</component>
"#
        );
    }

    #[test]
    fn the_newest_entry_of_the_version_gets_the_new_date() {
        let (text, recorded) = record(METAINFO, "0.1.0", "2026-12-16").unwrap();

        assert_eq!(recorded, Recorded::Redated);
        assert_eq!(text, METAINFO.replace("2026-12-14", "2026-12-16"));
    }

    #[test]
    fn redating_keeps_the_other_attributes_in_their_order() {
        let metainfo = r#"<releases>
  <release date="2026-12-14" version="0.1.0" type="stable"/>
</releases>"#;

        let (text, _) = record(metainfo, "0.1.0", "2026-12-16").unwrap();

        assert_eq!(text, metainfo.replace("2026-12-14", "2026-12-16"));
    }

    #[test]
    fn an_entry_without_a_date_gets_one() {
        let metainfo = r#"<releases>
  <release version="0.1.0"/>
</releases>"#;

        let (text, _) = record(metainfo, "0.1.0", "2026-12-16").unwrap();

        assert_eq!(
            text,
            r#"<releases>
  <release date="2026-12-16" version="0.1.0"/>
</releases>"#
        );
    }

    #[test]
    fn empty_releases_get_an_entry_indented_below_them() {
        let metainfo = "<component>\n  <releases>\n  </releases>\n</component>\n";

        let (text, recorded) = record(metainfo, "0.1.0", "2026-12-16").unwrap();

        assert_eq!(recorded, Recorded::Added);
        assert_eq!(
            text,
            "<component>\n  <releases>\n    <release version=\"0.1.0\" date=\"2026-12-16\"/>\n  </releases>\n</component>\n"
        );
    }

    #[test]
    fn a_metainfo_without_releases_is_left_alone() {
        let metainfo = "<component>\n  <name>Shuriken</name>\n</component>\n";

        assert_eq!(
            record(metainfo, "0.1.1", "2026-12-20"),
            Err(Unrecorded::NoReleases)
        );
    }

    #[test]
    fn a_version_listed_below_the_newest_entry_is_left_alone() {
        let (metainfo, _) = record(METAINFO, "0.1.1", "2026-12-20").unwrap();

        assert_eq!(
            record(&metainfo, "0.1.0", "2026-12-21"),
            Err(Unrecorded::OlderEntry)
        );
    }

    #[test]
    fn a_version_that_only_starts_like_the_newest_is_new() {
        let (text, recorded) = record(METAINFO, "0.1.0.1", "2026-12-20").unwrap();

        assert_eq!(recorded, Recorded::Added);
        assert!(text.contains("<release version=\"0.1.0.1\" date=\"2026-12-20\"/>"));
    }
}

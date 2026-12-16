//! The counts of a run by operation and area, which `--counts-json` writes.
//!
//! The document names each case by a key that does not depend on where the
//! runner ran: the name of its root directory, then its path below that root,
//! such as `formats/jobshop/cases/jsplib`. Its `case_digest` fingerprints the
//! keys and operations of every selected case, so a reader can tell whether the
//! counts still describe a case tree without running a driver.
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::case::Operation;
use crate::report::CaseStatus;

/// The version of the document's shape.
pub const SCHEMA: u32 = 1;

#[derive(Debug, PartialEq, Serialize)]
pub struct Counts {
    pub schema: u32,
    pub version: String,
    /// The common suite version declared by the selected manifests.
    pub suite_version: String,
    /// The driver ID whose known failures the run applied.
    pub driver_id: Option<String>,
    /// The directory name of each case root, in the order given.
    pub roots: Vec<String>,
    /// `fnv1a64:` and 16 hexadecimal digits; see [`case_digest`].
    pub case_digest: String,
    pub total: Tally,
    pub operations: Operations,
    /// Keyed by the root's name and the first directory below it, such as
    /// `0.1/dzn` or `formats/jobshop`; a case directly in a root counts under
    /// the root's name.
    pub areas: BTreeMap<String, Tally>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Tally {
    pub passed: usize,
    /// Failures and unexpected passes.
    pub failed: usize,
    /// Known failures and unrepresentable cases of the selected driver.
    pub exempted: usize,
    /// Cases that `--skip` left out.
    pub skipped: usize,
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Operations {
    pub parse: Tally,
    pub read: Tally,
    #[serde(skip_serializing_if = "Tally::is_empty")]
    pub read_all: Tally,
    pub catalog: Tally,
    pub dzn: Tally,
}

/// One selected case as the counts see it; `status` is `None` for a skip.
#[derive(Debug)]
pub(crate) struct CountedCase {
    pub path: PathBuf,
    pub operation: Operation,
    pub status: Option<CaseStatus>,
}

impl Tally {
    fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn add(&mut self, status: Option<CaseStatus>) {
        let count = match status {
            None => &mut self.skipped,
            Some(CaseStatus::Pass) => &mut self.passed,
            Some(CaseStatus::Fail | CaseStatus::UnexpectedPass) => &mut self.failed,
            Some(CaseStatus::KnownFailure | CaseStatus::Unrepresentable) => &mut self.exempted,
        };
        *count += 1;
    }
}

impl Operations {
    fn get_mut(&mut self, operation: Operation) -> &mut Tally {
        match operation {
            Operation::Parse => &mut self.parse,
            Operation::Read => &mut self.read,
            Operation::ReadAll => &mut self.read_all,
            Operation::Catalog => &mut self.catalog,
            Operation::Dzn => &mut self.dzn,
        }
    }
}

impl Counts {
    /// Counts `cases`, each of which lies in one of the canonical `roots`.
    pub(crate) fn new(
        version: &str,
        suite_version: &str,
        driver_id: Option<&str>,
        roots: &[PathBuf],
        cases: &[CountedCase],
    ) -> Self {
        let mut counts = Counts {
            schema: SCHEMA,
            version: version.into(),
            suite_version: suite_version.into(),
            driver_id: driver_id.map(Into::into),
            roots: roots.iter().map(|root| root_name(root)).collect(),
            case_digest: String::new(),
            total: Tally::default(),
            operations: Operations::default(),
            areas: BTreeMap::new(),
        };
        let mut keyed = Vec::new();
        for case in cases {
            let key = CaseKey::new(roots, &case.path);
            counts.total.add(case.status);
            counts.operations.get_mut(case.operation).add(case.status);
            counts.areas.entry(key.area).or_default().add(case.status);
            keyed.push((key.name, case.operation));
        }
        counts.case_digest = case_digest(keyed);
        counts
    }

    /// The document as pretty-printed JSON with a final newline.
    pub fn to_json(&self) -> String {
        let mut text = serde_json::to_string_pretty(self).expect("counts serialize to JSON");
        text.push('\n');
        text
    }
}

/// A case's name and area, which do not depend on where its root lies.
struct CaseKey {
    name: String,
    area: String,
}

impl CaseKey {
    fn new(roots: &[PathBuf], case: &Path) -> Self {
        let (root, relative) = roots
            .iter()
            .find_map(|root| Some((root, case.strip_prefix(root).ok()?)))
            .expect("discovery finds cases only in their roots");
        let root = root_name(root);
        let parts: Vec<String> = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        let area = match parts.as_slice() {
            [first, _, ..] => format!("{root}/{first}"),
            _ => root.clone(),
        };
        let name = std::iter::once(root)
            .chain(parts)
            .collect::<Vec<_>>()
            .join("/");
        CaseKey { name, area }
    }
}

fn root_name(root: &Path) -> String {
    root.file_name()
        .unwrap_or(root.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// FNV-1a with 64 bits over one `KEY TAB OPERATION LF` line per case, in the
/// byte order of the keys.
fn case_digest(mut cases: Vec<(String, Operation)>) -> String {
    cases.sort_by(|left, right| left.0.cmp(&right.0));
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for (name, operation) in &cases {
        for byte in format!("{name}\t{}\n", operation.as_str()).bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
    format!("fnv1a64:{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn digest_is_fnv1a_of_sorted_lines() {
        // FNV-1a 64 of the empty input is its offset basis.
        assert_eq!(case_digest(Vec::new()), "fnv1a64:cbf29ce484222325");
        let forward = case_digest(vec![
            ("r/a".into(), Operation::Read),
            ("r/a-b".into(), Operation::Parse),
        ]);
        let backward = case_digest(vec![
            ("r/a-b".into(), Operation::Parse),
            ("r/a".into(), Operation::Read),
        ]);
        assert_eq!(forward, backward);
        assert_ne!(
            forward,
            case_digest(vec![
                ("r/a".into(), Operation::Read),
                ("r/a-b".into(), Operation::Dzn),
            ])
        );
    }

    #[test]
    fn keys_name_the_root_directory_and_the_area_below_it() {
        let roots = [PathBuf::from("/x/cases/0.1"), PathBuf::from("/y/formats")];
        let key = CaseKey::new(&roots, Path::new("/y/formats/jobshop/cases/jsplib"));
        assert_eq!(key.name, "formats/jobshop/cases/jsplib");
        assert_eq!(key.area, "formats/jobshop");
        let key = CaseKey::new(&roots, Path::new("/x/cases/0.1/smoke"));
        assert_eq!(key.name, "0.1/smoke");
        assert_eq!(key.area, "0.1");
        let key = CaseKey::new(&roots, Path::new("/x/cases/0.1"));
        assert_eq!(key.name, "0.1");
        assert_eq!(key.area, "0.1");
    }
}

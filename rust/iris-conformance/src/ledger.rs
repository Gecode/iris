//! Complete accounting between independent 0.1 and 1.0 case inventories.
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use crate::case::{self, Case};
use crate::conversion::converted_files;

pub struct Options {
    pub source: PathBuf,
    pub target: PathBuf,
    pub source_formats: Option<PathBuf>,
    pub target_formats: Option<PathBuf>,
    /// Root for repository-relative decision and difference links.
    pub repository: PathBuf,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Ledger {
    #[serde(default, rename = "case")]
    cases: Vec<Entry>,
    #[serde(default, rename = "retired_group")]
    groups: Vec<RetiredGroup>,
}

#[derive(Deserialize)]
#[serde(tag = "disposition", rename_all = "lowercase", deny_unknown_fields)]
enum Entry {
    Converted {
        source: String,
    },
    Rewritten {
        source: String,
    },
    Retired {
        source: String,
        reason: String,
        decision: String,
    },
}

impl Entry {
    fn source(&self) -> &str {
        match self {
            Self::Converted { source }
            | Self::Rewritten { source }
            | Self::Retired { source, .. } => source,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RetiredGroup {
    source: String,
    reason: String,
    decision: String,
}

/// Check both complete inventories. Nothing is written and no driver is run.
/// The ledger is required only when this command is explicitly requested.
pub fn check(options: &Options) -> Result<String, String> {
    let sources = inventory(&options.source, options.source_formats.as_deref(), "0.1")?;
    let targets = inventory(&options.target, options.target_formats.as_deref(), "1.0")?;
    let path = options.target.join("from-0.1.toml");
    let text = fs::read_to_string(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let ledger: Ledger = toml::from_str(&text).map_err(|error| error.to_string())?;
    let mut entries = BTreeMap::new();
    for entry in &ledger.cases {
        let source = entry.source();
        case::validate_case_id(source)?;
        if !sources.contains_key(source) {
            return Err(format!("ledger source {source:?} does not exist"));
        }
        if entries.insert(source.to_string(), entry).is_some() {
            return Err(format!("duplicate ledger source {source:?}"));
        }
        if let Entry::Retired {
            reason, decision, ..
        } = entry
        {
            check_retirement(reason, decision, &options.repository)?;
        }
    }
    let grouped = retired_examples(&ledger.groups, &sources, &options.repository)?;
    for source in sources.keys() {
        match (entries.contains_key(source), grouped.contains(source)) {
            (true, true) => {
                return Err(format!(
                    "duplicate ledger source {source:?} in retired group"
                ));
            }
            (false, false) => return Err(format!("missing ledger source {source:?}")),
            _ => {}
        }
    }
    let carried = carried_targets(&targets, &sources, &options.repository)?;
    let mut converted = 0;
    let mut rewritten = 0;
    let mut retired = grouped.len();
    for (source, entry) in entries {
        let target = carried.get(&source);
        if matches!(entry, Entry::Retired { .. }) {
            if target.is_some() {
                return Err(format!("retired source {source:?} has a carried target"));
            }
            retired += 1;
            continue;
        }
        let target =
            target.ok_or_else(|| format!("ledger source {source:?} has no carried target"))?;
        let metadata = case::load_metadata(target)?;
        let unchanged = matches_conversion(&sources[&source], target, &source)?;
        match entry {
            Entry::Converted { .. } => {
                if metadata.change.is_some() || !unchanged {
                    return Err(format!(
                        "converted source {source:?} must equal the supported conversion and have no change"
                    ));
                }
                converted += 1;
            }
            Entry::Rewritten { .. } => {
                if metadata.change.is_none() || unchanged {
                    return Err(format!(
                        "rewritten source {source:?} needs a change and must differ from conversion"
                    ));
                }
                rewritten += 1;
            }
            Entry::Retired { .. } => unreachable!("retirements handled above"),
        }
    }
    for source in carried.keys() {
        if grouped.contains(source) {
            return Err(format!("retired source {source:?} has a carried target"));
        }
    }
    Ok(format!(
        "Ledger: sources={} converted={converted} rewritten={rewritten} retired={retired} targets={} new={}\n",
        sources.len(),
        targets.len(),
        targets.len() - carried.len(),
    ))
}

fn inventory(
    root: &Path,
    formats: Option<&Path>,
    version: &str,
) -> Result<BTreeMap<String, PathBuf>, String> {
    let roots: Vec<PathBuf> = std::iter::once(root.to_path_buf())
        .chain(formats.map(Path::to_path_buf))
        .collect();
    let paths = case::discover_for_version(&roots, version, None)?;
    let root = root.canonicalize().map_err(|error| error.to_string())?;
    let formats = formats
        .map(Path::canonicalize)
        .transpose()
        .map_err(|error| error.to_string())?;
    let mut cases = BTreeMap::new();
    for path in paths {
        Case::load(&path, version)?;
        let id = if let Some(relative) = formats
            .as_ref()
            .and_then(|root| path.strip_prefix(root).ok())
        {
            let parts: Vec<_> = relative.iter().collect();
            if parts.len() != 3 || parts[1] != "cases" {
                return Err(format!("{}: expected FORMAT/cases/CASE", path.display()));
            }
            format!(
                "formats/{}/{}",
                parts[0].to_string_lossy(),
                parts[2].to_string_lossy()
            )
        } else {
            path.strip_prefix(&root)
                .map_err(|error| error.to_string())?
                .to_string_lossy()
                .replace('\\', "/")
        };
        case::validate_case_id(&id)?;
        if cases.insert(id.clone(), path).is_some() {
            return Err(format!("duplicate inventory identifier {id:?}"));
        }
    }
    Ok(cases)
}

fn retired_examples(
    groups: &[RetiredGroup],
    sources: &BTreeMap<String, PathBuf>,
    repository: &Path,
) -> Result<BTreeSet<String>, String> {
    if groups.len() > 1 {
        return Err("duplicate spec-examples retirement group".into());
    }
    let mut retired = BTreeSet::new();
    for group in groups {
        if group.source != "spec-examples" {
            return Err("only spec-examples may be retired as a group".into());
        }
        check_retirement(&group.reason, &group.decision, repository)?;
        retired.extend(
            sources
                .keys()
                .filter(|id| id.starts_with("spec-examples/"))
                .cloned(),
        );
        if retired.is_empty() {
            return Err("spec-examples retirement group matches no source cases".into());
        }
    }
    if groups.is_empty() && sources.keys().any(|id| id.starts_with("spec-examples/")) {
        return Err("spec-examples must be retired as a group".into());
    }
    Ok(retired)
}

fn carried_targets(
    targets: &BTreeMap<String, PathBuf>,
    sources: &BTreeMap<String, PathBuf>,
    repository: &Path,
) -> Result<BTreeMap<String, PathBuf>, String> {
    let mut carried = BTreeMap::new();
    for (id, path) in targets {
        let metadata = case::load_metadata(path)?;
        if metadata
            .known_failure
            .iter()
            .any(|known| known.driver.starts_with("gecode-"))
        {
            return Err(format!("{id}: Gecode annotations belong to the 0.1 suite"));
        }
        if let Some(change) = &metadata.change {
            check_link(change, repository, true)?;
        }
        let Some(source) = metadata.carried_from else {
            continue;
        };
        if !sources.contains_key(&source) {
            return Err(format!(
                "{id}: carried_from source {source:?} does not exist"
            ));
        }
        if carried.insert(source.clone(), path.clone()).is_some() {
            return Err(format!("duplicate carried_from {source:?}"));
        }
    }
    Ok(carried)
}

fn check_retirement(reason: &str, decision: &str, repository: &Path) -> Result<(), String> {
    if reason.trim().is_empty() {
        return Err("retirement reason must be nonempty".into());
    }
    check_link(decision, repository, false)
}

fn check_link(link: &str, repository: &Path, change: bool) -> Result<(), String> {
    let (file, anchor) = link
        .split_once('#')
        .map_or((link, None), |(file, anchor)| (file, Some(anchor)));
    case::validate_case_id(file)?;
    if !file.ends_with(".md")
        || (change && (file != "spec/1.0/appendix-a-from-0.1.md" || anchor.is_none()))
        || (!change && !file.starts_with("docs/adr/") && !file.starts_with("spec/1.0/"))
    {
        return Err(format!("invalid decision or difference link {link:?}"));
    }
    let text =
        fs::read_to_string(repository.join(file)).map_err(|error| format!("{link}: {error}"))?;
    if let Some(anchor) = anchor
        && !has_heading(&text, anchor)
    {
        return Err(format!("dangling heading link {link:?}"));
    }
    Ok(())
}

// The linked repository documents use ATX headings and backtick fences.
fn has_heading(document: &str, anchor: &str) -> bool {
    let mut fenced = false;
    for line in document.lines() {
        if line.starts_with("```") {
            fenced = !fenced;
            continue;
        }
        if fenced || !line.starts_with('#') {
            continue;
        }
        let heading = line.trim_start_matches('#');
        if !heading.starts_with(' ') {
            continue;
        }
        let slug: String = heading
            .trim()
            .to_lowercase()
            .chars()
            .filter_map(|c| {
                if c.is_alphanumeric() || matches!(c, '-' | '_') {
                    Some(c)
                } else if c.is_whitespace() {
                    Some('-')
                } else {
                    None
                }
            })
            .collect();
        if !anchor.is_empty() && slug == anchor {
            return true;
        }
    }
    false
}

fn matches_conversion(source: &Path, target: &Path, id: &str) -> Result<bool, String> {
    let Ok(converted) = converted_files(source, id) else {
        return Ok(false);
    };
    let mut actual = BTreeMap::new();
    read_files(target, target, &mut actual)?;
    let expected = converted
        .into_iter()
        .map(|(name, contents)| (name, contents.into_bytes()))
        .collect();
    Ok(normalize_files(actual)? == normalize_files(expected)?)
}

fn read_files(
    root: &Path,
    directory: &Path,
    files: &mut BTreeMap<String, Vec<u8>>,
) -> Result<(), String> {
    for entry in fs::read_dir(directory).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        let path = entry.path();
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            read_files(root, &path, files)?;
        } else {
            if !path.is_file() {
                return Err(format!(
                    "{}: expected a file, not a directory symlink",
                    path.display()
                ));
            }
            let name = path
                .strip_prefix(root)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            files.insert(name, fs::read(path).map_err(|error| error.to_string())?);
        }
    }
    Ok(())
}

fn normalize_files(
    mut files: BTreeMap<String, Vec<u8>>,
) -> Result<BTreeMap<String, Vec<u8>>, String> {
    for (name, bytes) in &mut files {
        if name == "case.toml" {
            let text = std::str::from_utf8(bytes).map_err(|error| error.to_string())?;
            let mut metadata: toml::Table =
                toml::from_str(text).map_err(|error| error.to_string())?;
            metadata.remove("change");
            *bytes = toml::to_string(&metadata)
                .map_err(|error| error.to_string())?
                .into_bytes();
        } else if name.ends_with(".json") {
            let value: serde_json::Value =
                serde_json::from_slice(bytes).map_err(|error| error.to_string())?;
            *bytes = serde_json::to_vec(&value).map_err(|error| error.to_string())?;
        }
    }
    Ok(files)
}

use std::collections::BTreeSet;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use crate::canonical::{Outcome, OutcomeKind, validate_params};
use crate::check_messages;

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Operation {
    Parse,
    #[default]
    Read,
    #[serde(rename = "read_all")]
    ReadAll,
    Catalog,
    Dzn,
}

impl Operation {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Parse => "parse",
            Self::Read => "read",
            Self::ReadAll => "read_all",
            Self::Catalog => "catalog",
            Self::Dzn => "dzn",
        }
    }
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Json,
    Dzn,
}

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CaseMetadata {
    #[serde(default)]
    pub operation: Operation,
    pub output: Option<OutputFormat>,
    pub selector: Option<Selector>,
    #[serde(default)]
    pub libraries: Vec<PathBuf>,
    pub requested_version: Option<String>,
    pub title: Option<String>,
    pub section: Option<String>,
    pub source: Option<String>,
    pub carried_from: Option<String>,
    pub change: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub known_failure: Vec<KnownFailureMetadata>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Selector {
    Index(i64),
    KeyInt(i64),
    KeyString(String),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KnownFailureMetadata {
    pub driver: String,
    pub outcome: KnownFailureKind,
    pub expected_file: Option<PathBuf>,
    pub reason: String,
    pub difference: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KnownFailureKind {
    Data,
    Parse,
    Dzn,
    Error,
    Unrepresentable,
}

#[derive(Debug)]
pub enum KnownFailureOutcome {
    Alternate(Outcome),
    Unrepresentable,
}

#[derive(Debug)]
pub struct Case {
    pub path: PathBuf,
    pub display_path: String,
    pub operation: Operation,
    pub output: OutputFormat,
    pub spec: PathBuf,
    pub input: Option<PathBuf>,
    pub params: Option<String>,
    pub selector: Option<Selector>,
    pub libraries: Vec<PathBuf>,
    pub requested_version: Option<String>,
    pub expected: Outcome,
    pub known_failures: Vec<KnownFailure>,
}

#[derive(Debug)]
pub struct KnownFailure {
    pub driver: String,
    pub expected: KnownFailureOutcome,
    pub reason: String,
    pub difference: Option<String>,
}

impl Case {
    pub fn load(path: &Path, version: &str) -> Result<Self, String> {
        let path = path.canonicalize().map_err(|error| error.to_string())?;
        let display_path = display_path(&path)?;
        let result = load_case(&path, version);
        result.map_err(|error| format!("{display_path}: {error}"))
    }

    pub fn success_kind(&self) -> OutcomeKind {
        success_kind(self.operation, self.output)
    }
}

fn load_case(path: &Path, version: &str) -> Result<Case, String> {
    let metadata = load_metadata(path)?;
    if version == "0.1"
        && (metadata.operation == Operation::ReadAll
            || metadata.selector.is_some()
            || !metadata.libraries.is_empty()
            || metadata.requested_version.is_some()
            || metadata.carried_from.is_some()
            || metadata.change.is_some())
    {
        return Err("1.0 case inputs are unavailable in 0.1".into());
    }
    if metadata.selector.is_some()
        && !matches!(metadata.operation, Operation::Read | Operation::Dzn)
    {
        return Err("selector requires read or dzn".into());
    }
    let mut libraries = Vec::new();
    for file in &metadata.libraries {
        if file.as_os_str().is_empty()
            || file
                .components()
                .any(|part| !matches!(part, Component::Normal(_)))
        {
            return Err("library path must be case-relative without ..".into());
        }
        let file = path.join(file);
        fs::read_to_string(&file).map_err(|error| format!("{}: {error}", file.display()))?;
        libraries.push(file);
    }
    let output = output_format(metadata.operation, metadata.output, version)?;
    let spec = spec_path(path)?;
    let input = input_path(path, metadata.operation)?;
    let params = load_params(path, metadata.operation)?;
    let success = success_kind(metadata.operation, output);
    let mut expected = load_primary(path, success, version)?;
    check_messages::fill(&spec, &mut expected)?;
    validate_envelope(metadata.operation, &expected)?;
    let known_failures = load_known_failures(
        path,
        metadata.known_failure,
        &expected,
        success,
        version,
        &spec,
    )?;
    Ok(Case {
        path: path.into(),
        display_path: display_path(path)?,
        operation: metadata.operation,
        output,
        spec,
        input,
        params,
        selector: metadata.selector,
        libraries,
        requested_version: metadata.requested_version,
        expected,
        known_failures,
    })
}

pub(crate) fn validate_envelope(operation: Operation, outcome: &Outcome) -> Result<(), String> {
    if let Outcome::DraftData(document) = outcome {
        let compatible = match operation {
            Operation::Catalog => document.get("catalog").is_some(),
            Operation::ReadAll => document["schema"].get("array").is_some(),
            _ => document["schema"].get("record").is_some(),
        };
        if !compatible {
            return Err("data envelope is incompatible with operation".into());
        }
    }
    Ok(())
}

fn spec_path(path: &Path) -> Result<PathBuf, String> {
    let specs: Vec<PathBuf> = ["spec.iris", "spec.bin"]
        .into_iter()
        .map(|name| path.join(name))
        .filter(|file| fs::symlink_metadata(file).is_ok())
        .collect();
    if specs.len() != 1 {
        return Err("exactly one spec.iris or spec.bin is required".into());
    }
    let spec = &specs[0];
    if !spec.is_file() {
        return Err("spec must be a file or file symlink".into());
    }
    if spec.ends_with("spec.iris") {
        let bytes = fs::read(spec).map_err(|error| error.to_string())?;
        std::str::from_utf8(&bytes)
            .map_err(|error| format!("spec.iris must be valid UTF-8 (use spec.bin): {error}"))?;
    }
    Ok(specs.into_iter().next().expect("one spec was validated"))
}

pub(crate) fn load_metadata(path: &Path) -> Result<CaseMetadata, String> {
    let metadata_path = path.join("case.toml");
    let metadata: CaseMetadata = if metadata_path.exists() {
        toml::from_str(&fs::read_to_string(metadata_path).map_err(|error| error.to_string())?)
            .map_err(|error| error.to_string())?
    } else {
        CaseMetadata::default()
    };
    for (key, value) in [
        ("title", &metadata.title),
        ("section", &metadata.section),
        ("source", &metadata.source),
    ] {
        if value.as_ref().is_some_and(|text| text.trim().is_empty()) {
            return Err(format!("{key} must be nonempty"));
        }
    }
    if let Some(source) = &metadata.carried_from {
        validate_case_id(source)?;
    }
    if let Some(change) = &metadata.change {
        if metadata.carried_from.is_none() {
            return Err("change requires carried_from".into());
        }
        if !change
            .strip_prefix("spec/1.0/appendix-a-from-0.1.md#")
            .is_some_and(|anchor| {
                !anchor.is_empty()
                    && anchor
                        .bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            })
        {
            return Err("change must link to an entry of the 1.0 differences appendix".into());
        }
    }
    Ok(metadata)
}

pub(crate) fn validate_case_id(id: &str) -> Result<(), String> {
    if id.is_empty()
        || id.split('/').any(|part| {
            part.is_empty()
                || matches!(part, "." | "..")
                || !part
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
    {
        return Err(format!("invalid case identifier {id:?}"));
    }
    Ok(())
}

fn output_format(
    operation: Operation,
    requested: Option<OutputFormat>,
    version: &str,
) -> Result<OutputFormat, String> {
    let output = requested.unwrap_or(if operation == Operation::Dzn {
        OutputFormat::Dzn
    } else {
        OutputFormat::Json
    });
    match (operation, output) {
        (Operation::Parse | Operation::Read | Operation::ReadAll, OutputFormat::Dzn)
        | (Operation::Dzn, OutputFormat::Json) => {
            return Err("incompatible operation and output".into());
        }
        (Operation::Catalog, OutputFormat::Dzn) if version == "1.0" => {
            return Err("catalog data has no dzn form in Iris 1.0".into());
        }
        _ => {}
    }
    Ok(output)
}

fn input_path(path: &Path, operation: Operation) -> Result<Option<PathBuf>, String> {
    let inputs: Vec<PathBuf> = ["input.txt", "input.bin"]
        .into_iter()
        .map(|name| path.join(name))
        .filter(|file| file.exists())
        .collect();
    if inputs.len() > 1 || (operation != Operation::Parse && inputs.len() != 1) {
        return Err("exactly one input.txt or input.bin is required (optional for parse)".into());
    }
    for input in &inputs {
        if !input.is_file() {
            return Err("input must be a file".into());
        }
    }
    if operation == Operation::Parse {
        return Ok(None);
    }
    Ok(inputs.into_iter().next())
}

fn load_params(path: &Path, operation: Operation) -> Result<Option<String>, String> {
    let params_path = path.join("params.json");
    let params = if params_path.exists() {
        let text = fs::read_to_string(params_path).map_err(|error| error.to_string())?;
        let empty = validate_params(&text)?;
        if operation == Operation::Parse && !empty {
            return Err("parse parameters must be absent or empty".into());
        }
        Some(text)
    } else {
        None
    };
    Ok(params)
}

fn load_primary(path: &Path, success: OutcomeKind, version: &str) -> Result<Outcome, String> {
    let files: Vec<&str> = ["expected.json", "expected.dzn", "error.json"]
        .into_iter()
        .filter(|name| path.join(name).exists())
        .collect();
    if files.len() != 1 {
        return Err("exactly one expected.json, expected.dzn or error.json is required".into());
    }
    let kind = match files[0] {
        "error.json" => OutcomeKind::Error,
        "expected.dzn" if success == OutcomeKind::Dzn => OutcomeKind::Dzn,
        "expected.json" if success != OutcomeKind::Dzn => success,
        _ => return Err("expectation file is incompatible with operation/output".into()),
    };
    load_expectation(&path.join(files[0]), kind, version)
}

fn success_kind(operation: Operation, output: OutputFormat) -> OutcomeKind {
    match (operation, output) {
        (Operation::Parse, _) => OutcomeKind::Parse,
        (_, OutputFormat::Dzn) => OutcomeKind::Dzn,
        _ => OutcomeKind::Data,
    }
}

fn load_expectation(path: &Path, kind: OutcomeKind, version: &str) -> Result<Outcome, String> {
    let bytes = fs::read(path).map_err(|error| format!("{}: {error}", path.display()))?;
    Outcome::decode(kind, &bytes, version).map_err(|error| format!("{}: {error}", path.display()))
}

fn load_known_failures(
    path: &Path,
    annotations: Vec<KnownFailureMetadata>,
    primary: &Outcome,
    success: OutcomeKind,
    version: &str,
    spec: &Path,
) -> Result<Vec<KnownFailure>, String> {
    let mut drivers = BTreeSet::new();
    let mut known = Vec::new();
    for annotation in annotations {
        if annotation.driver.trim().is_empty() || annotation.reason.trim().is_empty() {
            return Err("known_failure driver and reason must be nonempty".into());
        }
        if !drivers.insert(annotation.driver.clone()) {
            return Err(format!(
                "duplicate known_failure driver {:?}",
                annotation.driver
            ));
        }
        if annotation.driver.starts_with("gecode-")
            && !annotation
                .difference
                .as_deref()
                .is_some_and(is_difference_link)
        {
            return Err(
                "gecode- driver requires difference = spec/0.1/appendix-c-differences.md#c<N>-..."
                    .into(),
            );
        }
        if annotation
            .difference
            .as_ref()
            .is_some_and(|text| text.trim().is_empty())
        {
            return Err("difference must be nonempty when supplied".into());
        }
        let expected = load_known_outcome(path, &annotation, primary, success, version, spec)?;
        known.push(KnownFailure {
            driver: annotation.driver,
            expected,
            reason: annotation.reason,
            difference: annotation.difference,
        });
    }
    Ok(known)
}

fn load_known_outcome(
    path: &Path,
    annotation: &KnownFailureMetadata,
    primary: &Outcome,
    success: OutcomeKind,
    version: &str,
    spec: &Path,
) -> Result<KnownFailureOutcome, String> {
    let kind = match annotation.outcome {
        KnownFailureKind::Unrepresentable => {
            if !annotation.driver.starts_with("gecode-") {
                return Err("unrepresentable requires a gecode- driver".into());
            }
            if annotation.difference.as_deref()
                != Some("spec/0.1/appendix-c-differences.md#c1-unicode-strings")
            {
                return Err(
                    "unrepresentable requires the C.1 Unicode strings difference link".into(),
                );
            }
            if annotation.expected_file.is_some() {
                return Err("unrepresentable must not supply expected_file".into());
            }
            return Ok(KnownFailureOutcome::Unrepresentable);
        }
        KnownFailureKind::Data => OutcomeKind::Data,
        KnownFailureKind::Parse => OutcomeKind::Parse,
        KnownFailureKind::Dzn => OutcomeKind::Dzn,
        KnownFailureKind::Error => OutcomeKind::Error,
    };
    let file = annotation
        .expected_file
        .as_ref()
        .ok_or("known_failure alternate requires expected_file")?;
    if file.as_os_str().is_empty()
        || file
            .components()
            .any(|part| !matches!(part, Component::Normal(_) | Component::CurDir))
    {
        return Err("known_failure expected_file must be case-relative without ..".into());
    }
    if kind != OutcomeKind::Error && kind != success {
        return Err("known_failure outcome incompatible with operation/output".into());
    }
    let mut expected = load_expectation(&path.join(file), kind, version)?;
    check_messages::fill(spec, &mut expected)?;
    if &expected == primary {
        return Err("known_failure alternate must differ from primary outcome".into());
    }
    Ok(KnownFailureOutcome::Alternate(expected))
}

fn is_difference_link(link: &str) -> bool {
    let Some(anchor) = link.strip_prefix("spec/0.1/appendix-c-differences.md#c") else {
        return false;
    };
    let Some((number, slug)) = anchor.split_once('-') else {
        return false;
    };
    !number.is_empty()
        && number.bytes().all(|byte| byte.is_ascii_digit())
        && !slug.is_empty()
        && slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Discover files without a suite context, e.g. for freshly extracted examples.
pub fn discover(roots: &[PathBuf], filter: Option<&str>) -> Result<Vec<PathBuf>, String> {
    select(discover_paths(roots)?, filter)
}

/// Validate the entire selection before filtering or invoking any driver.
pub fn discover_for_version(
    roots: &[PathBuf],
    language: &str,
    filter: Option<&str>,
) -> Result<Vec<PathBuf>, String> {
    discover_suite(roots, language, filter).map(|(cases, _)| cases)
}

/// The selected cases and the common suite version of all their manifests.
pub(crate) fn discover_suite(
    roots: &[PathBuf],
    language: &str,
    filter: Option<&str>,
) -> Result<(Vec<PathBuf>, String), String> {
    validate_version(language)?;
    let cases = discover_paths(roots)?;
    let mut manifests = BTreeSet::new();
    for root in roots {
        let manifest = root.join("suite.toml");
        if manifest
            .try_exists()
            .map_err(|error| format!("{}: {error}", manifest.display()))?
        {
            manifests.insert(manifest.canonicalize().map_err(|error| error.to_string())?);
        }
    }
    for path in &cases {
        // Callers can pass a suite, an area, or even a single case.
        manifests.insert(enclosing_manifest(path)?);
    }
    let mut versions = BTreeSet::new();
    for manifest in manifests {
        versions.insert(
            check_manifest(&manifest, language)
                .map_err(|error| format!("{}: {error}", manifest.display()))?,
        );
    }
    if versions.len() != 1 {
        return Err(format!(
            "selection must name one suite version, found {versions:?}"
        ));
    }
    Ok((select(cases, filter)?, versions.pop_first().unwrap()))
}

pub(crate) fn validate_version(language: &str) -> Result<(), String> {
    if matches!(language, "0.1" | "1.0") {
        Ok(())
    } else {
        Err(format!("unsupported language version {language:?}"))
    }
}

fn enclosing_manifest(path: &Path) -> Result<PathBuf, String> {
    for dir in path.ancestors() {
        let manifest = dir.join("suite.toml");
        match fs::symlink_metadata(&manifest) {
            Ok(_) => return Ok(manifest),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("{}: {error}", manifest.display())),
        }
    }
    Err(format!("{}: no enclosing suite.toml", path.display()))
}

fn check_manifest(path: &Path, language: &str) -> Result<String, String> {
    #[derive(Deserialize)]
    struct Suite {
        language: String,
        version: String,
    }
    let text = fs::read_to_string(path).map_err(|error| error.to_string())?;
    let suite: Suite = toml::from_str(&text).map_err(|error| error.to_string())?;
    if suite.language != language {
        return Err(format!(
            "suite tests Iris {}, requested Iris {language}",
            suite.language
        ));
    }
    if !valid_suite_version(&suite.version, language) {
        return Err(format!(
            "invalid suite version {:?} for Iris {language}",
            suite.version
        ));
    }
    Ok(suite.version)
}

fn valid_suite_version(version: &str, language: &str) -> bool {
    fn number(part: &str) -> bool {
        !part.is_empty()
            && (part == "0" || !part.starts_with('0'))
            && part.bytes().all(|byte| byte.is_ascii_digit())
    }
    let Some(suffix) = version
        .strip_prefix(language)
        .and_then(|s| s.strip_prefix('.'))
    else {
        return false;
    };
    match suffix.split_once("-draft.") {
        Some((patch, draft)) => number(patch) && number(draft),
        None => number(suffix),
    }
}

fn discover_paths(roots: &[PathBuf]) -> Result<BTreeSet<PathBuf>, String> {
    let mut cases = BTreeSet::new();
    for root in roots {
        if !fs::symlink_metadata(root)
            .map_err(|error| format!("{}: {error}", root.display()))?
            .is_dir()
        {
            return Err(format!(
                "{}: root must be a directory, not a symlink",
                root.display()
            ));
        }
        discover_directory(root, &mut cases)?;
    }
    Ok(cases)
}

fn select(cases: BTreeSet<PathBuf>, filter: Option<&str>) -> Result<Vec<PathBuf>, String> {
    let mut selected = Vec::new();
    for path in cases {
        if filter.is_none_or(|pattern| display_path(&path).is_ok_and(|text| text.contains(pattern)))
        {
            selected.push(path);
        }
    }
    if selected.is_empty() {
        return Err("zero selected cases".into());
    }
    Ok(selected)
}

fn discover_directory(path: &Path, cases: &mut BTreeSet<PathBuf>) -> Result<(), String> {
    if ["spec.iris", "spec.bin", "case.toml"]
        .iter()
        .any(|name| fs::symlink_metadata(path.join(name)).is_ok())
    {
        cases.insert(path.canonicalize().map_err(|error| error.to_string())?);
        return Ok(());
    }
    for entry in fs::read_dir(path).map_err(|error| error.to_string())? {
        let entry = entry.map_err(|error| error.to_string())?;
        if entry
            .file_type()
            .map_err(|error| error.to_string())?
            .is_dir()
        {
            discover_directory(&entry.path(), cases)?;
        }
    }
    Ok(())
}

pub(crate) fn display_path(path: &Path) -> Result<String, String> {
    let cwd = std::env::current_dir()
        .map_err(|error| error.to_string())?
        .canonicalize()
        .map_err(|error| error.to_string())?;
    Ok(path
        .strip_prefix(cwd)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/"))
}

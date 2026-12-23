//! Input reading, expression evaluation, and owned column data for Iris 1.0.
//!
//! Callers use these items through `gecode-iris`, which re-exports them and
//! documents the stable surface; this crate is stable only through it.
//! Items hidden from the documentation are plumbing for the builder, the
//! command line and the language bindings.
mod call_site;
mod cancellation;
mod dzn;
mod error;
mod execute;
pub mod handle;
mod instances;
mod json;
pub mod record;
#[doc(hidden)]
pub mod summary;
mod value;

pub use call_site::CallSite;
#[doc(hidden)]
pub use call_site::CallSites;
pub use cancellation::{CancellationToken, ReadOptions};
pub use error::{ContextWitness, Error, ErrorCode, InputSpan, Location, PathElement};
use gecode_iris_sema::{Analysis, prepare::Statement};
pub use gecode_iris_sema::{BigInt, Library, LibraryValue, ParseBigIntError, TryFromBigIntError};
pub use gecode_iris_syntax::LanguageVersion;
use gecode_iris_syntax::{Parse, ParseError};
pub use handle::{Handle, NarrowingError};
pub use instances::{Catalog, CatalogEntry, InstanceKey, Instances, Selector};
use std::{collections::HashMap, fmt, path::Path};
pub use value::{AccessError, ColumnError, Data, Entry, Leaves, Value, ValueRef};

#[derive(Debug)]
pub struct Spec {
    source: String,
    analysis: Analysis,
    call_sites: CallSites,
    /// Declared last so the source tree is released after the prepared reader.
    parsed: Parse,
}
impl Spec {
    pub fn parse(source: &[u8], origin: &str) -> Result<Self, Failure> {
        Self::parse_with_libraries(source, origin, &[])
    }

    /// Parse a reader spec whose qualified names may use the constants of
    /// the host `libraries`, registered in order before names resolve.
    pub fn parse_with_libraries(
        source: &[u8],
        origin: &str,
        libraries: &[Library],
    ) -> Result<Self, Failure> {
        let parsed = gecode_iris_syntax::parse(source, origin, LanguageVersion::SUPPORTED)
            .map_err(|error| match error {
                ParseError::InvalidUtf8(diagnostic) => Failure::Language(Error::from_spec(
                    &gecode_iris_sema::Error::from(&diagnostic),
                )),
                ParseError::SourceTooLarge { len } => {
                    Failure::Host(HostError::SourceTooLarge { len })
                }
            })?;
        let analysis = gecode_iris_sema::analyze_with_libraries(&parsed, libraries);
        if let Some(error) = analysis.first_error() {
            // A nesting maximum of this implementation is a resource stop,
            // not a language error.
            if error.code
                == gecode_iris_sema::ErrorCode::Syntax(gecode_iris_syntax::DiagnosticCode::Nesting)
            {
                return Err(HostError::Nesting(Box::new(Error::from_spec(error))).into());
            }
            return Err(Error::from_spec(error).into());
        }
        Ok(Self {
            source: parsed.syntax().to_string(),
            parsed,
            analysis,
            call_sites: CallSites::new(),
        })
    }

    /// Attach the host call sites of this spec's statements, so that a failure
    /// while reading names them. A spec builder does this.
    #[doc(hidden)]
    pub fn with_call_sites(mut self, call_sites: CallSites) -> Self {
        self.call_sites = call_sites;
        self
    }

    /// The host call sites of this spec's statements. A spec parsed from text
    /// has none.
    #[doc(hidden)]
    pub fn call_sites(&self) -> &CallSites {
        &self.call_sites
    }

    /// The ordered result schema, resolved before any input is read.
    pub fn schema(&self) -> &record::Schema {
        &self
            .analysis
            .prepared
            .as_ref()
            .expect("Spec contains a prepared reader")
            .schema
    }

    /// The reader spec's format name, if declared.
    pub fn format_name(&self) -> Option<String> {
        self.parsed.format_name()
    }

    /// The text this reader spec was parsed from.
    pub fn source(&self) -> String {
        self.parsed.syntax().to_string()
    }

    pub fn read(&self, input: &[u8], origin: &str, params: &Params) -> Result<Data, Failure> {
        self.read_with_options(input, origin, params, &ReadOptions::default())
    }

    /// Read the only instance of `input`, or the whole file as one record
    /// when the reader spec has no `instances`.
    pub fn read_with_options(
        &self,
        input: &[u8],
        origin: &str,
        params: &Params,
        options: &ReadOptions,
    ) -> Result<Data, Failure> {
        self.selected(input, origin, params, None, options)
    }

    /// Read the instance of `input` that `selector` names, after validating
    /// the whole file. A file without `instances` has one instance, at index
    /// 0 and without a key. A key selector of the wrong type, or without a
    /// key path to select by, fails with `E-CALL-SELECTOR` before any input
    /// is read.
    pub fn read_instance(
        &self,
        input: &[u8],
        origin: &str,
        params: &Params,
        selector: &Selector,
        options: &ReadOptions,
    ) -> Result<Data, Failure> {
        self.selected(input, origin, params, Some(selector), options)
    }

    /// [`read_instance`](Self::read_instance) on the file at `path`, whose
    /// failures name the path as their input origin. A file that cannot be
    /// read fails with [`HostError::File`].
    pub fn read_instance_path(
        &self,
        path: impl AsRef<Path>,
        params: &Params,
        selector: &Selector,
        options: &ReadOptions,
    ) -> Result<Data, Failure> {
        let path = path.as_ref();
        let bytes = read_file(path)?;
        self.read_instance(&bytes, &path.to_string_lossy(), params, selector, options)
    }

    fn selected(
        &self,
        input: &[u8],
        origin: &str,
        params: &Params,
        selector: Option<&Selector>,
        options: &ReadOptions,
    ) -> Result<Data, Failure> {
        match self.run(
            input,
            origin,
            params,
            options,
            execute::Collect::Select(selector),
        )? {
            (execute::Outcome::Selected(record), work) => Ok(Data {
                work,
                ..Data::from_record(record)
            }),
            _ => unreachable!("a selection selects one record"),
        }
    }

    /// Every instance of `input` in file order, each with the shared prefix
    /// fields, after validating the whole file. A rejected instance fails the
    /// operation with the first rejection.
    pub fn read_all(
        &self,
        input: &[u8],
        origin: &str,
        params: &Params,
    ) -> Result<Instances, Failure> {
        self.read_all_with_options(input, origin, params, &ReadOptions::default())
    }

    pub fn read_all_with_options(
        &self,
        input: &[u8],
        origin: &str,
        params: &Params,
        options: &ReadOptions,
    ) -> Result<Instances, Failure> {
        match self
            .run(input, origin, params, options, execute::Collect::All)?
            .0
        {
            execute::Outcome::All(items) => Ok(Instances {
                schema: self.schema().clone(),
                items,
            }),
            _ => unreachable!("read-all reads every record"),
        }
    }

    pub fn read_all_path(
        &self,
        path: impl AsRef<Path>,
        params: &Params,
    ) -> Result<Instances, Failure> {
        let path = path.as_ref();
        let bytes = read_file(path)?;
        self.read_all(&bytes, &path.to_string_lossy(), params)
    }

    /// List the index, key and first failed check of every instance of
    /// `input`, after validating the whole file.
    pub fn catalog(&self, input: &[u8], origin: &str, params: &Params) -> Result<Catalog, Failure> {
        self.catalog_with_options(input, origin, params, &ReadOptions::default())
    }

    pub fn catalog_with_options(
        &self,
        input: &[u8],
        origin: &str,
        params: &Params,
        options: &ReadOptions,
    ) -> Result<Catalog, Failure> {
        match self
            .run(input, origin, params, options, execute::Collect::Catalog)?
            .0
        {
            execute::Outcome::Catalog(mut entries) => {
                for rejection in entries
                    .iter_mut()
                    .filter_map(|entry| entry.rejection.as_mut())
                {
                    self.call_sites.locate_error(rejection);
                }
                Ok(Catalog { entries })
            }
            _ => unreachable!("a catalog lists the instances"),
        }
    }

    pub fn catalog_path(
        &self,
        path: impl AsRef<Path>,
        params: &Params,
    ) -> Result<Catalog, Failure> {
        let path = path.as_ref();
        let bytes = read_file(path)?;
        self.catalog(&bytes, &path.to_string_lossy(), params)
    }

    pub fn read_path(&self, path: impl AsRef<Path>, params: &Params) -> Result<Data, Failure> {
        let path = path.as_ref();
        let bytes = read_file(path)?;
        self.read(&bytes, &path.to_string_lossy(), params)
    }

    /// The selector of the key that a command line or directive spells as
    /// `key`: an int key when the declared key, optional or not, is an int
    /// and `key` spells one, and otherwise a string key, which a read
    /// rejects with `E-CALL-SELECTOR` unless the declared key is a string.
    pub fn key_selector(&self, key: &str) -> Selector {
        let int = match self.key_schema().map(record::Schema::required) {
            Some(record::Schema::Int) => key.parse().ok(),
            _ => None,
        };
        Selector::Key(int.map_or_else(|| InstanceKey::String(key.to_owned()), InstanceKey::Int))
    }

    /// The key path's schema, an int or a string possibly optional, or
    /// `None` when instances have no key.
    pub fn key_schema(&self) -> Option<&record::Schema> {
        self.prepared()
            .instances
            .as_ref()
            .and_then(|instances| instances.key.as_ref())
            .map(|key| &key.schema)
    }

    fn prepared(&self) -> &gecode_iris_sema::prepare::Prepared {
        self.analysis
            .prepared
            .as_ref()
            .expect("Spec contains a valid prepared reader")
    }

    /// Run a whole-file operation after admitting the caller's parameters
    /// and selector, with the work units it charged.
    fn run(
        &self,
        input: &[u8],
        origin: &str,
        params: &Params,
        options: &ReadOptions,
        collect: execute::Collect<'_>,
    ) -> Result<(execute::Outcome, u64), Failure> {
        let result = (|| {
            let control = cancellation::Control::new(options);
            control.check()?;
            self.admit_params(params, &control)?;
            if let execute::Collect::Select(Some(selector)) = collect {
                self.admit_selector(selector)?;
            }
            execute::run(
                self.prepared(),
                &self.source,
                self.parsed.origin(),
                execute::Input {
                    bytes: input,
                    origin,
                },
                params,
                options,
                collect,
            )
        })();
        Self::finish_read(
            result.map_err(|failure| self.call_sites.locate(failure)),
            options,
        )
    }

    fn finish_read<T>(result: Result<T, Failure>, options: &ReadOptions) -> Result<T, Failure> {
        if matches!(result, Err(Failure::Language(_)))
            && options
                .cancellation
                .as_ref()
                .is_some_and(CancellationToken::is_cancelled)
        {
            return Err(HostError::Cancelled.into());
        }
        result
    }

    /// Fail unless a key selector has the type of the declared key.
    fn admit_selector(&self, selector: &Selector) -> Result<(), Failure> {
        let Selector::Key(key) = selector else {
            return Ok(());
        };
        let fits = matches!(
            (key, self.key_schema().map(record::Schema::required)),
            (InstanceKey::Int(_), Some(record::Schema::Int))
                | (InstanceKey::String(_), Some(record::Schema::String))
        );
        if fits {
            return Ok(());
        }
        Err(Error::caller(
            "E-CALL-SELECTOR",
            match (key, self.key_schema()) {
                (_, None) => "the reader spec declares no instance key to select by",
                (InstanceKey::Int(_), Some(_)) => "the instance key is a string, not an int",
                (InstanceKey::String(_), Some(_)) => "the instance key is an int, not a string",
            },
        )
        .into())
    }

    fn admit_params(
        &self,
        params: &Params,
        control: &cancellation::Control,
    ) -> Result<(), Failure> {
        let declared = self
            .prepared()
            .body
            .statements
            .iter()
            .filter_map(|statement| match statement {
                Statement::Param(parameter) => Some(parameter.name.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        if let Some((name, _)) = params
            .pairs
            .iter()
            .find(|(name, _)| !declared.contains(&name.as_str()))
        {
            control.check()?;
            return Err(Error::unknown_param(name, self.parsed.origin()).into());
        }
        Ok(())
    }
}

/// Caller parameters retain supplied order and exact string values.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Params {
    pairs: Vec<(String, String)>,
    positions: HashMap<String, usize>,
}
impl Params {
    pub fn new() -> Self {
        Self::default()
    }
    /// Set the parameter `name`, a string or a typed handle, to `value`, a
    /// string or a number. Numbers are formatted as the conversion in the
    /// Specification's section 9.2 expects.
    pub fn set(&mut self, name: impl ParamName, value: impl ParamValue) {
        let name = name.into_name();
        let value = value.into_value();
        if let Some(&index) = self.positions.get(&name) {
            self.pairs[index].1 = value;
        } else {
            self.positions.insert(name.clone(), self.pairs.len());
            self.pairs.push((name, value));
        }
    }
    pub fn get(&self, name: &str) -> Option<&str> {
        self.positions
            .get(name)
            .map(|&index| self.pairs[index].1.as_str())
    }
    pub fn pairs(&self) -> &[(String, String)] {
        &self.pairs
    }
}

/// A parameter's name: a string, or a builder's parameter handle.
pub trait ParamName {
    fn into_name(self) -> String;
}
impl ParamName for &str {
    fn into_name(self) -> String {
        self.into()
    }
}
impl ParamName for String {
    fn into_name(self) -> String {
        self
    }
}
impl ParamName for &String {
    fn into_name(self) -> String {
        self.clone()
    }
}

/// A parameter's value, kept as the exact string the caller supplies.
pub trait ParamValue {
    fn into_value(self) -> String;
}
impl ParamValue for &str {
    fn into_value(self) -> String {
        self.into()
    }
}
impl ParamValue for String {
    fn into_value(self) -> String {
        self
    }
}
impl ParamValue for &String {
    fn into_value(self) -> String {
        self.clone()
    }
}
macro_rules! numeric_param_values {
    ($($number:ty),*) => {$(
        impl ParamValue for $number {
            fn into_value(self) -> String {
                self.to_string()
            }
        }
    )*};
}
numeric_param_values!(i32, i64, u32, u64, usize);
impl ParamValue for f64 {
    /// Rust's shortest round-trip spelling, which section 9.2 converts back to
    /// the same number.
    fn into_value(self) -> String {
        format!("{self:?}")
    }
}

/// A language diagnostic, a host failure, or an unsupported implementation feature.
#[derive(Debug)]
#[non_exhaustive]
pub enum Failure {
    Language(Error),
    Host(HostError),
    Unsupported(UnsupportedFeature),
}
/// A host-side failure, separate from Iris language diagnostics and work budgets.
#[derive(Debug)]
#[non_exhaustive]
pub enum HostError {
    Cancelled,
    /// The work limit of [`ReadOptions::max_work`], or the host's memory,
    /// is exhausted.
    ResourceLimit,
    /// The reader spec nests deeper than this implementation follows, at the
    /// location that the error names.
    Nesting(Box<Error>),
    Io(std::io::Error),
    /// A file that a path form, such as `Spec::read_path` or
    /// `Spec::catalog_path`, could not read.
    /// `error` is the operating system's error, unchanged.
    File {
        path: std::path::PathBuf,
        error: std::io::Error,
    },
    SourceTooLarge {
        len: usize,
    },
}
#[derive(Debug)]
pub struct UnsupportedFeature {
    pub feature: &'static str,
    pub task: &'static str,
    pub range: gecode_iris_syntax::TextRange,
}
impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self::Language(error)
    }
}
/// A reader-spec or library failure, as [`Error`] converts it.
impl From<gecode_iris_sema::Error> for Failure {
    fn from(error: gecode_iris_sema::Error) -> Self {
        Self::Language(error.into())
    }
}
impl From<HostError> for Failure {
    fn from(error: HostError) -> Self {
        Self::Host(error)
    }
}
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Language(e) => e.fmt(f),
            Self::Host(e) => e.fmt(f),
            Self::Unsupported(e) => e.fmt(f),
        }
    }
}
/// Reads the file at `path`; a failure names the path.
fn read_file(path: &Path) -> Result<Vec<u8>, HostError> {
    std::fs::read(path).map_err(|error| HostError::File {
        path: path.to_path_buf(),
        error,
    })
}
impl fmt::Display for HostError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cancelled => f.write_str("reading cancelled by host"),
            Self::ResourceLimit => f.write_str("host resource limit exhausted"),
            Self::Nesting(error) => error.fmt(f),
            Self::Io(e) => e.fmt(f),
            Self::File { path, error } => write!(f, "{}: {error}", path.display()),
            Self::SourceTooLarge { len } => {
                write!(f, "source has {len} bytes, exceeding rowan's u32 capacity")
            }
        }
    }
}
impl fmt::Display for UnsupportedFeature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is not implemented yet ({})", self.feature, self.task)
    }
}
impl std::error::Error for Failure {}
impl std::error::Error for HostError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) | Self::File { error, .. } => Some(error),
            Self::Nesting(error) => Some(error),
            _ => None,
        }
    }
}
impl std::error::Error for UnsupportedFeature {}

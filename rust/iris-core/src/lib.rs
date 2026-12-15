//! Input reading, expression evaluation, and owned column data for Iris 0.1.
mod call_site;
mod cancellation;
mod dzn;
mod error;
mod eval;
pub mod handle;
mod input;
mod json;
mod numeric;
mod reader;
pub mod summary;
mod value;

pub use call_site::{CallSite, CallSites};
pub use cancellation::{CancellationToken, ReadOptions};
pub use error::{Error, ErrorCode, InputSpan, Location};
use gecode_iris_sema::Analysis;
pub use gecode_iris_syntax::LanguageVersion;
use gecode_iris_syntax::{Parse, ParseError};
pub use handle::Handle;
use std::{collections::HashMap, fmt, path::Path};
pub use value::{AccessError, ColumnError, Data, Entry, Leaves, Value, ValueRef};

#[derive(Debug)]
pub struct Spec {
    analysis: Analysis,
    index: reader::ModelIndex,
    call_sites: CallSites,
    /// Declared last, so that it is dropped after the syntax nodes of `index`
    /// and frees a deep tree without recursion.
    parsed: Parse,
}
impl Spec {
    pub fn parse(source: &[u8], origin: &str) -> Result<Self, Failure> {
        Self::parse_version(source, origin, LanguageVersion::SUPPORTED)
    }

    pub fn parse_version(
        source: &[u8],
        origin: &str,
        version: LanguageVersion,
    ) -> Result<Self, Failure> {
        let parsed =
            gecode_iris_syntax::parse(source, origin, version).map_err(|error| match error {
                ParseError::InvalidUtf8(diagnostic) => Failure::Language(Error::from_spec(
                    &gecode_iris_sema::Error::from(&diagnostic),
                )),
                ParseError::SourceTooLarge { len } => {
                    Failure::Host(HostError::SourceTooLarge { len })
                }
            })?;
        let analysis = gecode_iris_sema::analyze(&parsed);
        if let Some(error) = analysis.first_error() {
            return Err(Error::from_spec(error).into());
        }
        let index = reader::ModelIndex::new(&analysis.model, parsed.syntax());
        Ok(Self {
            parsed,
            analysis,
            index,
            call_sites: CallSites::new(),
        })
    }

    /// Attach the host call sites of this spec's statements, so that a failure
    /// while reading names them. A spec builder does this.
    pub fn with_call_sites(mut self, call_sites: CallSites) -> Self {
        self.call_sites = call_sites;
        self
    }

    /// The host call sites of this spec's statements. A spec parsed from text
    /// has none.
    pub fn call_sites(&self) -> &CallSites {
        &self.call_sites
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

    pub fn read_with_options(
        &self,
        input: &[u8],
        origin: &str,
        params: &Params,
        options: &ReadOptions,
    ) -> Result<Data, Failure> {
        let result = (|| {
            let control = cancellation::Control::new(options);
            control.check()?;
            self.admit_params(params, &control)?;
            let input = self.controlled_input(input, origin, control)?;
            reader::Interpreter::new(self, input)?
                .with_params(params)?
                .read()
        })();
        Self::finish_read(
            result.map_err(|failure| self.call_sites.locate(failure)),
            options,
        )
    }

    fn finish_read(result: Result<Data, Failure>, options: &ReadOptions) -> Result<Data, Failure> {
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

    /// Execute every instance and return its count, usable names, and rejections.
    pub fn catalog(&self, input: &[u8], origin: &str, params: &Params) -> Result<Data, Failure> {
        let result = (|| {
            reader::Interpreter::new(self, self.input(input, origin, params)?)?
                .with_params(params)?
                .catalog()
        })();
        result.map_err(|failure| self.call_sites.locate(failure))
    }

    pub fn catalog_path(&self, path: impl AsRef<Path>, params: &Params) -> Result<Data, Failure> {
        let path = path.as_ref();
        let bytes = read_file(path)?;
        self.catalog(&bytes, &path.to_string_lossy(), params)
    }

    fn input<'a>(
        &self,
        bytes: &'a [u8],
        origin: &'a str,
        params: &Params,
    ) -> Result<input::Input<'a>, Failure> {
        let control = cancellation::Control::default();
        self.admit_params(params, &control)?;
        self.controlled_input(bytes, origin, control)
    }

    fn controlled_input<'a>(
        &self,
        bytes: &'a [u8],
        origin: &'a str,
        control: cancellation::Control,
    ) -> Result<input::Input<'a>, Failure> {
        let mut input = input::Input::new(bytes, origin);
        input.control = control;
        if let Err(offset) = input.control.utf8(bytes)? {
            // Advance once rather than rescanning prefixes for a location.
            input.advance_to(offset)?;
            return Err(Error::input(
                ErrorCode::Utf8,
                "input is not valid UTF-8",
                &input,
                input.position(),
                None,
                None,
            )
            .into());
        }
        Ok(input)
    }

    pub fn read_path(&self, path: impl AsRef<Path>, params: &Params) -> Result<Data, Failure> {
        let path = path.as_ref();
        let bytes = read_file(path)?;
        self.read(&bytes, &path.to_string_lossy(), params)
    }

    fn admit_params(
        &self,
        params: &Params,
        control: &cancellation::Control,
    ) -> Result<(), Failure> {
        for (name, _) in &params.pairs {
            control.check()?;
            if self.index.param_name(name, control)?.is_none() {
                return Err(Error::unknown_param(name, self.parsed.origin()).into());
            }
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

/// A parameter's name: a string, or a handle whose name is used.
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
impl<H: Handle> ParamName for H {
    fn into_name(self) -> String {
        self.name().into()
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
    Io(std::io::Error),
    /// A file that `Spec::read_path` or `Spec::catalog_path` could not read.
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
            _ => None,
        }
    }
}
impl std::error::Error for UnsupportedFeature {}

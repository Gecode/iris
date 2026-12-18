//! Compile-time source checking for Iris reader specs.
//!
//! Invalid source reports the same preparation error as the CLI. Macro handles
//! remain unavailable until v1-044. The pattern macro still serves the builder's
//! construction checks while that API is ported.
use gecode_iris_syntax::{LanguageVersion, ParseError};
use proc_macro2::{Span, TokenStream};
use quote::quote;
use std::ops::Range;
use std::path::PathBuf;
use syn::{
    Ident, LitStr, Token, bracketed,
    parse::{Parse, ParseStream},
};

/// Check a reader spec and expand to its `Spec` and typed handles.
///
/// The input is `[CRATE_PATH] SOURCE`, where `CRATE_PATH` names the crate
/// that provides `Spec` and `build`, and `SOURCE` is a string literal or
/// `file = "PATH"`.
#[proc_macro]
pub fn iris(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand_invocation(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Parse a line pattern literal and expand to `Pattern` calls.
///
/// The input is `[CRATE_PATH] "LITERAL", NAME = EXPR, ...`, where `CRATE_PATH`
/// names the crate that provides `__private::Pattern`.
#[proc_macro]
pub fn pattern(input: proc_macro::TokenStream) -> proc_macro::TokenStream {
    expand_pattern(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

fn expand_invocation(input: TokenStream) -> syn::Result<TokenStream> {
    let invocation: Invocation = syn::parse2(input)?;
    let spec = load(&invocation.source)?;
    checked_source(&spec)?;
    let _ = &invocation.krate;
    Err(syn::Error::new(
        spec.source.literal().span(),
        "Iris 1.0 macro handles are not implemented yet (v1-044)",
    ))
}

/// One macro call: the path of the crate that provides `Spec` and `build`, and
/// the spec.
struct Invocation {
    krate: TokenStream,
    source: SpecSource,
}

/// Where the reader spec text comes from.
enum SpecSource {
    /// A string literal holding the spec text.
    Inline(LitStr),
    /// `file = "PATH"`, with PATH relative to `CARGO_MANIFEST_DIR`.
    File(LitStr),
}

const EXPECTED_SOURCE: &str = "expected a string literal or `file = \"PATH\"`";

impl Parse for Invocation {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let krate;
        bracketed!(krate in input);
        Ok(Self {
            krate: krate.parse()?,
            source: input.parse()?,
        })
    }
}

impl Parse for SpecSource {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let source = if input.peek(LitStr) {
            Self::Inline(input.parse()?)
        } else if input.peek(Ident) && input.peek2(Token![=]) {
            let key: Ident = input.parse()?;
            if key != "file" {
                return Err(syn::Error::new(
                    key.span(),
                    format!("unknown key `{key}`; {EXPECTED_SOURCE}"),
                ));
            }
            input.parse::<Token![=]>()?;
            Self::File(input.parse()?)
        } else {
            return Err(input.error(EXPECTED_SOURCE));
        };
        let literal = source.literal();
        if !literal.suffix().is_empty() {
            return Err(syn::Error::new(
                literal.span(),
                format!(
                    "unexpected suffix `{}` on the string literal",
                    literal.suffix()
                ),
            ));
        }
        if !input.is_empty() {
            return Err(input.error("unexpected tokens after the reader spec"));
        }
        Ok(source)
    }
}

impl SpecSource {
    fn literal(&self) -> &LitStr {
        match self {
            Self::Inline(literal) | Self::File(literal) => literal,
        }
    }
}

/// A reader spec's bytes and origin, and the expression that yields the same
/// bytes at run time.
struct LoadedSpec<'a> {
    source: &'a SpecSource,
    bytes: Vec<u8>,
    origin: String,
}

fn load(source: &SpecSource) -> syn::Result<LoadedSpec<'_>> {
    match source {
        SpecSource::Inline(literal) => Ok(LoadedSpec {
            source,
            bytes: literal.value().into_bytes(),
            origin: "iris!".into(),
        }),
        SpecSource::File(literal) => {
            let written = literal.value();
            let path = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default())
                .join(&written);
            let bytes = std::fs::read(&path)
                .map_err(|error| syn::Error::new(literal.span(), format!("{written}: {error}")))?;
            // include_bytes! also records the file in Cargo's dependency
            // information, so editing the spec rebuilds the caller.
            Ok(LoadedSpec {
                source,
                bytes,
                origin: written,
            })
        }
    }
}

/// The spec's typed handles, or its first error in the order `iris check` uses.
fn checked_source(spec: &LoadedSpec) -> syn::Result<()> {
    let parsed =
        match gecode_iris_syntax::parse(&spec.bytes, &spec.origin, LanguageVersion::SUPPORTED) {
            Ok(parsed) => parsed,
            Err(ParseError::InvalidUtf8(diagnostic)) => {
                return Err(spec.language_error(&gecode_iris_sema::Error::from(&diagnostic)));
            }
            Err(error) => {
                return Err(syn::Error::new(
                    spec.source.literal().span(),
                    format!("{}: {error}", spec.origin),
                ));
            }
        };
    if let Some(error) = gecode_iris_sema::analyze(&parsed).first_error() {
        return Err(spec.language_error(error));
    }
    Ok(())
}

impl LoadedSpec<'_> {
    /// The registry code, then the rendering `iris check` prints.
    fn language_error(&self, error: &gecode_iris_sema::Error) -> syn::Error {
        let message = format!(
            "{}: {}",
            error.code.as_str(),
            gecode_iris_sema::render_error(error, &self.bytes)
        );
        syn::Error::new(self.error_span(error.range.into()), message)
    }

    fn error_span(&self, range: Range<usize>) -> Span {
        match self.source {
            SpecSource::Inline(literal) => {
                let token = literal.token();
                token_range(&token.to_string(), range)
                    .and_then(|range| token.subspan(range))
                    .unwrap_or_else(|| literal.span())
            }
            SpecSource::File(path) => path.span(),
        }
    }
}

/// Map a byte range of a string literal's value to a range of its token text.
///
/// Returns `None` when escapes break the one-to-one byte mapping. The result
/// stays within the content and covers at least one byte, so an error at the
/// end of the spec marks the closing quote.
fn token_range(token: &str, range: Range<usize>) -> Option<Range<usize>> {
    let (open, close) = if let Some(raw) = token.strip_prefix('r') {
        let hashes = raw.len() - raw.trim_start_matches('#').len();
        (hashes + 2, hashes + 1)
    } else if token.contains('\\') {
        return None;
    } else {
        (1, 1)
    };
    let content_end = token.len() - close;
    let start = (open + range.start).min(content_end);
    let end = (open + range.end).min(content_end).max(start + 1);
    Some(start..end)
}

#[cfg(test)]
mod tests {
    use super::token_range;

    #[test]
    fn raw_literals_offset_by_their_prefix() {
        assert_eq!(token_range(r#"r"ab""#, 1..2), Some(3..4));
        assert_eq!(token_range(r###"r##"a#b"##"###, 0..3), Some(4..7));
    }

    #[test]
    fn cooked_literals_without_escapes_offset_by_the_quote() {
        assert_eq!(token_range(r#""x:int""#, 2..5), Some(3..6));
    }

    #[test]
    fn cooked_literals_with_escapes_have_no_mapping() {
        assert_eq!(token_range(r#""x\n""#, 0..1), None);
    }

    #[test]
    fn empty_and_end_ranges_cover_one_byte() {
        assert_eq!(token_range(r#""ab""#, 1..1), Some(2..3));
        assert_eq!(token_range(r#""ab""#, 2..2), Some(3..4));
        assert_eq!(token_range(r##"r#"ab"#"##, 5..9), Some(5..6));
    }
}

/// One `pattern!` call.
struct PatternInvocation {
    krate: TokenStream,
    literal: LitStr,
    arguments: Vec<(Ident, syn::Expr)>,
}

impl Parse for PatternInvocation {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let krate;
        bracketed!(krate in input);
        let krate = krate.parse()?;
        let literal = input.parse()?;
        let mut arguments = Vec::new();
        while input.parse::<Option<Token![,]>>()?.is_some() && !input.is_empty() {
            let name = input.parse()?;
            input.parse::<Token![=]>()?;
            arguments.push((name, input.parse()?));
        }
        Ok(Self {
            krate,
            literal,
            arguments,
        })
    }
}

/// A piece of a pattern literal.
#[derive(Debug, PartialEq, Eq)]
enum PatternPiece {
    Text(String),
    Interpolation(String),
}

/// Split a literal into text and `{name}` interpolations.
fn split_pattern(literal: &str) -> Result<Vec<PatternPiece>, String> {
    if literal.contains("...") {
        return Err("`...` has no spelling in a literal; use `rest_of_line()`".into());
    }
    let mut pieces = Vec::new();
    let mut rest = literal;
    while let Some(open) = rest.find('{') {
        let (text, tail) = rest.split_at(open);
        if !text.is_empty() {
            pieces.push(PatternPiece::Text(text.into()));
        }
        let tail = &tail[1..];
        if tail.starts_with('{') {
            return Err("`{{` has no spelling: a pattern has no literal `{`".into());
        }
        let Some(close) = tail.find('}') else {
            return Err("this `{` is not closed".into());
        };
        let name = &tail[..close];
        if syn::parse_str::<Ident>(name).is_err() {
            return Err(format!(
                "`{{{name}}}` is not an interpolation; write `{{name}}`, and use \
                 `blank()`, `discard()`, `reference(x)` or `bind(x, type)` for other captures"
            ));
        }
        pieces.push(PatternPiece::Interpolation(name.into()));
        rest = &tail[close + 1..];
    }
    if !rest.is_empty() {
        pieces.push(PatternPiece::Text(rest.into()));
    }
    Ok(pieces)
}

fn expand_pattern(input: TokenStream) -> syn::Result<TokenStream> {
    let PatternInvocation {
        krate,
        literal,
        arguments,
    } = syn::parse2(input)?;
    let pieces = split_pattern(&literal.value())
        .map_err(|message| syn::Error::new(literal.span(), message))?;
    let mut calls = Vec::with_capacity(pieces.len());
    let mut used = vec![false; arguments.len()];
    for piece in pieces {
        calls.push(match piece {
            PatternPiece::Text(text) => quote!(.text(#text)),
            PatternPiece::Interpolation(name) => {
                let argument = arguments.iter().position(|(key, _)| *key == name);
                if let Some(index) = argument {
                    used[index] = true;
                    let value = &arguments[index].1;
                    quote!(.part(#value))
                } else {
                    let name = Ident::new(&name, literal.span());
                    quote!(.part(#name))
                }
            }
        });
    }
    if let Some(index) = used.iter().position(|used| !used) {
        return Err(syn::Error::new(
            arguments[index].0.span(),
            "this argument is not used in the pattern",
        ));
    }
    Ok(quote!(#krate::__private::Pattern::new() #(#calls)*))
}

#[cfg(test)]
mod handle_tests {
    #[test]
    fn valid_nested_reader_reports_the_pending_macro_api() {
        let error =
            super::expand_invocation(quote::quote!([gecode_iris] "jobs: [0] { duration: int }"))
                .unwrap_err();
        assert!(error.to_string().contains("v1-044"));
    }
}

//! The procedural macros behind `gecode_iris::iris!` and
//! `gecode_iris::build::pattern!`.
//!
//! Use the macros through `gecode-iris`, whose `iris!` passes its own `$crate`
//! path to [`iris!`](macro@iris), so the expansion names the reader API
//! correctly even when a dependent renames `gecode-iris`.
//!
//! `iris!` checks a reader spec at compile time with `gecode-iris-syntax` and
//! `gecode-iris-sema`, exactly as `iris check` does, and reports the first
//! language error as a compile error inside the literal. A valid spec expands
//! to a value with a `spec` field, `Spec::parse` on the same bytes and origin,
//! one field per typed handle and a `root` method, the declarations that
//! `gecode-iris-gen` prints for `iris gen --lang rust`. This crate never
//! depends on `gecode-iris-core`.
//!
//! The macros' expansions are part of the `gecode-iris` contract; this
//! crate itself is an implementation crate outside it, and its items can
//! change in any release.
use gecode_iris_gen::{RustView, ViewError, rust_view};
use gecode_iris_syntax::{LanguageVersion, ParseError};
use proc_macro2::{Group, Spacing, Span, TokenStream, TokenTree};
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
    let view = checked_view(&spec)?;
    expand(&invocation.krate, &spec, &view)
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
    bytes_expr: TokenStream,
}

fn load(source: &SpecSource) -> syn::Result<LoadedSpec<'_>> {
    match source {
        SpecSource::Inline(literal) => Ok(LoadedSpec {
            source,
            bytes: literal.value().into_bytes(),
            origin: "iris!".into(),
            bytes_expr: quote!(#literal.as_bytes()),
        }),
        SpecSource::File(literal) => {
            let written = literal.value();
            let path = PathBuf::from(std::env::var_os("CARGO_MANIFEST_DIR").unwrap_or_default())
                .join(&written);
            let bytes = std::fs::read(&path).map_err(|error| {
                // Systems word a missing file differently.
                let reason = match error.kind() {
                    std::io::ErrorKind::NotFound => "no such file".to_owned(),
                    _ => error.to_string(),
                };
                syn::Error::new(literal.span(), format!("{written}: {reason}"))
            })?;
            let path = path.to_str().ok_or_else(|| {
                syn::Error::new(
                    literal.span(),
                    format!("{written}: the resolved path is not valid UTF-8"),
                )
            })?;
            // include_bytes! also records the file in Cargo's dependency
            // information, so editing the spec rebuilds the caller.
            Ok(LoadedSpec {
                source,
                bytes,
                origin: written,
                bytes_expr: quote!(::core::include_bytes!(#path)),
            })
        }
    }
}

/// The spec's typed views, or its first error in the order `iris check` uses.
fn checked_view(spec: &LoadedSpec) -> syn::Result<RustView> {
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
    rust_view(&gecode_iris_sema::analyze(&parsed)).map_err(|error| match error {
        ViewError::Spec(error) => spec.language_error(&error),
        other => syn::Error::new(spec.source.literal().span(), other.to_string()),
    })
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

/// The value of the macro: a struct declared in the expansion, with the spec
/// in `spec`, one field per handle and `root(&data)` for the record views.
/// The views name the crate `gecode_iris`, for which the expansion puts
/// `krate`, and the handle types name the imported items of `handle`.
fn expand(krate: &TokenStream, spec: &LoadedSpec, view: &RustView) -> syn::Result<TokenStream> {
    let bytes = &spec.bytes_expr;
    let origin = &spec.origin;
    let imports = view.imports.iter().map(|name| identifier(name));
    let fields: Vec<Ident> = view
        .handles
        .iter()
        .map(|handle| identifier(&handle.identifier))
        .collect();
    let types = view
        .handles
        .iter()
        .map(|handle| syn::parse_str::<syn::Type>(&handle.handle_type))
        .collect::<syn::Result<Vec<_>>>()?;
    let paths = view.handles.iter().map(|handle| &handle.path);
    // The expansion allows no lint, which a crate's `forbid` would refuse;
    // lints pass over the items of a macro's expansion anyway.
    let records: TokenStream = view.records.replace("#[allow(dead_code)]\n", "").parse()?;
    let records = with_crate(records, krate);
    let import = (!view.imports.is_empty()).then(|| quote!(use #krate::handle::{#(#imports),*};));
    Ok(quote! {
        {
            #import
            #records
            struct TypedSpec {
                pub spec: #krate::Spec,
                #(pub #fields: #types,)*
            }
            impl TypedSpec {
                /// The root record of `data`, read with `spec`.
                pub fn root<'a>(&self, data: &'a #krate::Data) -> Root<'a> {
                    root(data)
                }
            }
            TypedSpec {
                spec: #krate::Spec::parse(#bytes, #origin)
                    .expect("iris! checked this reader spec at compile time"),
                #(#fields: Field::declared(&[#(#paths),*]),)*
            }
        }
    })
}

/// `tokens` with `krate` for the `gecode_iris` that starts a path. The oldest
/// supported compiler refuses `use $crate as gecode_iris`, which would spare
/// this.
fn with_crate(tokens: TokenStream, krate: &TokenStream) -> TokenStream {
    let mut tokens = tokens.into_iter().peekable();
    let mut result = TokenStream::new();
    while let Some(token) = tokens.next() {
        match token {
            TokenTree::Ident(name)
                if name == "gecode_iris"
                    && matches!(tokens.peek(), Some(TokenTree::Punct(next)) if next.as_char() == ':' && next.spacing() == Spacing::Joint) =>
            {
                result.extend(krate.clone());
            }
            TokenTree::Group(group) => {
                let mut inner = Group::new(group.delimiter(), with_crate(group.stream(), krate));
                inner.set_span(group.span());
                result.extend([TokenTree::Group(inner)]);
            }
            token => result.extend([token]),
        }
    }
    result
}

/// An identifier that the view generator chose, raw as `r#fn` where it is a
/// keyword.
fn identifier(name: &str) -> Ident {
    match name.strip_prefix("r#") {
        Some(keyword) => Ident::new_raw(keyword, Span::call_site()),
        None => Ident::new(name, Span::call_site()),
    }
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

/// Split a literal into text and `{name}` interpolations. `{{` and `}}`
/// are literal braces, as in Iris patterns.
fn split_pattern(literal: &str) -> Result<Vec<PatternPiece>, String> {
    let mut pieces = Vec::new();
    let mut text = String::new();
    let mut rest = literal;
    while let Some(at) = rest.find(['{', '}']) {
        text.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(after) = tail.strip_prefix("{{").or_else(|| tail.strip_prefix("}}")) {
            text.push_str(&tail[..1]);
            rest = after;
            continue;
        }
        if tail.starts_with('}') {
            return Err("this `}` is not closed; write `}}` for a literal brace".into());
        }
        let Some(close) = tail.find('}') else {
            return Err("this `{` is not closed; write `{{` for a literal brace".into());
        };
        let name = &tail[1..close];
        if syn::parse_str::<Ident>(name).is_err() {
            return Err(format!(
                "`{{{name}}}` is not an interpolation; write `{{name}}`, and use \
                 `discard_capture(type)` for a capture that keeps nothing"
            ));
        }
        if !text.is_empty() {
            pieces.push(PatternPiece::Text(std::mem::take(&mut text)));
        }
        pieces.push(PatternPiece::Interpolation(name.into()));
        rest = &tail[close + 1..];
    }
    text.push_str(rest);
    if !text.is_empty() {
        pieces.push(PatternPiece::Text(text));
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
    use super::expand_invocation;
    use quote::{ToTokens, quote};

    /// The fields of the struct an inline `source` expands to, as
    /// identifiers and the text of their types without spaces.
    fn fields(source: &str) -> Vec<(String, String)> {
        let tokens = expand_invocation(quote!([::gecode_iris] #source)).unwrap();
        let syn::Expr::Block(block) = syn::parse2(tokens).unwrap() else {
            panic!("the expansion is a block");
        };
        block
            .block
            .stmts
            .into_iter()
            .find_map(|statement| match statement {
                syn::Stmt::Item(syn::Item::Struct(item)) if item.ident == "TypedSpec" => {
                    Some(item.fields)
                }
                _ => None,
            })
            .expect("the expansion declares TypedSpec")
            .into_iter()
            .map(|field| {
                let name = field.ident.expect("the fields are named").to_string();
                let text = field.ty.to_token_stream().to_string().replace(' ', "");
                (name, text)
            })
            .collect()
    }

    /// `spec`, then the handles `iris gen --lang rust` declares for `source`.
    fn printed(source: &str) -> Vec<(String, String)> {
        let parsed = gecode_iris_syntax::parse(
            source.as_bytes(),
            "x.iris",
            gecode_iris_syntax::LanguageVersion::SUPPORTED,
        )
        .unwrap();
        let view = gecode_iris_gen::rust_view(&gecode_iris_sema::analyze(&parsed)).unwrap();
        let spec = ("spec".to_owned(), "::gecode_iris::Spec".to_owned());
        std::iter::once(spec)
            .chain(view.handles.into_iter().map(|handle| {
                let text = handle.handle_type.replace(' ', "");
                (handle.identifier, text)
            }))
            .collect()
    }

    #[test]
    fn the_fields_are_the_handles_iris_gen_prints() {
        for source in [
            "n: 1..\njobs: [n] line {\n  m: 0..\n  steps: [m] { machine: 0..<m, duration: 0.. }\n}",
            "x: choice {\n  \"n\" => number { value: bigint }\n  otherwise => other { cells: matrix[1, 1] float }\n}",
            "k: int\nrows: [k] { cells: [k] [k] [k] [k] [k] [k] [k] [k] int }",
            "p: int\nname: if p > 0 then word else word\ntail: [] { a: int, b: int }",
        ] {
            assert_eq!(fields(source), printed(source), "{source}");
        }
    }

    #[test]
    fn a_field_named_spec_or_root_is_an_error_naming_it() {
        for (source, path) in [("spec: int", "spec"), ("x: int\nroot: int", "root")] {
            let error = expand_invocation(quote!([::gecode_iris] #source)).unwrap_err();
            let message = error.to_string();
            assert!(message.contains(&format!("'{path}'")), "{message}");
        }
    }

    #[test]
    fn two_paths_of_one_identifier_are_an_error_naming_both() {
        let source = "a_b: int\na: { b: int }";
        let error = expand_invocation(quote!([::gecode_iris] #source)).unwrap_err();
        let message = error.to_string();
        assert!(message.contains("'a_b' and 'a.b'"), "{message}");
        assert!(message.contains("`a_b`"), "{message}");
    }

    #[test]
    fn two_record_views_of_one_name_are_an_error_naming_both() {
        let source = "v: choice {\n  \"a\" => one_x { q: int }\n  otherwise => oneX { r: int }\n}";
        let error = expand_invocation(quote!([::gecode_iris] #source)).unwrap_err();
        let message = error.to_string();
        assert!(
            message.contains("the arm 'one_x' of 'v' and the arm 'oneX' of 'v'"),
            "{message}"
        );
        assert!(message.contains("`OneX`"), "{message}");
    }

    #[test]
    fn a_keyword_field_is_a_raw_identifier() {
        let names: Vec<String> = fields("fn: int\nself: int")
            .into_iter()
            .map(|(name, _)| name)
            .collect();
        assert_eq!(names, ["spec", "r#fn", "self_"]);
    }

    #[test]
    fn an_invalid_spec_is_the_error_iris_check_reports() {
        let error = expand_invocation(quote!([::gecode_iris] "x: 0..<missing")).unwrap_err();
        assert!(error.to_string().starts_with("E-"), "{error}");
    }
}

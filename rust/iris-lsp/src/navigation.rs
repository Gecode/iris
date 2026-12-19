//! Definitions, references and rename over the name index of a buffer.
use crate::{
    document::{Document, PositionEncoding, Positions},
    libraries::Libraries,
    model::visible_name,
    structure::{analyzed_document, respond, response_error},
};
use gecode_iris_sema::names::{DefinitionId, DefinitionKind, NameIndex, Site};
use gecode_iris_syntax::{LanguageVersion, SyntaxNode, TextRange, TextSize};
use lsp_server::{ErrorCode, Request, Response, ResponseError};
use lsp_types::{
    GotoDefinitionResponse, Location, PrepareRenameResponse, TextDocumentPositionParams, TextEdit,
    Uri, WorkspaceEdit,
    request::{GotoDefinition, PrepareRenameRequest, References, Rename, Request as LspRequest},
};
use std::collections::{BTreeSet, HashMap};

type Result<T> = std::result::Result<T, ResponseError>;

// Uri caches parsed components internally; its identity and hash remain fixed.
#[allow(clippy::mutable_key_type)]
pub(crate) fn handle_request(
    request: Request,
    documents: &mut HashMap<Uri, Document>,
    encoding: PositionEncoding,
) -> Response {
    match request.method.as_str() {
        GotoDefinition::METHOD => respond::<GotoDefinition>(request, |params| {
            let navigation =
                Navigation::new(documents, &params.text_document_position_params, encoding)?;
            let locations = navigation
                .selected_definitions()
                .into_iter()
                .filter_map(|id| navigation.declaration(id))
                .collect();
            Ok(Some(GotoDefinitionResponse::Array(locations)))
        }),
        References::METHOD => respond::<References>(request, |params| {
            let navigation = Navigation::new(documents, &params.text_document_position, encoding)?;
            let mut locations = Vec::new();
            let mut ranges = Vec::new();
            for id in navigation.selected_definitions() {
                if params.context.include_declaration {
                    match navigation.names.definition(id).site {
                        Site::Spec(range) => ranges.push(range),
                        _ => locations.extend(navigation.declaration(id)),
                    }
                }
                ranges.extend(
                    navigation
                        .names
                        .references_to(id)
                        .map(|reference| reference.range),
                );
            }
            sort_ranges(&mut ranges);
            locations.extend(ranges.into_iter().map(|range| navigation.location(range)));
            Ok(Some(locations))
        }),
        PrepareRenameRequest::METHOD => respond::<PrepareRenameRequest>(request, |params| {
            let navigation = Navigation::new(documents, &params, encoding)?;
            let Some(range) = navigation.selected_range() else {
                return Ok(None);
            };
            navigation.require_renamable(&navigation.group())?;
            Ok(Some(PrepareRenameResponse::Range(
                navigation.positions.clamped(range),
            )))
        }),
        Rename::METHOD => respond::<Rename>(request, |params| {
            let navigation = Navigation::new(documents, &params.text_document_position, encoding)?;
            navigation.rename(&params.new_name).map(Some)
        }),
        _ => unreachable!("the server dispatches only navigation requests here"),
    }
}

struct Navigation<'a> {
    names: &'a NameIndex,
    root: Option<SyntaxNode>,
    is_valid: bool,
    source: &'a str,
    positions: Positions,
    libraries: &'a Libraries,
    uri: &'a Uri,
    offset: TextSize,
    encoding: PositionEncoding,
}

impl<'a> Navigation<'a> {
    #[allow(clippy::mutable_key_type)] // Uri's internal cache does not change its identity.
    fn new(
        documents: &'a mut HashMap<Uri, Document>,
        params: &'a TextDocumentPositionParams,
        encoding: PositionEncoding,
    ) -> Result<Self> {
        let uri = &params.text_document.uri;
        let document = analyzed_document(documents, uri)?;
        let offset = document
            .lines
            .byte_offset(&document.source, params.position, encoding)
            .map_err(|error| response_error(ErrorCode::InvalidParams, error))?;
        let analyzed = document
            .cached_analysis()
            .expect("analysis was just cached");
        Ok(Self {
            names: &analyzed.names,
            root: document.cached_syntax(),
            is_valid: analyzed.analysis.is_valid(),
            source: &document.source,
            positions: Positions::new(&document.source, &document.lines, encoding),
            libraries: &document.libraries,
            uri,
            offset: TextSize::try_from(offset)
                .map_err(|error| response_error(ErrorCode::InvalidParams, error.to_string()))?,
            encoding,
        })
    }

    fn selected_definitions(&self) -> Vec<DefinitionId> {
        if let Some(id) = self.names.definition_at(self.offset) {
            vec![id]
        } else if let Some(reference) = self.names.reference_at(self.offset) {
            reference.targets.clone()
        } else {
            self.unresolved_name()
                .map(|(_, id)| vec![id])
                .unwrap_or_default()
        }
    }

    fn selected_range(&self) -> Option<TextRange> {
        match self.names.definition_at(self.offset) {
            Some(id) => match self.names.definition(id).site {
                Site::Spec(range) => Some(range),
                _ => None,
            },
            None => self
                .names
                .reference_at(self.offset)
                .filter(|reference| !reference.targets.is_empty())
                .map(|reference| reference.range)
                .or_else(|| self.unresolved_name().map(|(range, _)| range)),
        }
    }

    /// In a buffer with an error, a name in the statement being edited,
    /// which the repaired index does not hold.
    fn unresolved_name(&self) -> Option<(TextRange, DefinitionId)> {
        if self.is_valid {
            return None;
        }
        visible_name(self.root.as_ref()?, self.names, self.offset)
    }

    /// Where definition `id` is spelled: in the buffer or in a library's
    /// file. The intrinsic `iris` names are spelled nowhere.
    fn declaration(&self, id: DefinitionId) -> Option<Location> {
        match self.names.definition(id).site {
            Site::Spec(range) => Some(self.location(range)),
            Site::Library { library, range } => {
                self.libraries.location(library, range, self.encoding)
            }
            Site::Intrinsic => None,
        }
    }

    fn location(&self, range: TextRange) -> Location {
        Location::new(self.uri.clone(), self.positions.clamped(range))
    }

    /// The selected definitions and every definition that shares a
    /// reference with one of them: renaming one renames them all.
    fn group(&self) -> BTreeSet<DefinitionId> {
        let mut group = BTreeSet::new();
        let mut pending = self.selected_definitions();
        while let Some(id) = pending.pop() {
            if group.insert(id) {
                for reference in self.names.references_to(id) {
                    pending.extend(reference.targets.iter().copied());
                }
            }
        }
        group
    }

    fn require_renamable(&self, group: &BTreeSet<DefinitionId>) -> Result<()> {
        if group.is_empty() {
            return Err(failed("position does not select a resolved name"));
        }
        if group
            .iter()
            .any(|id| !matches!(self.names.definition(*id).site, Site::Spec(_)))
        {
            return Err(failed(
                "a library constant, a namespace or an iris name cannot be renamed here",
            ));
        }
        // An invalid buffer has a repaired index, which cannot vouch for
        // every use of a name.
        if !self.is_valid {
            return Err(failed(
                "rename requires a reader spec without parse or resolution errors",
            ));
        }
        Ok(())
    }

    fn rename(&self, new_name: &str) -> Result<WorkspaceEdit> {
        let group = self.group();
        self.require_renamable(&group)?;
        if !is_identifier(new_name) {
            return Err(response_error(
                ErrorCode::InvalidParams,
                "new name must match [A-Za-z_][A-Za-z0-9_]*",
            ));
        }
        let mut ranges = Vec::new();
        for id in &group {
            if let Site::Spec(range) = self.names.definition(*id).site {
                ranges.push(range);
            }
            ranges.extend(
                self.names
                    .references_to(*id)
                    .map(|reference| reference.range),
            );
        }
        sort_ranges(&mut ranges);
        if ranges.iter().all(|range| {
            &self.source[usize::from(range.start())..usize::from(range.end())] == new_name
        }) {
            return Ok(edit(self.uri, vec![]));
        }
        self.validate(&ranges, new_name)?;
        let edits = ranges
            .into_iter()
            .map(|range| TextEdit {
                range: self.positions.range(range),
                new_text: new_name.into(),
            })
            .collect();
        Ok(edit(self.uri, edits))
    }

    /// Prepare the renamed buffer: it must stay valid, and every name must
    /// keep its definitions.
    fn validate(&self, ranges: &[TextRange], new_name: &str) -> Result<()> {
        let mut renamed = self.source.to_owned();
        for range in ranges.iter().rev() {
            renamed.replace_range(
                usize::from(range.start())..usize::from(range.end()),
                new_name,
            );
        }
        let parsed = gecode_iris_syntax::parse(
            renamed.as_bytes(),
            self.uri.as_str(),
            LanguageVersion::SUPPORTED,
        )
        .map_err(|error| failed(error.to_string()))?;
        let (analysis, names) =
            gecode_iris_sema::analyze_with_names(&parsed, &self.libraries.libraries);
        if let Some(error) = analysis.first_error() {
            return Err(failed(format!(
                "cannot rename to '{new_name}': {}",
                error.message
            )));
        }
        same_bindings(self.names, &names, &Shift::new(ranges, new_name.len()))
    }
}

fn edit(uri: &Uri, edits: Vec<TextEdit>) -> WorkspaceEdit {
    WorkspaceEdit {
        changes: Some(HashMap::from([(uri.clone(), edits)])),
        ..WorkspaceEdit::default()
    }
}

fn is_identifier(name: &str) -> bool {
    let mut bytes = name.bytes();
    bytes
        .next()
        .is_some_and(|byte| byte.is_ascii_alphabetic() || byte == b'_')
        && bytes.all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn sort_ranges(ranges: &mut Vec<TextRange>) {
    ranges.sort_unstable_by_key(|range| (range.start(), range.end()));
    ranges.dedup();
}

/// Whether the renamed index has the same definitions, by kind and shifted
/// site, and every reference the same targets. Identifiers belong to one
/// index, so definitions correspond by site alone.
fn same_bindings(before: &NameIndex, after: &NameIndex, shift: &Shift<'_>) -> Result<()> {
    let site = |names: &NameIndex, id: DefinitionId, shifted: bool| {
        let definition = names.definition(id);
        let site = match &definition.site {
            Site::Spec(range) if shifted => Site::Spec(shift.translate(*range)),
            site => site.clone(),
        };
        (format!("{site:?}"), kind_name(definition.kind))
    };
    let mut expected: Vec<_> = (0..before.definitions().len())
        .map(|id| site(before, DefinitionId(id), true))
        .collect();
    let mut actual: Vec<_> = (0..after.definitions().len())
        .map(|id| site(after, DefinitionId(id), false))
        .collect();
    expected.sort();
    actual.sort();
    if expected != actual || before.references().len() != after.references().len() {
        return Err(failed("new name changes the reader spec's names"));
    }
    let renamed: HashMap<TextRange, _> = after
        .references()
        .iter()
        .map(|reference| (reference.range, reference))
        .collect();
    for reference in before.references() {
        let Some(other) = renamed.get(&shift.translate(reference.range)) else {
            return Err(failed("new name changes the reader spec's references"));
        };
        let mut expected: Vec<_> = reference
            .targets
            .iter()
            .map(|id| site(before, *id, true))
            .collect();
        let mut actual: Vec<_> = other
            .targets
            .iter()
            .map(|id| site(after, *id, false))
            .collect();
        expected.sort();
        actual.sort();
        if expected != actual {
            return Err(failed(
                "new name would change which definitions a reference can target",
            ));
        }
    }
    Ok(())
}

fn kind_name(kind: DefinitionKind) -> &'static str {
    match kind {
        DefinitionKind::Field => "field",
        DefinitionKind::Capture => "capture",
        DefinitionKind::Local => "local",
        DefinitionKind::Parameter => "parameter",
        DefinitionKind::Reader => "reader",
        DefinitionKind::Index => "index",
        DefinitionKind::Binder => "binder",
        DefinitionKind::Tag => "tag",
        DefinitionKind::Namespace => "namespace",
        DefinitionKind::Constant => "constant",
    }
}

/// Maps offsets in the original buffer to the renamed one.
struct Shift<'a> {
    /// Sorted, non-overlapping replaced ranges.
    edits: &'a [TextRange],
    /// `growth[i]` is the length change from the first `i` edits.
    growth: Vec<isize>,
}

impl<'a> Shift<'a> {
    fn new(edits: &'a [TextRange], new_len: usize) -> Self {
        let mut growth = Vec::with_capacity(edits.len() + 1);
        growth.push(0);
        for edit in edits {
            let last = growth[growth.len() - 1];
            growth.push(last + new_len as isize - usize::from(edit.len()) as isize);
        }
        Self { edits, growth }
    }

    fn translate(&self, range: TextRange) -> TextRange {
        TextRange::new(self.offset(range.start()), self.offset(range.end()))
    }

    fn offset(&self, offset: TextSize) -> TextSize {
        let preceding = self.edits.partition_point(|edit| edit.end() <= offset);
        let translated = usize::from(offset).wrapping_add_signed(self.growth[preceding]);
        TextSize::try_from(translated).expect("the renamed buffer was parsed")
    }
}

fn failed(message: impl Into<String>) -> ResponseError {
    response_error(ErrorCode::RequestFailed, message)
}

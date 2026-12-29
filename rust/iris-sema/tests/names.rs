//! The name index follows preparation's own resolution: reused readers,
//! re-exported fields, locals, parameters, binders, tags, projections and
//! library constants.
use gecode_iris_sema::{
    Library, LibraryValue, analyze, analyze_with_names,
    names::{Definition, DefinitionKind, NameIndex, ReferenceRole, Site},
    prepare::Schema,
};
use gecode_iris_syntax::{LanguageVersion, TextRange, TextSize, parse};

fn index(source: &str, libraries: &[Library]) -> NameIndex {
    let parsed = parse(source.as_bytes(), "spec.iris", LanguageVersion::SUPPORTED).unwrap();
    let (analysis, names) = analyze_with_names(&parsed, libraries);
    assert!(analysis.is_valid(), "{:?}", analysis.first_error());
    names
}

/// The range of occurrence `nth` of the word `word`.
fn word(source: &str, word: &str, nth: usize) -> TextRange {
    let start = source
        .match_indices(word)
        .filter(|(at, _)| {
            let before = source[..*at].chars().next_back();
            let after = source[at + word.len()..].chars().next();
            let ident = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            !ident(before) && !ident(after)
        })
        .nth(nth)
        .unwrap_or_else(|| panic!("occurrence {nth} of {word}"))
        .0;
    TextRange::at(
        TextSize::new(start as u32),
        TextSize::new(word.len() as u32),
    )
}

/// The definitions the reference at `range` stands for, with its role.
fn targets(names: &NameIndex, range: TextRange) -> (ReferenceRole, Vec<&Definition>) {
    let reference = names
        .reference_at(range.start())
        .unwrap_or_else(|| panic!("a reference at {range:?}"));
    assert_eq!(reference.range, range);
    let definitions = reference
        .targets
        .iter()
        .map(|id| names.definition(*id))
        .collect();
    (reference.role, definitions)
}

/// Assert that the reference at `range` stands for the one definition
/// spelled at `definition`, of `kind`.
fn resolves(
    names: &NameIndex,
    range: TextRange,
    role: ReferenceRole,
    definition: TextRange,
    kind: DefinitionKind,
) {
    let (found, definitions) = targets(names, range);
    assert_eq!(found, role, "role at {range:?}");
    assert_eq!(definitions.len(), 1, "targets at {range:?}");
    assert_eq!(definitions[0].site, Site::Spec(definition));
    assert_eq!(definitions[0].kind, kind);
}

fn visible_names(names: &NameIndex, offset: TextRange) -> Vec<&str> {
    let mut visible: Vec<_> = names
        .visible_at(offset.start())
        .into_iter()
        .map(|id| names.definition(id).name.as_str())
        .collect();
    visible.sort_unstable();
    visible
}

#[test]
fn a_reused_reader_keeps_one_definition_for_its_fields() {
    let source = "type Pair = line { left: int, right: int }
first: Pair
second: Pair
check first.left <= second.left \"ordered\"
";
    let names = index(source, &[]);
    let pair = word(source, "Pair", 0);
    for nth in 1..=2 {
        resolves(
            &names,
            word(source, "Pair", nth),
            ReferenceRole::Reader,
            pair,
            DefinitionKind::Reader,
        );
    }
    let left = word(source, "left", 0);
    for nth in 1..=2 {
        resolves(
            &names,
            word(source, "left", nth),
            ReferenceRole::Field,
            left,
            DefinitionKind::Field,
        );
    }
    resolves(
        &names,
        word(source, "first", 1),
        ReferenceRole::Value,
        word(source, "first", 0),
        DefinitionKind::Field,
    );
    let id = names.definition_at(pair.start()).unwrap();
    assert_eq!(names.references_to(id).count(), 2);
    assert_eq!(
        names.definition(id).schema,
        Some(Schema::Record(vec![
            gecode_iris_sema::prepare::Field {
                name: "left".into(),
                schema: Schema::Int,
            },
            gecode_iris_sema::prepare::Field {
                name: "right".into(),
                schema: Schema::Int,
            },
        ]))
    );
}

#[test]
fn locals_parameters_indices_and_binders_have_their_own_scopes() {
    let source = "param n: int = 2
let m = n + 1
rows: [m as row_number] line { v: int, w: int }
check all(r in rows: r.v >= 0) \"negative\"
";
    let names = index(source, &[]);
    resolves(
        &names,
        word(source, "n", 1),
        ReferenceRole::Value,
        word(source, "n", 0),
        DefinitionKind::Parameter,
    );
    resolves(
        &names,
        word(source, "m", 1),
        ReferenceRole::Value,
        word(source, "m", 0),
        DefinitionKind::Local,
    );
    resolves(
        &names,
        word(source, "r", 1),
        ReferenceRole::Value,
        word(source, "r", 0),
        DefinitionKind::Binder,
    );
    resolves(
        &names,
        word(source, "v", 1),
        ReferenceRole::Field,
        word(source, "v", 0),
        DefinitionKind::Field,
    );
    let index = names
        .definition_at(word(source, "row_number", 0).start())
        .unwrap();
    assert_eq!(names.definition(index).kind, DefinitionKind::Index);
    assert_eq!(names.definition(index).schema, Some(Schema::Int));
    // The index is visible in the element, the binder in its body only, and
    // a row's own fields stay inside the row.
    assert_eq!(
        visible_names(&names, word(source, "w", 0)),
        ["m", "n", "row_number", "v"]
    );
    assert_eq!(
        visible_names(&names, word(source, "v", 1)),
        ["m", "n", "r", "rows"]
    );
    let end = TextRange::empty(TextSize::of(source));
    assert_eq!(visible_names(&names, end), ["m", "n", "rows"]);
}

/// The bytes that name `definition` in the declaration of the first library.
fn declared_at(definition: &Definition) -> std::ops::Range<usize> {
    let Site::Library { library: 0, range } = definition.site else {
        panic!("a definition of the first library: {definition:?}");
    };
    range.into()
}

#[test]
fn qualified_constants_resolve_to_their_library_or_to_iris() {
    let library =
        Library::parse(b"library Limits\nlet total = 3\n", "limits.iris-library").unwrap();
    let source = "x: int
check x <= Limits.total && x <= iris.max_int \"too large\"
";
    let names = index(source, std::slice::from_ref(&library));
    let (role, namespace) = targets(&names, word(source, "Limits", 0));
    assert_eq!(role, ReferenceRole::Namespace);
    assert_eq!(namespace[0].kind, DefinitionKind::Namespace);
    assert_eq!(declared_at(namespace[0]), library.namespace_range());
    let (role, total) = targets(&names, word(source, "total", 0));
    assert_eq!(role, ReferenceRole::Constant);
    assert_eq!(total[0].value, Some(LibraryValue::Int(3)));
    assert_eq!(Some(declared_at(total[0])), library.constant_range("total"));
    let (_, iris) = targets(&names, word(source, "iris", 0));
    assert_eq!(iris[0].site, Site::Intrinsic);
    let (_, max_int) = targets(&names, word(source, "max_int", 0));
    assert_eq!(max_int[0].value, Some(LibraryValue::Int(i64::MAX)));
}

#[test]
fn a_spec_binding_shadows_a_library_namespace() {
    let library =
        Library::parse(b"library Limits\nlet total = 3\n", "limits.iris-library").unwrap();
    let source = "Limits: int
check Limits >= 0 \"negative\"
";
    let names = index(source, &[library]);
    resolves(
        &names,
        word(source, "Limits", 1),
        ReferenceRole::Value,
        word(source, "Limits", 0),
        DefinitionKind::Field,
    );
}

#[test]
fn tags_and_variant_members_resolve_to_their_branch() {
    let source = "moves: [] line choice {
  \"left\" => turn { degrees: int }
  \"go\" => walk { distance: 0.. }
}
check all(m in moves where m is turn: m.degrees >= 0) \"negative\"
";
    let names = index(source, &[]);
    let (role, tag) = targets(&names, word(source, "turn", 1));
    assert_eq!(role, ReferenceRole::Tag);
    assert_eq!(tag.len(), 1);
    assert_eq!(tag[0].site, Site::Spec(word(source, "turn", 0)));
    assert_eq!(tag[0].kind, DefinitionKind::Tag);
    resolves(
        &names,
        word(source, "degrees", 1),
        ReferenceRole::Field,
        word(source, "degrees", 0),
        DefinitionKind::Field,
    );
}

#[test]
fn inline_lines_keys_and_projections_resolve_to_their_fields() {
    let source = "line { count: int }
items: [count] int
points: keyed 2 by id from 1 line { id: int, x: int }
check sum(items) >= count && all(v in points.x: v >= 0) \"bad\"
";
    let names = index(source, &[]);
    let count = word(source, "count", 0);
    for nth in 1..=2 {
        resolves(
            &names,
            word(source, "count", nth),
            ReferenceRole::Value,
            count,
            DefinitionKind::Field,
        );
    }
    resolves(
        &names,
        word(source, "id", 0),
        ReferenceRole::Field,
        word(source, "id", 1),
        DefinitionKind::Field,
    );
    resolves(
        &names,
        word(source, "x", 1),
        ReferenceRole::Field,
        word(source, "x", 0),
        DefinitionKind::Field,
    );
}

#[test]
fn an_invalid_spec_keeps_what_was_resolved_before_the_error() {
    let source = "first: int
check first > 0 \"positive\"
second: Unknown
";
    let parsed = parse(source.as_bytes(), "spec.iris", LanguageVersion::SUPPORTED).unwrap();
    let (analysis, names) = analyze_with_names(&parsed, &[]);
    assert!(!analysis.is_valid());
    resolves(
        &names,
        word(source, "first", 1),
        ReferenceRole::Value,
        word(source, "first", 0),
        DefinitionKind::Field,
    );
}

#[test]
fn recording_names_does_not_change_preparation() {
    let source = "type Pair = line { left: int, right: int }
first: Pair
rows: [first.left] Pair
check all(r in rows: r.right >= first.right) \"ordered\"
";
    let parsed = parse(source.as_bytes(), "spec.iris", LanguageVersion::SUPPORTED).unwrap();
    let plain = analyze(&parsed);
    let (named, _) = analyze_with_names(&parsed, &[]);
    assert_eq!(
        format!("{:?}", plain.prepared),
        format!("{:?}", named.prepared)
    );
}

#[test]
fn section_arms_bind_in_the_enclosing_scope() {
    let source = "sections until eof {
  count: \"Count:\" int
  points: after \"Points\" [count] line { x: int }
}
check all(p in points: p.x >= count) \"small\"
";
    let names = index(source, &[]);
    let count = word(source, "count", 0);
    for nth in 1..=2 {
        resolves(
            &names,
            word(source, "count", nth),
            ReferenceRole::Value,
            count,
            DefinitionKind::Field,
        );
    }
    resolves(
        &names,
        word(source, "x", 1),
        ReferenceRole::Field,
        word(source, "x", 0),
        DefinitionKind::Field,
    );
}

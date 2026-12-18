mod support;
use gecode_iris_syntax::{
    FormatOptions, LanguageVersion, RangeFormat, TextRange, TextSize, format_range, parse,
};

fn range(start: usize, end: usize) -> TextRange {
    TextRange::new(
        TextSize::try_from(start).unwrap(),
        TextSize::try_from(end).unwrap(),
    )
}

fn apply(source: &str, result: &RangeFormat) -> String {
    let mut output = source.to_owned();
    for edit in result.edits.iter().rev() {
        assert!(result.range.contains_range(edit.range));
        output.replace_range(
            std::ops::Range::<usize>::from(edit.range),
            &edit.replacement,
        );
    }
    let start = usize::from(result.range.start());
    let end = usize::from(result.range.end());
    assert_eq!(&output[..start], &source[..start]);
    assert!(output.ends_with(&source[end..]));
    output
}

fn checked(source: &str, selected: &str) -> (RangeFormat, String) {
    let start = source.find(selected).unwrap();
    let request = range(start, start + selected.len());
    let result = format_range(
        source.as_bytes(),
        "range",
        LanguageVersion::V1_0,
        request,
        FormatOptions::default(),
    )
    .unwrap();
    assert!(result.range.contains_range(request));
    let output = apply(source, &result);
    let before = parse(source.as_bytes(), "before", LanguageVersion::V1_0).unwrap();
    let after = parse(output.as_bytes(), "after", LanguageVersion::V1_0).unwrap();
    if before.diagnostics().is_empty() {
        assert!(
            after.diagnostics().is_empty(),
            "{output}: {:?}",
            after.diagnostics()
        );
        assert_eq!(
            support::tree(&before.syntax()),
            support::tree(&after.syntax())
        );
        assert_eq!(
            support::protected(&before.syntax()),
            support::protected(&after.syntax())
        );
    }
    let again = format_range(
        output.as_bytes(),
        "again",
        LanguageVersion::V1_0,
        range(
            usize::from(result.range.start()),
            usize::from(result.range.start())
                + result
                    .edits
                    .first()
                    .map_or(usize::from(result.range.len()), |edit| {
                        edit.replacement.len()
                    }),
        ),
        FormatOptions::default(),
    )
    .unwrap();
    assert!(
        again.edits.is_empty(),
        "range idempotence:\n{output}\n{again:?}"
    );
    (result, output)
}

#[test]
fn nested_reader_selection_preserves_the_surrounding_source() {
    checked("n:int\nrows: [n] { value:int }\ntail:int\n", "value:int");
}

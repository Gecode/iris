//! Semantic tokens: names classified by the name index, other tokens by
//! their place in the syntax tree.
use crate::document::Positions;
use gecode_iris_sema::names::{DefinitionKind, NameIndex, ReferenceRole, Site};
use gecode_iris_syntax::{SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange, TextSize};
use lsp_types::{
    Position, SemanticToken, SemanticTokenModifier as Modifier, SemanticTokenType as Type,
    SemanticTokens, SemanticTokensLegend,
};
use std::collections::HashMap;

// Indices and modifier bits follow legend() below.
const VARIABLE: u32 = 0;
const PARAMETER: u32 = 1;
const TYPE: u32 = 2;
const FUNCTION: u32 = 3;
const KEYWORD: u32 = 4;
const STRING: u32 = 5;
const NUMBER: u32 = 6;
const COMMENT: u32 = 7;
const OPERATOR: u32 = 8;
const PROPERTY: u32 = 9;
const DECLARATION: u32 = 1;
const READONLY: u32 = 2;
const DEFAULT_LIBRARY: u32 = 4;

pub(crate) fn legend() -> SemanticTokensLegend {
    SemanticTokensLegend {
        token_types: vec![
            Type::VARIABLE,
            Type::PARAMETER,
            Type::TYPE,
            Type::FUNCTION,
            Type::KEYWORD,
            Type::STRING,
            Type::NUMBER,
            Type::COMMENT,
            Type::OPERATOR,
            Type::PROPERTY,
        ],
        token_modifiers: vec![
            Modifier::DECLARATION,
            Modifier::READONLY,
            Modifier::DEFAULT_LIBRARY,
        ],
    }
}

pub(crate) fn tokens(
    root: &SyntaxNode,
    names: &NameIndex,
    positions: &Positions,
) -> SemanticTokens {
    // One map lookup per leaf; never search the index per token.
    let mut classes = HashMap::new();
    for reference in names.references() {
        let class = match reference.role {
            ReferenceRole::Reader | ReferenceRole::Tag => Class::new(TYPE, 0),
            ReferenceRole::Field => Class::new(PROPERTY, 0),
            ReferenceRole::Namespace | ReferenceRole::Constant => {
                Class::new(VARIABLE, READONLY | DEFAULT_LIBRARY)
            }
            ReferenceRole::Value
                if reference.targets.len() == 1
                    && names.definition(reference.targets[0]).kind == DefinitionKind::Parameter =>
            {
                Class::new(PARAMETER, 0)
            }
            ReferenceRole::Value => Class::new(VARIABLE, 0),
        };
        classes.insert(reference.range, class);
    }
    for definition in names.definitions() {
        let Site::Spec(range) = definition.site else {
            continue;
        };
        let kind = match definition.kind {
            DefinitionKind::Reader | DefinitionKind::Tag => TYPE,
            DefinitionKind::Parameter => PARAMETER,
            _ => VARIABLE,
        };
        classes.insert(range, Class::new(kind, DECLARATION));
    }

    let mut data = Vec::new();
    let mut previous = Position::default();
    for token in root
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
    {
        let Some(class) = classes
            .get(&token.text_range())
            .copied()
            .or_else(|| classify(&token))
        else {
            continue;
        };
        // Always split at physical line endings, even for clients supporting
        // multiline tokens.
        let mut start = usize::from(token.text_range().start());
        for part in token.text().split_inclusive(['\r', '\n']) {
            let content = part.trim_end_matches(['\r', '\n']);
            if !content.is_empty() {
                let range = positions.range(TextRange::new(
                    TextSize::new(start as u32),
                    TextSize::new((start + content.len()) as u32),
                ));
                data.push(SemanticToken {
                    delta_line: range.start.line - previous.line,
                    delta_start: if range.start.line == previous.line {
                        range.start.character - previous.character
                    } else {
                        range.start.character
                    },
                    length: range.end.character - range.start.character,
                    token_type: class.kind,
                    token_modifiers_bitset: class.modifiers,
                });
                previous = range.start;
            }
            start += part.len();
        }
    }
    SemanticTokens {
        result_id: None,
        data,
    }
}

#[derive(Clone, Copy)]
struct Class {
    kind: u32,
    modifiers: u32,
}

impl Class {
    fn new(kind: u32, modifiers: u32) -> Self {
        Self { kind, modifiers }
    }
}

fn classify(token: &SyntaxToken) -> Option<Class> {
    let parent = token.parent()?;
    let kind = match token.kind() {
        K::Comment => COMMENT,
        K::String | K::Quote | K::PatternToken => STRING,
        K::Integer | K::Float => NUMBER,
        K::Ident => match parent.kind() {
            K::BaseType => return Some(Class::new(TYPE, DEFAULT_LIBRARY)),
            K::Name if matches!(token.text(), "true" | "false") => KEYWORD,
            K::Name | K::Capture => VARIABLE,
            K::Literal => KEYWORD,
            K::TypeName => TYPE,
            K::Field => PROPERTY,
            K::Call | K::Comprehension if parent.first_token().as_ref() == Some(token) => {
                return Some(Class::new(FUNCTION, DEFAULT_LIBRARY));
            }
            _ => KEYWORD,
        },
        K::Punct
            if matches!(
                token.text(),
                "=" | "+"
                    | "-"
                    | "*"
                    | "/"
                    | "%"
                    | "!"
                    | "&&"
                    | "||"
                    | "=="
                    | "!="
                    | "<"
                    | ">"
                    | "<="
                    | ">="
                    | ".."
                    | "..<"
                    | "=>"
            ) =>
        {
            OPERATOR
        }
        _ => return None,
    };
    Some(Class::new(kind, 0))
}

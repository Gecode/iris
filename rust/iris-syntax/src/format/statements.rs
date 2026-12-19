use std::ops::Range;

use rowan::WalkEvent;

use super::{expressions::is_expression, layout::Layout};
use crate::{SyntaxKind as K, SyntaxNode};

pub(super) fn is_statement(kind: K) -> bool {
    matches!(
        kind,
        K::Format
            | K::Setting
            | K::Declaration
            | K::List
            | K::TypeDefinition
            | K::Expect
            | K::Param
            | K::Line
            | K::Find
            | K::Skip
            | K::Index
            | K::Repeat
            | K::Each
            | K::Instances
            | K::Sections
            | K::If
            | K::Let
            | K::Check
    )
}

/// Whether an expression in `node` may move to a continuation line after the
/// keyword, `=` or `:` that introduces it. An expression in a nested reader,
/// such as a matrix's element range or a conditional's condition, stays.
fn can_move_expressions(node: &SyntaxNode) -> bool {
    match node.kind() {
        K::Type => node
            .parent()
            .is_some_and(|parent| is_statement(parent.kind())),
        K::Layout | K::Offset | K::Bound | K::Adjustment | K::Terminators => true,
        kind => is_statement(kind),
    }
}

impl Layout<'_> {
    pub fn format_document(&mut self, root: &SyntaxNode) {
        self.prepare_sequence_children(root, 0);
        for statement in root.children() {
            self.format_statement(&statement, 0);
        }
    }

    pub fn prepare_statement(&mut self, node: &SyntaxNode, indent: usize) {
        let span = self.atom_range(node);
        self.set_indent(span.clone(), indent + 2);
        if let Some(gap) = self.gaps.get_mut(span.start) {
            gap.indent = indent;
        }
        self.prepare_punctuation(node);
        for child in node.children() {
            match child.kind() {
                K::Block => self.prepare_body(&child, indent),
                K::Type | K::SparseKeyed => self.prepare_reader(&child, indent),
                K::If | K::Declaration if node.kind() == K::If => {
                    let first = self.atom_range(&child).start;
                    self.prepare_statement(&child, indent);
                    if self.gaps[first].line {
                        self.gaps[first].indent = indent + 2;
                    }
                }
                _ => {}
            }
        }
        if node.kind() == K::Sections {
            self.prepare_body(node, indent);
        }
    }

    fn prepare_reader(&mut self, node: &SyntaxNode, indent: usize) {
        for child in node.children() {
            match child.kind() {
                K::Block => self.prepare_body(&child, indent),
                K::Layouts => self.prepare_layouts(&child, indent),
                K::Choice => self.prepare_choice(&child, indent),
                _ => self.prepare_reader(&child, indent),
            }
        }
    }
    /// A choice keeps each branch on its own line, like a body, and lays out
    /// the block of each branch one level deeper.
    fn prepare_choice(&mut self, node: &SyntaxNode, indent: usize) {
        self.prepare_body(node, indent);
        for branch in node.children().filter(|child| child.kind() == K::Branch) {
            self.set_line(self.atom_range(&branch).start, indent + 2);
            for block in branch.children().filter(|child| child.kind() == K::Block) {
                self.prepare_body(&block, indent + 2);
            }
        }
    }
    /// A layout table keeps each word on its own line, like a body.
    fn prepare_layouts(&mut self, node: &SyntaxNode, indent: usize) {
        self.prepare_body(node, indent);
        for packing in node.children().filter(|child| child.kind() == K::Packing) {
            self.set_line(self.atom_range(&packing).start, indent + 2);
        }
    }
    fn format_reader(&mut self, node: &SyntaxNode, indent: usize) {
        if node.kind() == K::Conditional {
            self.format_else_after_block(node, indent);
        }
        for child in node.children() {
            if child.kind() == K::Branch {
                for block in child.children().filter(|child| child.kind() == K::Block) {
                    for statement in block.children() {
                        self.format_statement(&statement, indent + 4);
                    }
                }
            } else if child.kind() == K::Block {
                for statement in child.children() {
                    self.format_statement(&statement, indent + 2);
                }
            } else {
                self.format_reader(&child, indent);
            }
        }
    }
    /// After a `then` reader with a block, the statement's header has ended,
    /// so `} else` starts a header of its own. It runs to the next `{` or the
    /// conditional's end, and its option groups and expressions break as in a
    /// statement's header, from the closing brace's indentation.
    fn format_else_after_block(&mut self, conditional: &SyntaxNode, indent: usize) {
        let then_has_block = conditional
            .children()
            .find(|child| child.kind() == K::Type)
            .is_some_and(|reader| self.atom_range(&reader).any(|i| self.atoms[i].text == "{"));
        if !then_has_block {
            return;
        }
        let Some(&else_keyword) = self.keyword_atoms(conditional, &["else"]).first() else {
            return;
        };
        let end = self.atom_range(conditional).end;
        let header_end = (else_keyword..end)
            .find(|&i| self.atoms[i].text == "{")
            .map_or(end, |open| open + 1);
        let header = else_keyword..header_end;
        // The `else` itself stays joined to the closing brace (R9).
        let mut groups = self.collect_option_groups(conditional, header.clone());
        groups.retain(|group| group.start != else_keyword);
        if self.overflows(header.clone()) {
            for group in &groups {
                self.set_line(group.start, indent + 2);
            }
        }
        self.wrap_header_expressions(conditional, header, indent, &groups);
    }

    fn prepare_body(&mut self, node: &SyntaxNode, indent: usize) {
        let span = self.atom_range(node);
        let sig = self.significant(span.clone());
        let open = *sig
            .iter()
            .find(|&&i| self.atoms[i].text == "{")
            .expect("clean block has opener");
        let close = *sig.last().expect("clean block has closer");
        self.set_indent(open + 1..close, indent + 2);
        self.prepare_sequence_children(node, indent + 2);
        // R3 trims only gaps directly at brace edges, including an empty body.
        if open + 1 < self.gaps.len() {
            self.gaps[open + 1].blank = false;
        }
        self.gaps[close].blank = false;
        if open + 1 == close {
            self.gaps[close].line = false;
            self.set_tight(close);
        } else {
            if !self.atoms[open + 1].trailing_comment {
                self.set_line(open + 1, indent + 2);
            }
            self.set_line(close, indent);
        }
    }

    fn prepare_sequence_children(&mut self, node: &SyntaxNode, indent: usize) {
        for child in node.children() {
            if is_statement(child.kind()) || child.kind() == K::Arm {
                self.prepare_statement(&child, indent);
                self.set_line(self.atom_range(&child).start, indent);
            }
        }
    }

    /// Tightens punctuation in `root` and the nodes below it, in preorder,
    /// without entering nested statements or bodies. The walk keeps its own
    /// stack, as left operands nest far deeper than any thread's stack.
    fn prepare_punctuation(&mut self, root: &SyntaxNode) {
        let mut pending = vec![root.clone()];
        while let Some(node) = pending.pop() {
            if self.prepare_node_punctuation(&node) {
                let start = pending.len();
                pending.extend(node.children().filter(|child| {
                    !is_statement(child.kind()) && !matches!(child.kind(), K::Block | K::Arm)
                }));
                pending[start..].reverse();
            }
        }
    }

    /// Tightens the punctuation of `node` itself, and returns whether its
    /// children need the same.
    fn prepare_node_punctuation(&mut self, node: &SyntaxNode) -> bool {
        let sig = if matches!(
            node.kind(),
            K::Call
                | K::Comprehension
                | K::Dimension
                | K::Unary
                | K::AlphabetOption
                | K::Field
                | K::Range
                | K::SparseKeyed
        ) {
            self.significant(self.atom_range(node))
        } else {
            Vec::new()
        };
        match node.kind() {
            K::Call | K::Comprehension => {
                if let Some(&open) = sig.get(1) {
                    self.set_tight(open);
                }
            }
            K::Dimension => {
                if let Some(&open) = sig.first() {
                    self.set_tight(open);
                }
            }
            K::IndexExpression => {
                if let Some(open) = node
                    .children_with_tokens()
                    .filter_map(|element| element.into_token())
                    .find(|token| token.text() == "[")
                {
                    self.set_tight(self.atoms_in(open.text_range()).start);
                }
            }
            K::Unary => {
                if let Some(&operand) = sig.get(1) {
                    self.set_tight(operand);
                }
            }
            K::AlphabetOption => {
                if let Some(&minus) = sig.get(1)
                    && self.atoms[minus].text == "-"
                    && let Some(&value) = sig.get(2)
                {
                    self.set_tight(value);
                }
            }
            K::Field => self.set_field_spacing(&sig),
            // A sparse arm's key range comes before its payload, so its `..`
            // is the arm's first.
            K::Range | K::SparseKeyed => {
                if let Some(position) = sig
                    .iter()
                    .position(|&i| matches!(self.atoms[i].text, ".." | "..<"))
                {
                    if position > 0 {
                        self.set_tight(sig[position]);
                    }
                    if let Some(&next) = sig.get(position + 1) {
                        self.set_tight(next);
                    }
                }
            }
            // Pattern contents and format-name components are already atoms.
            K::Pattern | K::Capture | K::Format => return false,
            _ => {}
        }
        true
    }

    fn set_field_spacing(&mut self, sig: &[usize]) {
        let Some(position) = sig.iter().rposition(|&i| self.atoms[i].text == ".") else {
            return;
        };
        let dot = sig[position];
        let before = sig[position - 1];
        let after = sig[position + 1];
        if super::trivia::needs_separator(&[
            self.atoms[before].text,
            self.atoms[dot].text,
            self.atoms[after].text,
        ]) {
            // R5 keeps spaces on both sides of a field dot when gluing would
            // change its tokens, even if just one separator would suffice.
            self.gaps[dot].space = true;
            self.gaps[after].space = true;
        } else {
            self.set_tight(dot);
            self.set_tight(after);
        }
    }

    pub fn format_statement(&mut self, node: &SyntaxNode, indent: usize) {
        let span = self.atom_range(node);
        if span.is_empty() {
            return;
        }
        if node.kind() == K::Arm {
            self.format_arm(node, span, indent);
            return;
        }
        // The header ends at the first brace, whether it opens the statement's
        // own body, a nested reader's block or a layouts table. Expressions
        // have no braces, and patterns are single atoms.
        let header_end = span
            .clone()
            .find(|&i| self.atoms[i].text == "{")
            .map_or(span.end, |open| open + 1);
        let header = span.start..header_end;
        let sig = self.significant(header.clone());
        if node.kind() == K::Check
            && self.overflows(header.clone())
            && let Some(&message) = sig.last()
            && self.atoms[message].kind == K::String
            && node
                .children()
                .any(|child| self.atom_range(&child).end <= message)
        {
            self.set_line(message, indent + 2);
        }
        let groups = self.collect_option_groups(node, header.clone());
        if self.overflows(header.clone()) {
            for group in &groups {
                self.set_line(group.start, indent + 2);
            }
        }
        self.wrap_strings(node, header.clone(), &groups, indent);
        self.wrap_header_expressions(node, header.clone(), indent, &groups);
        // Atomic arguments have no internal break; move only when useful.
        self.move_atomic_argument(node, header.clone(), &sig, indent);
        for child in node.children() {
            match child.kind() {
                K::Type => self.format_reader(&child, indent),
                K::Block => {
                    for statement in child.children() {
                        self.format_statement(&statement, indent + 2);
                    }
                }
                K::Arm if node.kind() == K::Sections => self.format_statement(&child, indent + 2),
                K::If | K::Declaration if node.kind() == K::If => {
                    self.format_statement(&child, indent)
                }
                _ => {}
            }
        }
    }

    /// An arm keeps its modifier, labels and payload on one line. Only an
    /// `after` arm may break before its reader, when its first line
    /// overflows. Blocks in the payload lay out as usual.
    fn format_arm(&mut self, node: &SyntaxNode, span: Range<usize>, indent: usize) {
        let after = node
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .any(|token| token.text() == "after");
        for child in node.children() {
            match child.kind() {
                K::Type => {
                    let mut reader_indent = indent;
                    if after {
                        let reader = self.atom_range(&child);
                        let first_line_end = reader
                            .clone()
                            .find(|&i| self.atoms[i].text == "{")
                            .map_or(reader.end, |open| open + 1);
                        if self.overflows(span.start..first_line_end) {
                            self.set_line(reader.start, indent + 2);
                            // The lines of a block in the reader move with it.
                            self.indent_breaks(reader.start + 1..reader.end, 2);
                            reader_indent = indent + 2;
                        }
                    }
                    self.format_reader(&child, reader_indent);
                }
                K::SparseKeyed => self.format_reader(&child, indent),
                _ => {}
            }
        }
    }

    fn collect_option_groups(&self, node: &SyntaxNode, header: Range<usize>) -> Vec<Range<usize>> {
        let mut starts = Vec::new();
        let mut descendants = node.preorder();
        while let Some(event) = descendants.next() {
            let WalkEvent::Enter(child) = event else {
                continue;
            };
            match child.kind() {
                K::Pattern | K::Capture | K::Block => descendants.skip_subtree(),
                K::Layout | K::Offset | K::AlphabetOption | K::Adjustment => {
                    // An option node can begin with the previous line's trailing
                    // comment; the group starts at the option keyword after it.
                    starts.extend(self.significant(self.atom_range(&child)).first());
                }
                K::Conditional => starts.extend(self.keyword_atoms(&child, &["then", "else"])),
                K::Matrix => starts.extend(self.keyword_atoms(&child, &["strict", "wrapped"])),
                _ => {}
            }
        }
        let keywords: &[&str] = match node.kind() {
            K::List | K::Repeat | K::Sections => &["until", "as", "skip"],
            K::Check => &["at"],
            _ => &[],
        };
        starts.extend(self.keyword_atoms(node, keywords));
        if matches!(node.kind(), K::List | K::Repeat | K::Sections) {
            for terminators in node.children().filter(|n| n.kind() == K::Terminators) {
                let sig = self.significant(self.atom_range(&terminators));
                if let Some(&store) = sig.iter().find(|&&i| self.atoms[i].text == "store") {
                    starts.push(store);
                }
            }
        }
        starts.retain(|start| header.contains(start));
        starts.sort_unstable();
        starts.dedup();
        let end = header
            .clone()
            .find(|&i| self.atoms[i].text == "{")
            .unwrap_or(header.end);
        starts
            .iter()
            .enumerate()
            .map(|(i, &start)| start..starts.get(i + 1).copied().unwrap_or(end))
            .collect()
    }

    /// The atoms of `node`'s direct tokens spelled as one of `words`. These
    /// keywords are tokens of the grammar, never names in an expression.
    fn keyword_atoms(&self, node: &SyntaxNode, words: &[&str]) -> Vec<usize> {
        node.children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| token.kind() == K::Ident && words.contains(&token.text()))
            .map(|token| self.atoms_in(token.text_range()).start)
            .collect()
    }

    fn wrap_strings(
        &mut self,
        node: &SyntaxNode,
        header: Range<usize>,
        groups: &[Range<usize>],
        indent: usize,
    ) {
        let list = node.kind() == K::Expect
            || (node.kind() == K::Setting
                && matches!(self.atoms[header.start].text, "comment" | "stop"));
        let lists: Vec<_> = if list {
            vec![(header.clone(), indent)]
        } else {
            groups
                .iter()
                .filter(|g| self.atoms[g.start].text == "until")
                .map(|g| {
                    (
                        g.clone(),
                        if self.gaps[g.start].line {
                            indent + 2
                        } else {
                            indent
                        },
                    )
                })
                .collect()
        };
        for (group, base) in lists {
            let strings: Vec<_> = group
                .clone()
                .filter(|&i| self.atoms[i].kind == K::String)
                .collect();
            if !strings.is_empty() && self.overflows(group.clone()) {
                for string in strings {
                    self.set_line(string, base + 2);
                }
            }
        }
    }

    /// Lays out the expressions in `header`, through the readers in it, at
    /// the indentation of the option group that holds each one.
    fn wrap_header_expressions(
        &mut self,
        node: &SyntaxNode,
        header: Range<usize>,
        indent: usize,
        groups: &[Range<usize>],
    ) {
        for child in node.children() {
            let span = self.atom_range(&child);
            if span.end <= header.start {
                continue;
            }
            if span.start >= header.end {
                break;
            }
            let indent = groups
                .iter()
                .find(|group| group.contains(&span.start) && self.gaps[group.start].line)
                .map_or(indent, |group| self.gaps[group.start].indent);
            if is_expression(child.kind()) || child.kind() == K::Range {
                self.format_expression(&child, indent);
                if can_move_expressions(node) {
                    self.move_expression(&child, indent);
                }
                continue;
            }
            match child.kind() {
                K::Type => {
                    self.wrap_header_expressions(&child, header.clone(), indent, groups);
                    // Only a statement's reader moves after its `:` or `=`.
                    if is_statement(node.kind()) {
                        self.move_expression(&child, indent);
                    }
                }
                K::ArrayReader => {
                    self.wrap_count(&child, indent);
                    if let Some(element) = child.children().find(|c| c.kind() == K::Type) {
                        self.wrap_header_expressions(&element, header.clone(), indent, groups);
                    }
                }
                K::Labels => self.wrap_labels(span, indent),
                K::LineReader
                | K::Matrix
                | K::Conditional
                | K::Keyed
                | K::Decimal
                | K::Bound
                | K::Vocabulary
                | K::Adjustment
                | K::Layout
                | K::Offset
                | K::Terminators => {
                    self.wrap_header_expressions(&child, header.clone(), indent, groups)
                }
                K::Alphabet => {
                    self.wrap_header_expressions(&child, header.clone(), indent, groups);
                    // `chars` alone has no alphabet to move.
                    let sig = self.significant(span.clone());
                    if let Some(&alphabet) = sig.get(1) {
                        self.move_single_argument(span.clone(), alphabet, indent);
                    }
                }
                K::AlphabetOption => {
                    let sig = self.significant(span.clone());
                    if sig.len() == 2 && self.atoms[sig[1]].kind == K::String {
                        self.move_single_argument(span, sig[1], indent);
                    }
                }
                K::Dimension => self.format_expression(&child, indent),
                _ => {}
            }
        }
    }

    /// Lays out a repetition's count, which breaks inside its brackets like
    /// a complex index.
    fn wrap_count(&mut self, reader: &SyntaxNode, indent: usize) {
        let Some(count) = reader
            .children()
            .find(|child| is_expression(child.kind()) || child.kind() == K::Range)
        else {
            return;
        };
        let brackets: Vec<_> = reader
            .children_with_tokens()
            .filter_map(|element| element.into_token())
            .filter(|token| matches!(token.text(), "[" | "]"))
            .map(|token| self.atoms_in(token.text_range()).start)
            .collect();
        self.format_bracketed(&count, brackets[0]..brackets[1] + 1, indent);
    }

    /// Labels are a string list: when they overflow, each label starts a
    /// continuation line, and every `|` ends the line before it.
    fn wrap_labels(&mut self, labels: Range<usize>, indent: usize) {
        if !self.overflows(labels.clone()) {
            return;
        }
        let strings: Vec<_> = labels
            .filter(|&i| self.atoms[i].kind == K::String)
            .collect();
        for label in strings {
            self.set_line(label, indent + 2);
        }
    }

    fn move_atomic_argument(
        &mut self,
        node: &SyntaxNode,
        header: Range<usize>,
        sig: &[usize],
        indent: usize,
    ) {
        if matches!(node.kind(), K::Setting | K::Format | K::Line | K::Find)
            && sig.len() == 2
            && (node.kind() != K::Setting || self.atoms[sig[1]].kind == K::String)
        {
            self.move_single_argument(header, sig[1], indent);
        }
    }

    fn move_single_argument(&mut self, span: Range<usize>, argument: usize, indent: usize) {
        let suffix = self.suffix(argument + 1);
        if self.overflows(span.start..argument + 1)
            && indent + 2 + self.atoms[argument].text.chars().count() + suffix <= self.width
        {
            self.set_line(argument, indent + 2);
        }
    }
}

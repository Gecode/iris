use std::ops::Range;

use super::layout::Layout;
use crate::{SyntaxKind as K, SyntaxNode};

pub(super) fn is_expression(kind: K) -> bool {
    matches!(
        kind,
        K::Literal
            | K::Name
            | K::HostConstant
            | K::Parenthesized
            | K::Unary
            | K::Binary
            | K::Power
            | K::Call
            | K::Comprehension
            | K::IndexExpression
            | K::Field
            | K::TagTest
    )
}

/// One step of laying out an expression. Steps run in the order in which a
/// recursive walk would reach them; the walk keeps its own stack, as left
/// operands nest far deeper than any thread's stack (Specification §5.12).
///
/// A wrap that runs after the children moves the breaks they already set and
/// never lays them out again: laying them out again would double the work at
/// every nesting level.
enum Step {
    Format(SyntaxNode, usize),
    /// After a dimension's children: wrap it if it still overflows.
    WrapDimension(SyntaxNode, usize),
    /// After an index expression's children: break around a complex index if
    /// the expression still overflows.
    WrapIndex(SyntaxNode, usize),
}

/// Schedules `nodes` to be formatted in order, after the steps above them.
fn push_in_order(
    pending: &mut Vec<Step>,
    nodes: impl IntoIterator<Item = SyntaxNode>,
    indent: usize,
) {
    let start = pending.len();
    pending.extend(nodes.into_iter().map(|node| Step::Format(node, indent)));
    pending[start..].reverse();
}

impl Layout<'_> {
    pub fn format_expression(&mut self, node: &SyntaxNode, indent: usize) {
        let mut pending = vec![Step::Format(node.clone(), indent)];
        while let Some(step) = pending.pop() {
            match step {
                Step::Format(node, indent) => {
                    self.laid_out_nodes += 1;
                    self.format_expression_step(&node, indent, &mut pending)
                }
                Step::WrapDimension(node, indent) => self.wrap_dimension(&node, indent),
                Step::WrapIndex(node, indent) => self.wrap_index(&node, indent),
            }
        }
    }

    fn format_expression_step(
        &mut self,
        node: &SyntaxNode,
        indent: usize,
        pending: &mut Vec<Step>,
    ) {
        let span = self.atom_range(node);
        if !self.overflows(span.clone()) {
            return;
        }
        match node.kind() {
            K::Binary | K::Power => {
                let mut operands = Vec::new();
                let mut operators = Vec::new();
                self.collect_binary_chain(node, precedence(node), &mut operands, &mut operators);
                for operator in operators {
                    let next = (operator + 1..span.end).find(|&i| self.atoms[i].kind != K::Comment);
                    if let Some(next) = next {
                        self.set_line(next, indent + 2);
                    }
                }
                push_in_order(pending, operands, indent + 2);
            }
            K::Range => {
                // A newline after the range operator ends the reader.
                // Keep both bounds attached and wrap inside their expressions.
                push_in_order(pending, node.children(), indent);
            }
            K::Call => self.wrap_call(node, indent, pending),
            K::Comprehension => self.wrap_comprehension(node, indent, pending),
            K::Parenthesized => self.wrap_delimited(node, indent, pending),
            K::Dimension => {
                pending.push(Step::WrapDimension(node.clone(), indent));
                push_in_order(pending, node.children(), indent);
            }
            K::IndexExpression => {
                // An atomic suffix stays attached. A complex index may use its
                // own internal breaks, retaining the postfix chain's tokens.
                pending.push(Step::WrapIndex(node.clone(), indent));
                push_in_order(pending, node.children(), indent);
            }
            K::Unary | K::Field | K::TagTest => push_in_order(pending, node.children(), indent),
            _ => {}
        }
    }

    fn collect_binary_chain(
        &self,
        node: &SyntaxNode,
        level: u8,
        operands: &mut Vec<SyntaxNode>,
        operators: &mut Vec<usize>,
    ) {
        if matches!(node.kind(), K::Binary | K::Power) && precedence(node) == level {
            let mut children = node.children();
            let left = children.next().expect("clean binary has left operand");
            let right = children.next().expect("clean binary has right operand");
            self.collect_binary_chain(&left, level, operands, operators);
            let operator = self.atoms_in(binary_operator(node).text_range()).start;
            operators.push(operator);
            self.collect_binary_chain(&right, level, operands, operators);
        } else {
            operands.push(node.clone());
        }
    }

    fn wrap_call(&mut self, node: &SyntaxNode, indent: usize, pending: &mut Vec<Step>) {
        let span = self.atom_range(node);
        let close = *self.significant(span.clone()).last().unwrap();
        for argument in node.children() {
            self.set_line(self.atom_range(&argument).start, indent + 2);
        }
        self.set_line(close, indent);
        push_in_order(pending, node.children(), indent + 2);
    }

    fn wrap_comprehension(&mut self, node: &SyntaxNode, indent: usize, pending: &mut Vec<Step>) {
        let span = self.atom_range(node);
        let children: Vec<_> = node.children().collect();
        let domain = &children[0];
        let body = children.last().expect("clean comprehension has a body");
        let filter = children.iter().find(|child| child.kind() == K::Filter);
        let body_span = self.atom_range(body);
        let sig = self.significant(span.clone());
        self.set_line(body_span.start, indent + 2);
        self.set_line(*sig.last().unwrap(), indent);
        let head_end = body_span.start;
        pending.push(Step::Format(body.clone(), indent + 2));
        if self.overflows(span.start..head_end) {
            let binding = sig[2];
            self.set_line(binding, indent + 2);
            if let Some(filter) = filter {
                // A filter that still does not fit continues the binding's line.
                let mut filter_indent = indent + 2;
                if self.overflows(binding..head_end) {
                    filter_indent += 2;
                    self.set_line(self.atom_range(filter).start, filter_indent);
                }
                let condition = filter.first_child().expect("clean filter has a condition");
                pending.push(Step::Format(condition, filter_indent));
            }
            pending.push(Step::Format(domain.clone(), indent + 2));
        }
    }

    /// Lays out an expression that a reader encloses in `brackets`, such as
    /// a repetition's count. Like a parenthesized expression, it breaks
    /// after the opening and before the closing bracket when they overflow.
    pub fn format_bracketed(
        &mut self,
        content: &SyntaxNode,
        brackets: Range<usize>,
        indent: usize,
    ) {
        if is_atomic(content) || !self.overflows(brackets.clone()) {
            return;
        }
        let first = self.significant(self.atom_range(content))[0];
        self.set_line(first, indent + 2);
        self.set_line(brackets.end - 1, indent);
        self.format_expression(content, indent + 2);
    }

    fn wrap_delimited(&mut self, node: &SyntaxNode, indent: usize, pending: &mut Vec<Step>) {
        if self.break_delimiters(node, indent) {
            push_in_order(pending, node.children(), indent + 2);
        }
    }

    fn wrap_dimension(&mut self, node: &SyntaxNode, indent: usize) {
        if self.overflows(self.atom_range(node))
            && node.children().any(|child| !is_atomic(&child))
            && self.break_delimiters(node, indent)
        {
            for child in node.children() {
                self.deepen_if_overflowing(&child);
            }
        }
    }

    fn wrap_index(&mut self, node: &SyntaxNode, indent: usize) {
        let index = node.children().nth(1).expect("clean index has subscript");
        if is_atomic(&index) {
            return;
        }
        let span = self.atom_range(node);
        if self.overflows(span.clone()) {
            let close = self
                .last_significant(span)
                .expect("clean index has a closing bracket");
            self.set_line(self.atom_range(&index).start, indent + 2);
            self.set_line(close, indent);
            self.deepen_if_overflowing(&index);
        }
    }

    /// Puts a delimited group's content on its own lines at `indent + 2` and
    /// its closing delimiter at `indent`. Returns false, changing nothing, for
    /// an empty group and for a dimension of plain atoms.
    fn break_delimiters(&mut self, node: &SyntaxNode, indent: usize) -> bool {
        let sig = self.significant(self.atom_range(node));
        if sig.len() < 3
            || (node.kind() == K::Dimension
                && node
                    .children()
                    .all(|child| matches!(child.kind(), K::Literal | K::Name | K::HostConstant)))
        {
            return false;
        }
        self.set_line(sig[1], indent + 2);
        self.set_line(*sig.last().unwrap(), indent);
        true
    }

    /// After a wrap moved an expression that is already laid out two columns
    /// deeper, moves the breaks inside it with it if it still overflows, as
    /// laying it out again at the deeper indent would.
    fn deepen_if_overflowing(&mut self, node: &SyntaxNode) {
        let span = self.atom_range(node);
        if self.overflows(span.clone()) {
            self.indent_breaks(span.start + 1..span.end, 2);
        }
    }

    pub fn move_expression(&mut self, node: &SyntaxNode, indent: usize) {
        let span = self.atom_range(node);
        if !self.overflows(span.clone())
            || span.is_empty()
            || self.gaps[span.start + 1..span.end]
                .iter()
                .any(|gap| gap.line)
        {
            return;
        }
        let width: usize = span
            .clone()
            .map(|i| {
                self.atoms[i].text.chars().count()
                    + usize::from(i > span.start && self.gaps[i].space)
            })
            .sum();
        if indent + 2 + width + self.suffix(span.end) <= self.width {
            self.set_line(span.start, indent + 2);
        }
    }
}

fn precedence(node: &SyntaxNode) -> u8 {
    if node.kind() == K::Power {
        return 7;
    }
    let operator = binary_operator(node);
    match operator.text() {
        "||" => 1,
        "&&" => 2,
        "==" | "!=" => 3,
        "<" | ">" | "<=" | ">=" => 4,
        "+" | "-" => 5,
        "*" | "/" | "%" => 6,
        _ => 7,
    }
}

fn is_atomic(node: &SyntaxNode) -> bool {
    matches!(node.kind(), K::Literal | K::Name | K::HostConstant)
        || (node.kind() == K::Unary && node.children().all(|child| is_atomic(&child)))
}

fn binary_operator(node: &SyntaxNode) -> crate::SyntaxToken {
    node.children_with_tokens()
        .filter_map(|element| element.into_token())
        .find(|token| token.kind() == K::Punct)
        .expect("clean binary has operator")
}

#[cfg(test)]
mod tests {
    use super::Layout;
    use crate::{LanguageVersion, SyntaxKind, lexer, parse};

    /// Nested blocks whose 102-column indentation exceeds every tested width,
    /// so every wrapped subscript still overflows on its own line.
    const BLOCKS: usize = 51;

    fn tokens(source: &str) -> Vec<(SyntaxKind, String)> {
        lexer::lex(source, "nesting test".into())
            .tokens
            .into_iter()
            .filter(|token| token.kind != SyntaxKind::Whitespace)
            .map(|token| (token.kind, source[token.range].to_owned()))
            .collect()
    }

    #[test]
    fn nested_index_layout_is_linear() {
        for levels in [16, 32, 64] {
            let index = "x[".repeat(levels) + "0" + &"]".repeat(levels);
            for width in [40, 80, 100] {
                for statement in [format!("let y = {index}"), format!("y: [{index}] int")] {
                    let source = format!(
                        "n: int\nx: [1] int\n{}{statement}\n{}",
                        "rows: [1] {\n".repeat(BLOCKS),
                        "}\n".repeat(BLOCKS)
                    );
                    let parsed =
                        parse(source.as_bytes(), "nesting test", LanguageVersion::V1_0).unwrap();
                    assert!(parsed.diagnostics().is_empty(), "{statement}");
                    let root = parsed.syntax();
                    let mut layout = Layout::new(&source, &root, width);
                    layout.format_document(&root);
                    let nodes = root.descendants().count();
                    assert!(
                        layout.laid_out_nodes <= nodes,
                        "{levels} levels at width {width}: laid out {} times for {nodes} nodes \
                         in {statement}",
                        layout.laid_out_nodes
                    );
                    let output = layout.render_document();
                    assert_eq!(tokens(&output), tokens(&source), "{statement}");
                    let options = crate::FormatOptions { line_width: width };
                    let again = crate::format(
                        output.as_bytes(),
                        "nesting test",
                        LanguageVersion::V1_0,
                        options,
                    )
                    .unwrap();
                    assert_eq!(
                        again, output,
                        "{levels} levels at width {width}: {statement}"
                    );
                }
            }
        }
    }
}

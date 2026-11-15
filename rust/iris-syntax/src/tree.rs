//! The concrete syntax tree and the nodes, tokens and text taken from it.
//!
//! Left operands can nest tens of thousands of nodes deep (Specification
//! §5.12), and rowan frees a tree by recursion once its last owner is gone.
//! Every handle here therefore keeps its [`SyntaxTree`] and releases it after
//! its rowan value, so the last owner of a tree is always a `SyntaxTree`,
//! which frees a deep tree without recursion. Handles of shallower trees
//! keep nothing more than rowan's, as rowan frees those safely.
//!
//! Release builds have no link-time optimization, so the forwarding methods
//! are `#[inline]` to let other crates inline them, as they did rowan's
//! generic methods.

use std::{fmt, iter::FusedIterator, rc::Rc, sync::Arc};

use rowan::{TextRange, WalkEvent};

use crate::syntax::{IrisLanguage, SyntaxKind};

type RawNode = rowan::SyntaxNode<IrisLanguage>;
type RawToken = rowan::SyntaxToken<IrisLanguage>;
type RawElement = rowan::SyntaxElement<IrisLanguage>;

/// A concrete syntax tree, shared by its [`Parse`](crate::Parse) and by every
/// node, token and text taken from it.
#[derive(Clone)]
pub struct SyntaxTree(Arc<GreenTree>);

struct GreenTree {
    root: rowan::GreenNode,
    depth: usize,
}

/// The deepest tree that rowan frees by recursion. A level takes about 430
/// bytes of stack in a debug build and 85 in a release build, so this needs
/// at most about 110 KiB. Ordinary specs are much shallower and cost nothing
/// more to free.
const RECURSIVE_FREE_DEPTH: usize = 256;

impl SyntaxTree {
    /// `depth` is the number of node levels in the tree under `root`.
    pub(crate) fn new(root: rowan::GreenNode, depth: usize) -> Self {
        Self(Arc::new(GreenTree { root, depth }))
    }

    pub fn root(&self) -> SyntaxNode {
        SyntaxNode {
            raw: RawNode::new_root(self.0.root.clone()),
            tree: (self.0.depth > RECURSIVE_FREE_DEPTH).then(|| Rc::new(self.clone())),
        }
    }
}

impl fmt::Debug for SyntaxTree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SyntaxTree")
            .field("root", &self.0.root)
            .finish()
    }
}

impl Drop for GreenTree {
    fn drop(&mut self) {
        if self.depth > RECURSIVE_FREE_DEPTH {
            let placeholder = rowan::GreenNode::new(SyntaxKind::Root.into(), []);
            free_without_recursion(std::mem::replace(&mut self.root, placeholder));
        }
    }
}

/// Frees `root` with constant stack depth if no other owner keeps it alive.
///
/// Every node is first held once more for each place it has in the tree,
/// parents before children. Releasing them in that order frees each node
/// while its children are still held, so no node frees another.
fn free_without_recursion(root: rowan::GreenNode) {
    let mut nodes = vec![root];
    let mut next = 0;
    while let Some(node) = nodes.get(next).cloned() {
        nodes.extend(
            node.children()
                .filter_map(|child| child.into_node().map(ToOwned::to_owned)),
        );
        next += 1;
    }
    for node in nodes {
        drop(node);
    }
}

/// The tree a handle keeps, if rowan cannot free it by recursion. One `Rc`
/// per [`SyntaxTree::root`] call keeps handle clones as cheap as rowan's own,
/// which are not `Send` either.
type TreeOwner = Option<Rc<SyntaxTree>>;

/// A node of a [`SyntaxTree`]. It may outlive the [`Parse`](crate::Parse) it
/// came from: it keeps a deep tree, and rowan frees a shallow one safely.
#[derive(Clone)]
pub struct SyntaxNode {
    // Declared before `tree`, so that it is dropped first.
    raw: RawNode,
    tree: TreeOwner,
}

/// A token of a [`SyntaxTree`]. It keeps the tree, as a [`SyntaxNode`] does.
#[derive(Clone)]
pub struct SyntaxToken {
    // Declared before `tree`, so that it is dropped first.
    raw: RawToken,
    tree: TreeOwner,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SyntaxElement {
    Node(SyntaxNode),
    Token(SyntaxToken),
}

/// The text of a [`SyntaxNode`], read without copying.
#[derive(Clone)]
pub struct SyntaxText {
    // Declared before `tree`, so that it is dropped first.
    raw: rowan::SyntaxText,
    #[expect(dead_code, reason = "held only to be dropped after `raw`")]
    tree: TreeOwner,
}

impl SyntaxNode {
    #[inline]
    pub fn kind(&self) -> SyntaxKind {
        self.raw.kind()
    }
    #[inline]
    pub fn text_range(&self) -> TextRange {
        self.raw.text_range()
    }
    #[inline]
    pub fn text(&self) -> SyntaxText {
        SyntaxText {
            raw: self.raw.text(),
            tree: self.tree.clone(),
        }
    }
    #[inline]
    pub fn parent(&self) -> Option<SyntaxNode> {
        self.raw.parent().map(|raw| self.node(raw))
    }
    /// This node and its ancestors.
    #[inline]
    pub fn ancestors(&self) -> Ancestors {
        Ancestors {
            next: Some(self.raw.clone()),
            tree: self.tree.clone(),
        }
    }
    #[inline]
    pub fn children(&self) -> Children {
        Children {
            raw: self.raw.children(),
            tree: self.tree.clone(),
        }
    }
    #[inline]
    pub fn children_with_tokens(&self) -> ChildrenWithTokens {
        ChildrenWithTokens {
            raw: self.raw.children_with_tokens(),
            tree: self.tree.clone(),
        }
    }
    #[inline]
    pub fn first_child(&self) -> Option<SyntaxNode> {
        self.raw.first_child().map(|raw| self.node(raw))
    }
    #[inline]
    pub fn last_child(&self) -> Option<SyntaxNode> {
        self.raw.last_child().map(|raw| self.node(raw))
    }
    #[inline]
    pub fn next_sibling(&self) -> Option<SyntaxNode> {
        self.raw.next_sibling().map(|raw| self.node(raw))
    }
    #[inline]
    pub fn prev_sibling(&self) -> Option<SyntaxNode> {
        self.raw.prev_sibling().map(|raw| self.node(raw))
    }
    #[inline]
    pub fn first_token(&self) -> Option<SyntaxToken> {
        self.raw.first_token().map(|raw| self.token(raw))
    }
    #[inline]
    pub fn last_token(&self) -> Option<SyntaxToken> {
        self.raw.last_token().map(|raw| self.token(raw))
    }
    /// This node and its descendant nodes, in preorder.
    #[inline]
    pub fn descendants(&self) -> Descendants {
        Descendants(self.preorder())
    }
    /// This node and its descendants, tokens included, in preorder.
    #[inline]
    pub fn descendants_with_tokens(&self) -> DescendantsWithTokens {
        DescendantsWithTokens(self.preorder_with_tokens())
    }
    /// Enter and leave events for this node and its descendant nodes.
    #[inline]
    pub fn preorder(&self) -> Preorder {
        Preorder {
            raw: self.raw.preorder(),
            tree: self.tree.clone(),
        }
    }
    /// Enter and leave events for this node and its descendants, tokens
    /// included.
    #[inline]
    pub fn preorder_with_tokens(&self) -> PreorderWithTokens {
        PreorderWithTokens {
            raw: self.raw.preorder_with_tokens(),
            tree: self.tree.clone(),
        }
    }

    #[inline]
    fn node(&self, raw: RawNode) -> SyntaxNode {
        node(&self.tree, raw)
    }
    #[inline]
    fn token(&self, raw: RawToken) -> SyntaxToken {
        token(&self.tree, raw)
    }
}

impl SyntaxToken {
    #[inline]
    pub fn kind(&self) -> SyntaxKind {
        self.raw.kind()
    }
    #[inline]
    pub fn text_range(&self) -> TextRange {
        self.raw.text_range()
    }
    #[inline]
    pub fn text(&self) -> &str {
        self.raw.text()
    }
    #[inline]
    pub fn parent(&self) -> Option<SyntaxNode> {
        self.raw.parent().map(|raw| node(&self.tree, raw))
    }
    /// The parent and its ancestors.
    #[inline]
    pub fn parent_ancestors(&self) -> Ancestors {
        Ancestors {
            next: self.raw.parent(),
            tree: self.tree.clone(),
        }
    }
    #[inline]
    pub fn next_token(&self) -> Option<SyntaxToken> {
        self.raw.next_token().map(|raw| token(&self.tree, raw))
    }
    #[inline]
    pub fn prev_token(&self) -> Option<SyntaxToken> {
        self.raw.prev_token().map(|raw| token(&self.tree, raw))
    }
}

impl SyntaxElement {
    #[inline]
    pub fn kind(&self) -> SyntaxKind {
        match self {
            Self::Node(node) => node.kind(),
            Self::Token(token) => token.kind(),
        }
    }
    #[inline]
    pub fn text_range(&self) -> TextRange {
        match self {
            Self::Node(node) => node.text_range(),
            Self::Token(token) => token.text_range(),
        }
    }
    #[inline]
    pub fn parent(&self) -> Option<SyntaxNode> {
        match self {
            Self::Node(node) => node.parent(),
            Self::Token(token) => token.parent(),
        }
    }
    #[inline]
    pub fn into_node(self) -> Option<SyntaxNode> {
        match self {
            Self::Node(node) => Some(node),
            Self::Token(_) => None,
        }
    }
    #[inline]
    pub fn into_token(self) -> Option<SyntaxToken> {
        match self {
            Self::Node(_) => None,
            Self::Token(token) => Some(token),
        }
    }
    #[inline]
    pub fn as_node(&self) -> Option<&SyntaxNode> {
        match self {
            Self::Node(node) => Some(node),
            Self::Token(_) => None,
        }
    }
    #[inline]
    pub fn as_token(&self) -> Option<&SyntaxToken> {
        match self {
            Self::Node(_) => None,
            Self::Token(token) => Some(token),
        }
    }
}

impl From<SyntaxNode> for SyntaxElement {
    #[inline]
    fn from(node: SyntaxNode) -> Self {
        Self::Node(node)
    }
}

impl From<SyntaxToken> for SyntaxElement {
    #[inline]
    fn from(token: SyntaxToken) -> Self {
        Self::Token(token)
    }
}

impl SyntaxText {
    #[inline]
    pub fn len(&self) -> rowan::TextSize {
        self.raw.len()
    }
    #[inline]
    pub fn is_empty(&self) -> bool {
        self.raw.is_empty()
    }
}

// The iterators below keep the tree, as nodes do, and release it after their
// rowan iterator. They implement only `next`, so that every other method of
// `Iterator`, such as `fold` and `count`, consumes the whole iterator and
// drops its fields in order. An adapter that captured the tree in a closure
// would drop the tree first.

/// The nodes of [`SyntaxNode::ancestors`] and
/// [`SyntaxToken::parent_ancestors`], innermost first.
pub struct Ancestors {
    // Declared before `tree`, so that it is dropped first.
    next: Option<RawNode>,
    tree: TreeOwner,
}

impl Iterator for Ancestors {
    type Item = SyntaxNode;
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let raw = self.next.take()?;
        self.next = raw.parent();
        Some(node(&self.tree, raw))
    }
}

impl FusedIterator for Ancestors {}

/// The child nodes of [`SyntaxNode::children`].
pub struct Children {
    // Declared before `tree`, so that it is dropped first.
    raw: rowan::SyntaxNodeChildren<IrisLanguage>,
    tree: TreeOwner,
}

impl Iterator for Children {
    type Item = SyntaxNode;
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.raw.next().map(|raw| node(&self.tree, raw))
    }
}

/// The child nodes and tokens of [`SyntaxNode::children_with_tokens`].
pub struct ChildrenWithTokens {
    // Declared before `tree`, so that it is dropped first.
    raw: rowan::SyntaxElementChildren<IrisLanguage>,
    tree: TreeOwner,
}

impl Iterator for ChildrenWithTokens {
    type Item = SyntaxElement;
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        self.raw.next().map(|raw| element(&self.tree, raw))
    }
}

/// The nodes of [`SyntaxNode::descendants`].
pub struct Descendants(Preorder);

impl Iterator for Descendants {
    type Item = SyntaxNode;
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let WalkEvent::Enter(node) = self.0.next()? {
                return Some(node);
            }
        }
    }
}

/// The nodes and tokens of [`SyntaxNode::descendants_with_tokens`].
pub struct DescendantsWithTokens(PreorderWithTokens);

impl Iterator for DescendantsWithTokens {
    type Item = SyntaxElement;
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let WalkEvent::Enter(element) = self.0.next()? {
                return Some(element);
            }
        }
    }
}

/// The events of [`SyntaxNode::preorder`].
pub struct Preorder {
    // Declared before `tree`, so that it is dropped first.
    raw: rowan::api::Preorder<IrisLanguage>,
    tree: TreeOwner,
}

impl Preorder {
    /// Continues after the subtree just entered.
    #[inline]
    pub fn skip_subtree(&mut self) {
        self.raw.skip_subtree();
    }
}

impl Iterator for Preorder {
    type Item = WalkEvent<SyntaxNode>;
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let event = self.raw.next()?;
        Some(event.map(|raw| node(&self.tree, raw)))
    }
}

/// The events of [`SyntaxNode::preorder_with_tokens`].
pub struct PreorderWithTokens {
    // Declared before `tree`, so that it is dropped first.
    raw: rowan::api::PreorderWithTokens<IrisLanguage>,
    tree: TreeOwner,
}

impl PreorderWithTokens {
    /// Continues after the subtree just entered.
    #[inline]
    pub fn skip_subtree(&mut self) {
        self.raw.skip_subtree();
    }
}

impl Iterator for PreorderWithTokens {
    type Item = WalkEvent<SyntaxElement>;
    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        let event = self.raw.next()?;
        Some(event.map(|raw| element(&self.tree, raw)))
    }
}

#[inline]
fn node(tree: &TreeOwner, raw: RawNode) -> SyntaxNode {
    SyntaxNode {
        raw,
        tree: tree.clone(),
    }
}

#[inline]
fn token(tree: &TreeOwner, raw: RawToken) -> SyntaxToken {
    SyntaxToken {
        raw,
        tree: tree.clone(),
    }
}

#[inline]
fn element(tree: &TreeOwner, raw: RawElement) -> SyntaxElement {
    match raw {
        rowan::NodeOrToken::Node(raw) => SyntaxElement::Node(node(tree, raw)),
        rowan::NodeOrToken::Token(raw) => SyntaxElement::Token(token(tree, raw)),
    }
}

// Nodes and tokens are equal when they are the same place in the same tree,
// and texts when they read the same.
impl PartialEq for SyntaxNode {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}
impl Eq for SyntaxNode {}

impl PartialEq for SyntaxToken {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}
impl Eq for SyntaxToken {}

impl PartialEq for SyntaxText {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}
impl Eq for SyntaxText {}

impl std::hash::Hash for SyntaxNode {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

impl std::hash::Hash for SyntaxToken {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

impl fmt::Debug for SyntaxNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw.fmt(f)
    }
}

impl fmt::Display for SyntaxNode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw.fmt(f)
    }
}

impl fmt::Debug for SyntaxToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw.fmt(f)
    }
}

impl fmt::Display for SyntaxToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw.fmt(f)
    }
}

impl fmt::Debug for SyntaxText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw.fmt(f)
    }
}

impl fmt::Display for SyntaxText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw.fmt(f)
    }
}

impl PartialEq<str> for SyntaxText {
    #[inline]
    fn eq(&self, other: &str) -> bool {
        self.raw == other
    }
}

impl PartialEq<&str> for SyntaxText {
    #[inline]
    fn eq(&self, other: &&str) -> bool {
        self.raw == *other
    }
}

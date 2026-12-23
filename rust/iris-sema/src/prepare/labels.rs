//! Distinct labels in declaration order, with a hash index from each label
//! to its position, so that execution finds the label an input token or
//! character names in constant time however many labels a reader lists.
use std::{borrow::Borrow, collections::HashMap, hash::Hash};

/// Distinct labels, such as the words of a vocabulary or of a `layouts`
/// declaration, or the characters of an alphabet, in declaration order.
///
/// Lookups hash input text, so the index keeps the standard library's
/// randomly keyed hasher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels<T: Eq + Hash> {
    labels: Vec<T>,
    positions: HashMap<T, usize>,
}
impl<T: Clone + Eq + Hash> Labels<T> {
    /// Append `label` unless it is already listed, and tell whether it was
    /// appended.
    pub fn insert(&mut self, label: T) -> bool {
        if self.positions.contains_key(&label) {
            return false;
        }
        self.positions.insert(label.clone(), self.labels.len());
        self.labels.push(label);
        true
    }
}
impl<T: Eq + Hash> Labels<T> {
    /// The zero-based position of `label`, if it is listed.
    pub fn position<Q>(&self, label: &Q) -> Option<usize>
    where
        T: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.positions.get(label).copied()
    }
    /// Whether `label` is listed.
    pub fn contains<Q>(&self, label: &Q) -> bool
    where
        T: Borrow<Q>,
        Q: Eq + Hash + ?Sized,
    {
        self.positions.contains_key(label)
    }
    /// The labels in declaration order.
    pub fn as_slice(&self) -> &[T] {
        &self.labels
    }
    pub fn len(&self) -> usize {
        self.labels.len()
    }
    pub fn is_empty(&self) -> bool {
        self.labels.is_empty()
    }
}
impl<T: Eq + Hash> Default for Labels<T> {
    fn default() -> Self {
        Self {
            labels: Vec::new(),
            positions: HashMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Labels;

    #[test]
    fn labels_keep_their_order_and_refuse_repeats() {
        let mut labels = Labels::default();
        assert!(labels.insert("b".to_owned()));
        assert!(labels.insert("a".to_owned()));
        assert!(!labels.insert("b".to_owned()));
        assert_eq!(labels.as_slice(), ["b", "a"]);
        assert_eq!(labels.position("a"), Some(1));
        assert_eq!(labels.position("c"), None);
        assert!(labels.contains("b") && !labels.contains("c"));
        assert_eq!(labels.len(), 2);
    }
}

use crate::{Nonterminal, ProductionId, Source, Span};

/// An identifier local to one parse forest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(pub(crate) usize);

/// One production and its ordered child nodes. Child nodes can contain shared alternatives.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Alternative {
    pub production: ProductionId,
    pub children: Vec<NodeId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NodeKind {
    Nonterminal {
        symbol: Nonterminal,
        alternatives: Vec<Alternative>,
    },
    Literal(String),
    Character(char),
    Skipped {
        error_offset: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForestNode {
    pub span: Span,
    pub kind: NodeKind,
}

impl ForestNode {
    pub fn alternatives(&self) -> &[Alternative] {
        match &self.kind {
            NodeKind::Nonterminal { alternatives, .. } => alternatives,
            _ => &[],
        }
    }
}

/// A finite graph that can contain ambiguity and cycles.
/// This internal forest is not yet a Rascal UPTR value.
#[derive(Debug)]
pub struct ParseForest {
    pub(crate) source: Source,
    pub(crate) nodes: Vec<ForestNode>,
    pub(crate) root: NodeId,
}

impl ParseForest {
    pub fn source(&self) -> &Source {
        &self.source
    }

    pub fn root(&self) -> NodeId {
        self.root
    }

    pub fn node(&self, id: NodeId) -> &ForestNode {
        &self.nodes[id.0]
    }

    /// The arena can include partial results that are not reachable from the root.
    pub fn nodes(&self) -> &[ForestNode] {
        &self.nodes
    }

    /// Inspect reachable alternatives without enumerating trees.
    pub fn has_ambiguity(&self) -> bool {
        let mut visited = vec![false; self.nodes.len()];
        let mut pending = vec![self.root];
        while let Some(id) = pending.pop() {
            if std::mem::replace(&mut visited[id.0], true) {
                continue;
            }
            let node = self.node(id);
            if node.alternatives().len() > 1 {
                return true;
            }
            for alternative in node.alternatives() {
                pending.extend(alternative.children.iter().copied());
            }
        }
        false
    }

    /// Inspect graph edges without recursive traversal or tree expansion.
    pub fn has_cycles(&self) -> bool {
        let mut colors = vec![0u8; self.nodes.len()];
        let mut pending = vec![(self.root, false)];
        while let Some((id, exit)) = pending.pop() {
            if exit {
                colors[id.0] = 2;
                continue;
            }
            match colors[id.0] {
                1 => return true,
                2 => continue,
                _ => {}
            }
            colors[id.0] = 1;
            pending.push((id, true));
            for alternative in self.node(id).alternatives() {
                pending.extend(alternative.children.iter().map(|child| (*child, false)));
            }
        }
        false
    }
}

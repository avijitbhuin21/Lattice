//! Object model for the node store: CST nodes (Merkle DAG), text/binary
//! escape hatches, chunked large binaries, directory trees, and tombstones.

use crate::hash::Hash;
use serde::{Deserialize, Serialize};

/// One child slot of a CST node: the whitespace gap preceding the child plus
/// the child's hash. Storing gaps on the parent keeps leaves shareable while
/// guaranteeing byte-identical reconstruction.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct NodeChild {
    pub gap: String,
    pub hash: Hash,
}

/// A single CST node in the Merkle DAG.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct CstNode {
    pub kind: String,
    /// Grammar identity ("rust@0.24.0"): re-parsing history with a newer
    /// grammar version yields new node identities, never mutates old ones.
    pub grammar: String,
    /// Leaf text; None for internal nodes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<NodeChild>,
}

/// A directory-tree entry pointing at a file object or a subtree.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TreeEntry {
    pub name: String,
    pub kind: EntryKind,
    pub hash: Hash,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EntryKind {
    Cst,
    Text,
    Binary,
    ChunkedBinary,
    Tree,
}

/// The store's object envelope: every persisted object is one of these.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Object {
    /// CST node (subtree-granular Merkle DAG).
    Node(CstNode),
    /// Line-structured text blob for unparseable/unknown-language files.
    TextBlob { lines: Vec<String>, trailing_newline: bool },
    /// Opaque binary blob (base64 payload).
    BinBlob { data_b64: String },
    /// Content-defined chunk of a large binary (base64 payload).
    Chunk { data_b64: String },
    /// Large binary as an ordered list of FastCDC chunks.
    ChunkedBlob { chunks: Vec<Hash>, total_len: u64 },
    /// Directory tree.
    Tree { entries: Vec<TreeEntry> },
    /// A parsed file: root CST node plus the grammar used.
    CstFile { root: Hash, grammar: String },
    /// A landed change (§3.3).
    Change(Box<crate::change::Change>),
    /// A first-class divergence: a storable, syncable true conflict.
    Divergence(Box<crate::merge_stack::Divergence>),
    /// A proposal: change + machine-checkable claims, awaiting the gate.
    Proposal(Box<crate::proposal::Proposal>),
    /// Redaction tombstone: replaces a node's content in place. The original
    /// hash stays the object's address so parent hashes remain valid.
    Tombstone {
        original: Hash,
        who: String,
        when_unix: u64,
        why: String,
    },
}

impl Object {
    /// Canonical serialized bytes used both for hashing and for storage.
    pub fn canonical_bytes(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("object serialization cannot fail")
    }

    /// Content hash of the object.
    pub fn hash(&self) -> Hash {
        Hash::of_bytes(&self.canonical_bytes())
    }
}

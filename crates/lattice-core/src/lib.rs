//! Lattice core: content-addressed node store, symbol identities, change
//! objects, merge algebra, snapshot engine, and Git interop.

pub mod advisory;
pub mod atomic;
pub mod authtoken;
pub mod capability;
pub mod change;
pub mod claims;
pub mod cst;
pub mod edit_api;
pub mod events;
pub mod federation;
pub mod format;
pub mod fsutil;
pub mod gate;
pub mod gitio;
pub mod identity;
pub mod knowledge;
pub mod lockfile;
pub mod merge_stack;
pub mod object;
pub mod pathcase;
pub mod policy;
pub mod proposal;
pub mod query;
pub mod readset;
pub mod relpath;
pub mod repo;
pub mod search;
pub mod session;
pub mod snapshot;
pub mod store;
pub mod symbol_store;
pub mod sync;
pub mod trust;
pub mod workspace;

pub use lattice_merge::{
    algebra, checks, diff_ops, engine_b, hash, hidden, linemerge, metrics, parsers,
    structural_merge, symbols,
};

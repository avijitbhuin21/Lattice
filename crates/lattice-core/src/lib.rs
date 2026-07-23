//! Lattice core: content-addressed node store, symbol identities, change
//! objects, merge algebra, snapshot engine, and Git interop.

pub mod advisory;
pub mod algebra;
pub mod atomic;
pub mod capability;
pub mod change;
pub mod claims;
pub mod cst;
pub mod edit_api;
pub mod events;
pub mod federation;
pub mod gate;
pub mod gitio;
pub mod hash;
pub mod knowledge;
pub mod linemerge;
pub mod merge_stack;
pub mod object;
pub mod parsers;
pub mod policy;
pub mod proposal;
pub mod query;
pub mod readset;
pub mod repo;
pub mod search;
pub mod session;
pub mod snapshot;
pub mod store;
pub mod structural_merge;
pub mod symbols;
pub mod sync;
pub mod trust;
pub mod workspace;

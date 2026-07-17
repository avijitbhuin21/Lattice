//! Lattice core: content-addressed node store, symbol identities, change
//! objects, merge algebra, snapshot engine, and Git interop.

pub mod algebra;
pub mod change;
pub mod cst;
pub mod gitio;
pub mod hash;
pub mod object;
pub mod repo;
pub mod snapshot;
pub mod store;
pub mod symbols;

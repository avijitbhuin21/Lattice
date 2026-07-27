//! On-disk persistence for the symbol identity table (`.lat/symbols.json`).
//!
//! The table itself and its reconciliation live in `lattice-merge`, which is
//! pure by contract — it knows nothing about `.lat/` or any file format. The
//! read and write halves stay here, on the side of the boundary that owns the
//! on-disk layout.

use anyhow::Result;
use lattice_merge::metrics::bump_symbol_table_load;
use lattice_merge::symbols::SymbolTable;
use std::path::Path;

/// Load the table from a JSON file, or start empty.
pub fn load(path: &Path) -> Result<SymbolTable> {
    if path.exists() {
        bump_symbol_table_load();
        Ok(serde_json::from_slice(&std::fs::read(path)?)?)
    } else {
        Ok(SymbolTable::default())
    }
}

/// Persist the table as JSON.
pub fn save(table: &SymbolTable, path: &Path) -> Result<()> {
    std::fs::write(path, serde_json::to_vec_pretty(table)?)?;
    Ok(())
}

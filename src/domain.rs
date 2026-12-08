//! The pure domain model: types and rules with no I/O and no web or database types.
//!
//! Everything here is deterministic and unit-tested. The `store`, `http` and `advisor`
//! modules depend on this module, never the other way round.

pub mod alias;
pub mod gap;
pub mod profile;
pub mod skill;

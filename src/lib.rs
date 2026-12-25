//! FlutterReady: static readiness checks for the 2026-2027 Flutter migrations.
//!
//! The same rule engine runs on packages in the local pub cache and on archives
//! downloaded from pub.dev, so the CLI, the index and the MCP server agree.

#![forbid(unsafe_code)]

pub mod badge;
pub mod elf;
pub mod files;
pub mod gradle;
pub mod index;
pub mod locate;
pub mod lockfile;
pub mod mcp;
pub mod model;
pub mod plan;
pub mod project;
pub mod pubdev;
pub mod pubspec;
pub mod render;
pub mod report;
pub mod rules;
pub mod scan;
pub mod source;
pub mod verify;
pub mod yaml;

/// Version of the detection rules. Bump when a rule changes so cached
/// analyses are recomputed.
pub const RULES_VERSION: &str = "2026.12.6";

/// Tool version, from Cargo.
pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");

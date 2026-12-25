//! The names, for everything the program says about itself. The program's file name is `name` in Cargo.toml,
//! and the page has its own copy in web/src/name.ts. Sam may choose others: these are the only places to change.

pub const NAME: &str = "White";
pub const PROGRAM: &str = env!("CARGO_PKG_NAME");
/// The language of LANGUAGE.md.
pub const LANGUAGE: &str = "Chalk";

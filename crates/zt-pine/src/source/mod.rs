//! Source text handling before execution: lexing, parsing, preparation, legacy upgrades, repairs, and formatting.

pub(crate) mod format;
pub(crate) mod legacy;
pub(crate) mod lexer;
pub(crate) mod parser;
pub(crate) mod prepare;
pub(crate) mod repair;

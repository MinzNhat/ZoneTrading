//! ZoneTrading's own Pine Script engine for versions 4 to 6, written from the public language
//! manuals and never from third party engine code.
//!
//! A script is compiled once and then run over a series given by the caller; the result is
//! plots, tables and drawings described as data. It never draws, fetches or stores anything.
//!
//! Migration: from `frontend/foundation/src/domain/pine`.

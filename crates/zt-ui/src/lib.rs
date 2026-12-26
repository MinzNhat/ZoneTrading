//! ZoneTrading's design system: tokens (colours, radius, spacing, type) and the Makepad widgets
//! every screen builds on. It knows nothing about markets or accounts.
//!
//! Rules: no shadows or glow, thin flat borders, English and Vietnamese text kept apart.
//!
//! Migration: from `frontend/ui`.

/// Makepad, reached through this crate so every screen uses the one pinned version.
pub use makepad_widgets;

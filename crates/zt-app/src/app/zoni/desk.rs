//! Zoni AI state grouped out of `App`.

use zt_core::drawings::Mutation;

/// The drawing changes of one Zoni `Command::Draw`, saved together when it ends.
pub(in crate::app) struct ZoniDrawBatch {
    pub(in crate::app) place: usize,
    /// The drawing set (symbol) of `place` when the batch began.
    pub(in crate::app) key: String,
    pub(in crate::app) changes: Vec<Mutation>,
}

#[derive(Default)]
pub(in crate::app) struct ZoniDesk {
    pub(in crate::app) assistant: crate::features::assistant::Assistant,
    pub(in crate::app) ai_run: Option<super::AiRun>,
    /// Buffers drawing mutations during a Zoni `Command::Draw` batch so the whole batch
    /// flushes to Core / workspace in ONE single save.
    pub(in crate::app) zoni_draw_batch: Option<ZoniDrawBatch>,
}

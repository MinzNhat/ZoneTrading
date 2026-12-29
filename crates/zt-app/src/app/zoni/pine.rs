use super::*;

impl App {
    /// What the Pine engine says of a script Zoni put in the editor.
    pub(super) fn pine_outcome(source: &str) -> Result<String, String> {
        match studies::Indicator::probe(source) {
            Ok(_) => Ok("In the Pine editor; the app's engine compiles it. The person adds it from there.".into()),
            Err(problem) => Err(format!(
                "In the editor, but the engine stops at line {}: {}. Fix it and call write_pine again.",
                problem.line, problem.message
            )),
        }
    }
}

/// What a script's use of a member the engine does not emulate does ([`Options::unemulated`]). Either way the use is recorded
/// ([`Engine::missing`]): the `missing` Output line (a member's first use; in [`UnemulatedMode::Error`], every use) and the
/// summary's `unemulated` list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UnemulatedMode {
    /// The member answers its stand-in value, or does nothing, and the script runs on
    #[default]
    Report,
    /// The call raises in the script instead
    Error,
}

impl UnemulatedMode {
    /// `report` or `error`
    pub fn parse(name: &str) -> Option<Self> {
        match name.trim() {
            "report" => Some(Self::Report),
            "error" => Some(Self::Error),
            _ => None,
        }
    }
}

//! A teammate of an agent team as a launch names it (F12 R62 and R63).

/// The refusal of a launch that names only a part of a teammate's identity, which a program that
/// launches teammates parses (fixtures/background/teammate-alone-print.json, a-id-only).
const PARTIAL: &str = "Error: --agent-id, --agent-name, and --team-name must be used together";

/// Where a teammate runs, as `--teammate-mode` or the `teammateMode` setting says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Tmux,
    Iterm2,
    #[default]
    InProcess,
}

impl Mode {
    /// The values the option and the setting take, in the order the parser lists them.
    pub const NAMES: [&'static str; 4] = ["auto", "tmux", "iterm2", "in-process"];

    /// The mode of exactly the name `name`.
    pub fn parse(name: &str) -> Option<Mode> {
        let at = Mode::NAMES.iter().position(|other| *other == name)?;
        Some([Mode::Auto, Mode::Tmux, Mode::Iterm2, Mode::InProcess][at])
    }
}

/// Who a teammate launched alone is. No value is checked (a-bad-values).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    pub agent_id: String,
    pub name: String,
    pub team: String,
    /// The colour its messages carry.
    pub colour: Option<String>,
}

impl Identity {
    /// The identity of a launch with agent teams on, from the values of `--agent-id`,
    /// `--agent-name`, `--team-name` and `--agent-color`: an empty value is none, and the first
    /// three are all given or none (a-empty, a-id-only, a-name-team, a-color-only).
    pub fn given(
        agent_id: Option<&str>,
        name: Option<&str>,
        team: Option<&str>,
        colour: Option<&str>,
    ) -> Result<Option<Identity>, &'static str> {
        let given =
            |value: Option<&str>| value.filter(|value| !value.is_empty()).map(str::to_owned);
        match (given(agent_id), given(name), given(team)) {
            (None, None, None) => Ok(None),
            (Some(agent_id), Some(name), Some(team)) => Ok(Some(Identity {
                agent_id,
                name,
                team,
                colour: given(colour),
            })),
            _ => Err(PARTIAL),
        }
    }
}

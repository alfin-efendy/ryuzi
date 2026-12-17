//! Ryuzi's own display, command and client identity.

pub const PRODUCT: &str = "Ryuzi";

// concat! needs the command and version as literals.
macro_rules! command_and_version {
    ($command:literal, $version:expr) => {
        pub const COMMAND: &str = $command;
        pub const VERSION: &str = $version;
        pub const USER_AGENT: &str = concat!($command, "/", $version);
    };
}

command_and_version!("ryuzi", env!("CARGO_PKG_VERSION"));

pub const MCP_CLIENT_NAME: &str = COMMAND;
pub const MCP_CLIENT_TITLE: &str = PRODUCT;

#[cfg(test)]
mod wire_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_agent_uses_the_package_version() {
        assert_eq!(USER_AGENT, format!("ryuzi/{}", env!("CARGO_PKG_VERSION")));
    }
}

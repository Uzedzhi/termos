use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "termos",
    version,
    about = "A mouse-driven Desktop Operating Environment that runs in any terminal or over SSH"
)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
pub enum Commands {
    /// Boot the termos TUI Desktop Environment (default)
    Start {
        /// Initial workspace to open (1-4)
        #[arg(short, long, value_parser = parse_workspace)]
        workspace: Option<usize>,
        /// Ignore saved session and boot to a blank desktop
        #[arg(long, default_value_t = false)]
        fresh: bool,
    },
    /// Initialize ~/.config/termos/config.toml
    Init {
        /// Overwrite existing config file
        #[arg(short, long)]
        force: bool,
    },
    /// Generate a starter .termos.toml workspace recipe in the current directory
    InitProject {
        /// Overwrite existing .termos.toml
        #[arg(short, long)]
        force: bool,
    },
    /// Send a desktop notification toast to a running termos session
    Notify {
        /// Notification title
        title: String,
        /// Notification message body
        body: String,
    },
    /// Push text into the termos OS clipboard history
    Clip {
        /// Text to store in clipboard history
        text: String,
    },
    /// Update termos to the latest GitHub release
    Update {
        /// Skip SHA-256 checksum verification (not recommended)
        #[arg(long, default_value_t = false)]
        skip_verify: bool,
    },
    /// Inspect terminal, SSH, PTY, mouse, and app readiness
    Doctor,
}

fn parse_workspace(s: &str) -> Result<usize, String> {
    match s {
        "1" => Ok(1),
        "2" => Ok(2),
        "3" => Ok(3),
        "4" => Ok(4),
        _ => Err("invalid workspace (expected 1-4)".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_workspace_strictly_accepts_only_digits_1_to_4() {
        for (input, expected) in [("1", 1), ("2", 2), ("3", 3), ("4", 4)] {
            assert_eq!(parse_workspace(input), Ok(expected));
        }
        for bad in ["", "0", "5", "+2", "01", " 1 ", "\x1b[31m1"] {
            let err = parse_workspace(bad).unwrap_err();
            assert!(!err.contains('\x1b'), "error must not echo ANSI: {err}");
        }
    }

    #[test]
    fn cli_parses_update_subcommand() {
        let cli = Cli::try_parse_from(["termos", "update"]).expect("parse update");
        assert!(matches!(cli.command, Some(Commands::Update { skip_verify: false })));
        let cli_skip =
            Cli::try_parse_from(["termos", "update", "--skip-verify"]).expect("parse skip-verify");
        assert!(matches!(
            cli_skip.command,
            Some(Commands::Update { skip_verify: true })
        ));
    }
}

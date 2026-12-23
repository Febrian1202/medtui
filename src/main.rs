use clap::Parser;

/// Compress videos and convert images from the terminal.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {}

fn main() -> anyhow::Result<()> {
    Cli::parse();
    color_eyre::install().expect("no other error hook is installed");
    medtui::run()
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory;

    use super::Cli;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}

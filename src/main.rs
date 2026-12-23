use clap::Parser;

/// Compress videos and convert images from the terminal.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {}

fn main() {
    Cli::parse();
    eprintln!("medtui masih dalam pengembangan. Antarmukanya belum tersedia.");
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

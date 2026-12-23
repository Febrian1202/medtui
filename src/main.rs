use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::{
    Parser, ValueEnum,
    builder::{PathBufValueParser, TypedValueParser},
};

/// Kompres video dan konversi gambar dari terminal.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    /// Kompres tanpa membuka TUI, memakai preset ini.
    #[arg(long, value_enum, value_name = "NAMA", requires = "file")]
    preset: Option<Preset>,

    /// Folder untuk menyimpan hasil [default: folder file asal].
    #[arg(
        long,
        value_name = "FOLDER",
        requires = "preset",
        value_parser = PathBufValueParser::new().try_map(existing_folder)
    )]
    output_dir: Option<PathBuf>,

    /// Video yang dikompres. Tulis `--` sebelum nama yang diawali `-`.
    #[arg(requires = "preset")]
    file: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum Preset {
    /// MP4 H.264, maksimal 1080p, cepat.
    #[value(name = "fast-1080p")]
    Fast1080p,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    color_eyre::install().expect("no other error hook is installed");

    let result = match (cli.preset, cli.file) {
        (Some(Preset::Fast1080p), Some(file)) => {
            medtui::headless::compress(&file, cli.output_dir.as_deref())
        }
        _ => medtui::run(),
    };
    match result {
        Ok(code) => code,
        Err(error) => {
            // Unlike `eprintln!`, this doesn't panic if the terminal is gone.
            let _ = writeln!(io::stderr(), "Gagal: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn existing_folder(path: PathBuf) -> Result<PathBuf, &'static str> {
    if path.is_dir() {
        Ok(path)
    } else {
        Err("folder tidak ditemukan")
    }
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

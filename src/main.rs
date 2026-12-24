use std::{
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};

use clap::{
    CommandFactory, Parser, ValueEnum,
    builder::{PathBufValueParser, TypedValueParser},
    error::ErrorKind,
};

/// Kompres video dan konversi gambar dari terminal.
#[derive(Debug, Parser)]
#[command(version)]
struct Cli {
    /// Kompres tanpa membuka TUI, memakai preset ini.
    #[arg(long, value_enum, value_name = "NAMA", requires = "paths")]
    preset: Option<Preset>,

    /// Folder untuk menyimpan hasil [default: folder file asal].
    #[arg(
        long,
        value_name = "FOLDER",
        requires = "preset",
        value_parser = PathBufValueParser::new().try_map(existing_folder)
    )]
    output_dir: Option<PathBuf>,

    /// Folder yang dibuka, atau file yang dimuat. Dengan --preset, satu video
    /// yang dikompres. Tulis `--` sebelum nama yang diawali `-`.
    #[arg(value_name = "PATH")]
    paths: Vec<PathBuf>,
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

    let result = match (cli.preset, cli.paths.as_slice()) {
        (Some(Preset::Fast1080p), [file]) => {
            medtui::headless::compress(file, cli.output_dir.as_deref())
        }
        // Clap already refuses a preset without any path.
        (Some(Preset::Fast1080p), _) => Cli::command()
            .error(
                ErrorKind::TooManyValues,
                "baru bisa satu video per perintah",
            )
            .exit(),
        (None, paths) => medtui::run(paths),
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
    use super::*;

    #[test]
    fn cli_definition_is_valid() {
        Cli::command().debug_assert();
    }
}

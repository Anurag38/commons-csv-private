use clap::{Parser, Subcommand};
use csvlib::error::CsvError;
use csvlib::format::CsvFormat;

#[derive(Parser)]
#[command(name = "csvtool", about = "CSV processing tool")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse CSV from stdin, write JSON to stdout.
    Parse {
        /// Predefined format name (default, rfc4180, excel, tdf, mysql, oracle,
        /// postgresql-csv, postgresql-text, mongodb-csv, mongodb-tsv,
        /// informix-unload, informix-unload-csv)
        #[arg(long, default_value = "default")]
        format: String,
    },
    /// Print CSV to stdout from JSON on stdin.
    Print {
        /// Predefined format name.
        #[arg(long, default_value = "default")]
        format: String,
    },
}

fn main() {
    let cli = Cli::parse();
    if let Err(e) = run(cli) {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<(), CsvError> {
    match cli.command {
        Commands::Parse { format } => {
            let fmt = CsvFormat::from_name(&format)?;
            run_parse(fmt)
        }
        Commands::Print { format } => {
            let fmt = CsvFormat::from_name(&format)?;
            run_print(fmt)
        }
    }
}

fn run_parse(_fmt: CsvFormat) -> Result<(), CsvError> {
    // TODO: implement when parser module is complete.
    // Reads CSV from stdin, writes JSON to stdout.
    eprintln!("parse subcommand: not yet implemented (pending parser task)");
    std::process::exit(1);
}

fn run_print(_fmt: CsvFormat) -> Result<(), CsvError> {
    // TODO: implement when printer module is complete.
    // Reads JSON from stdin, writes CSV to stdout.
    eprintln!("print subcommand: not yet implemented (pending printer task)");
    std::process::exit(1);
}

mod policy;
mod tree;

use std::io::{self, Write};
use std::path::PathBuf;

use clap::{Parser, Subcommand};

use tree::Tree;

#[derive(Parser)]
#[command(version, about = "Resolve agent skills for changed repository paths")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Check every AGENTOWNERS file under a directory and list `set noparent` files
    Validate {
        /// Directory holding the base-branch tree
        #[arg(long)]
        root: PathBuf,
    },
    /// Read changed paths as JSON on stdin and print routing as JSON
    Resolve {
        /// Directory holding the base-branch tree
        #[arg(long)]
        root: PathBuf,
    },
}

fn write_out(write: impl FnOnce(&mut io::StdoutLock) -> io::Result<()>) -> Result<(), String> {
    let stdout = io::stdout();
    let mut out = stdout.lock();
    write(&mut out).map_err(|e| format!("failed to write result: {e}"))
}

fn run() -> Result<(), String> {
    match Cli::parse().command {
        Command::Validate { root } => {
            let noparent = Tree::open(&root)?.validate()?;
            write_out(|out| {
                for file in &noparent {
                    writeln!(out, "noparent: {file}")?;
                }
                Ok(())
            })
        }
        Command::Resolve { root } => {
            let mut tree = Tree::open(&root)?;
            let stdin = io::stdin();
            let paths: Vec<String> = serde_json::from_reader(stdin.lock())
                .map_err(|e| format!("invalid changed-paths JSON on stdin: {e}"))?;
            let resolution = tree.resolve(paths)?;
            write_out(|out| {
                serde_json::to_writer(&mut *out, &resolution)?;
                writeln!(out)
            })
        }
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

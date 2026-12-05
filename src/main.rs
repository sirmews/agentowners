#[cfg(feature = "hooks")]
mod hooks;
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
    /// Run as an agent's pre-tool hook: give it the skills routed to the file it will edit
    #[cfg(feature = "hooks")]
    Hook {
        /// The agent running the hook
        #[arg(value_enum)]
        agent: hooks::Agent,
    },
    /// Add the hook to an agent's project config, or remove it
    #[cfg(feature = "hooks")]
    Init {
        /// The agent to configure
        #[arg(long, value_enum)]
        agent: hooks::Agent,
        /// Project directory
        #[arg(long, default_value = ".")]
        root: PathBuf,
        /// Remove the hook instead of adding it
        #[arg(long)]
        uninstall: bool,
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
        #[cfg(feature = "hooks")]
        Command::Hook { agent } => hooks::hook(agent),
        #[cfg(feature = "hooks")]
        Command::Init {
            agent,
            root,
            uninstall,
        } => {
            let message = hooks::init(agent, &root, uninstall)?;
            write_out(|out| writeln!(out, "{message}"))
        }
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

mod actions;
mod cli;

use anyhow::Result;
use clap::Parser;
use cli::{Action, Cli};

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Action::Init {} => actions::init(),
        Action::HashObject { out } => actions::hash_object(&out),
        Action::CatFile { sha } => actions::cat_file(&sha),
    }
}

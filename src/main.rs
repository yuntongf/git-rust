mod actions;
mod cli;
mod glob;
mod object;

use anyhow::Result;
use clap::Parser;
use cli::{Action, Cli};

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Action::Init {} => actions::init(),
        Action::HashObject { out } => actions::hash_object(&out),
        Action::CatFile { sha } => actions::cat_file(&sha),
        Action::LsTree { name_only, sha } => actions::ls_tree(&sha, name_only),
        Action::WriteTree {} => actions::write_tree(),
        Action::Add { files } => actions::add(files),
    }
}

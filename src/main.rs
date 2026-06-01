mod actions;
mod blob;
mod cli;
mod commit;
mod glob;
mod pack;
mod tree;
mod utils;

use anyhow::Result;
use clap::Parser;
use cli::{Action, Cli};

fn main() -> Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Action::Init {} => actions::init(),
        Action::HashObject { out } => blob::hash_object(&out),
        Action::CatFile { sha } => actions::cat_file(&sha),
        Action::LsTree { name_only, sha } => actions::ls_tree(&sha, name_only),
        Action::WriteTree {} => actions::write_tree(),
        Action::Add { files } => actions::add(files),
        Action::CommitTree {
            tree_sha,
            parent_sha,
            message,
        } => actions::commit_tree(&tree_sha, &parent_sha, &message),
        Action::Clone { git_url, dir } => actions::clone(&git_url, &dir),
    }
}

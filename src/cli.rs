use clap::{Parser, Subcommand};

use std::path::PathBuf;

#[derive(Parser)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Action,
}

#[derive(Subcommand)]
pub enum Action {
    Init {},
    HashObject {
        #[arg(short = 'w')]
        out: PathBuf,
    },
    CatFile {
        #[arg(short = 'p')]
        sha: String,
    },
    Add {
        #[arg(long, num_args=1..)]
        files: Vec<String>,
    },
    LsTree {
        #[arg(long = "name-only")]
        name_only: bool,
        sha: String,
    },
    WriteTree {},
    CommitTree {
        tree_sha: String,

        #[arg(short = 'p')]
        parent_sha: String,

        #[arg(short = 'm')]
        message: String,
    },
    Clone {
        git_url: String,
        dir: String,
    },
}

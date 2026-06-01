use crate::blob::{build_blob, parse_content_from_blob};
use crate::commit::{build_commit_buff, root_tree_of_commit};
use crate::glob;
use crate::pack;
use crate::tree;
use crate::utils::{
    compress_and_write_object_to_sha, read_and_decompress_object_from_sha, sha_encode,
};
use anyhow::{Result, anyhow};
use std::fs;
use std::io::prelude::*;
use std::path::PathBuf;

pub const OBJECT_BASE_DIR: &str = ".git/objects";

pub fn init() -> Result<()> {
    fs::create_dir(".git").unwrap();
    fs::create_dir(OBJECT_BASE_DIR).unwrap();
    fs::create_dir(".git/refs").unwrap();
    fs::write(".git/HEAD", "ref: refs/heads/main\n").unwrap();
    println!("Initialized git directory");
    Ok(())
}

pub fn cat_file(sha: &str) -> Result<()> {
    let data = read_and_decompress_object_from_sha(sha)?;

    if data.starts_with("blob".as_bytes()) {
        let content = parse_content_from_blob(&data)?;
        std::io::stdout().write_all(content)?;
    } else {
        return Err(anyhow!("File does not start with blob"));
    }

    Ok(())
}

pub fn ls_tree(sha: &str, name_only: bool) -> Result<()> {
    let data = read_and_decompress_object_from_sha(sha)?;
    if !data.starts_with("tree".as_bytes()) {
        return Err(anyhow!("object does not start with tree"));
    }
    let entries = tree::parse_entries_from_tree(&data)?;
    for entry in entries.iter() {
        println!("{}", &String::from_utf8_lossy(entry.name).to_string());
    }
    Ok(())
}

pub fn write_tree() -> Result<()> {
    let cwd = std::env::current_dir()?;
    let (sha, _) = tree::write_tree(&cwd)?;
    let sha_str = hex::encode(&sha);
    println!("{}", &sha_str);
    Ok(())
}

pub fn add(files: Vec<String>) -> Result<()> {
    let mut all_paths: Vec<PathBuf> = vec![];
    if files
        .get(0)
        .ok_or(anyhow!("Need to have at least one argument to git add"))?
        == "."
    {
        let cwd = std::env::current_dir()?;
        let glob_res = glob::glob(&cwd)?;
        all_paths.extend_from_slice(&glob_res);
    } else {
        for path in files {
            let path = PathBuf::from(path);
            let glob_res = glob::glob(&path)?;
            all_paths.extend_from_slice(&glob_res);
        }
    }
    for path in all_paths {
        let content: Vec<u8> = fs::read(&path)?;

        let buff = build_blob(&content)?;

        let sha = sha_encode(&buff);
        let sha_str: String = hex::encode(&sha);

        compress_and_write_object_to_sha(&sha_str, &buff)?;
    }
    Ok(())
}

pub fn commit_tree(tree_sha: &str, parent_sha: &str, message: &str) -> Result<()> {
    let buff = build_commit_buff(tree_sha, parent_sha, message)?;
    let sha = sha_encode(&buff);
    let sha_str = hex::encode(&sha);
    println!("{}", &sha_str);
    compress_and_write_object_to_sha(&sha_str, &buff)
}

pub fn clone(git_url: &str, dir: &str) -> Result<()> {
    let mut url = String::from(git_url);
    if url.ends_with('/') {
        url.pop();
    }

    let shas = pack::discover_refs(&url)?;
    // The first advertised ref is HEAD — keep its commit SHA before `shas` is consumed.
    let head_sha = shas.get(0).ok_or(anyhow!("no refs discovered"))?.clone();
    let pack_raw = pack::negotiate_pack_file(&url, shas)?;
    let pack_objs = pack::parse_pack_raw(&pack_raw)?;

    if !std::fs::exists(String::from(dir))? {
        std::fs::create_dir_all(dir)?;
    }
    std::env::set_current_dir(dir)?;
    init()?;
    for (sha_str, (_, raw)) in pack_objs.iter() {
        compress_and_write_object_to_sha(sha_str, raw)?;
    }
    // The root tree to check out comes from the fetched commit, not from
    // write_tree() (which would hash the still-empty working directory).
    let tree_sha_str = root_tree_of_commit(&head_sha, &pack_objs)?;

    let mut path = PathBuf::from(".");
    tree::clone_blob_contents(&tree_sha_str, &pack_objs, &mut path)?;

    Ok(())
}

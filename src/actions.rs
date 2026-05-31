use crate::glob;
use crate::object::{self, *};
use anyhow::{Result, anyhow};
use std::fs;
use std::io::prelude::*;
use std::path::{Path, PathBuf};

pub fn init() -> Result<()> {
    fs::create_dir(".git").unwrap();
    fs::create_dir(object::OBJECT_BASE_DIR).unwrap();
    fs::create_dir(".git/refs").unwrap();
    fs::write(".git/HEAD", "ref: refs/heads/main\n").unwrap();
    println!("Initialized git directory");
    Ok(())
}

pub fn hash_object(file: &Path) -> Result<()> {
    let content: Vec<u8> = fs::read(file)?;

    let buff = object::build_blob(&content)?;

    let sha = sha_encode(&buff);
    let sha_str: String = hex::encode(&sha);

    write_object_to_sha(&sha_str, &buff)?;

    println!("{}", sha_str);
    Ok(())
}

pub fn cat_file(sha: &str) -> Result<()> {
    let data = read_object_from_sha(sha)?;

    if data.starts_with("blob".as_bytes()) {
        let start = data.iter().position(|&b| b == b' ').unwrap() + 1;
        let end = data.iter().position(|&b| b == 0).unwrap();
        let len_str = std::str::from_utf8(&data[start..end])?;
        let content_len: usize = len_str.parse()?;
        if content_len != data.len() - end - 1 {
            return Err(anyhow!(
                "Content len {} does not match number of bytes left in the file {}",
                content_len,
                data.len() - end - 1
            ));
        }
        std::io::stdout().write_all(&data[end + 1..])?;
    } else {
        return Err(anyhow!("File does not start with blob"));
    }

    Ok(())
}

pub fn ls_tree(sha: &str, name_only: bool) -> Result<()> {
    let data = read_object_from_sha(sha)?;
    if !data.starts_with("tree".as_bytes()) {
        return Err(anyhow!("object does not start with tree"));
    }
    // parse header
    let space_idx = data
        .iter()
        .position(|&ch| {
            return ch == b' ';
        })
        .ok_or(anyhow!("No space found in header"))?;
    let null_idx = data
        .iter()
        .position(|&ch| {
            return ch == 0;
        })
        .ok_or(anyhow!("No null found in header"))?;
    let size_str = String::from_utf8_lossy(&data[space_idx + 1..null_idx]).to_string();
    let size = usize::from_str_radix(&size_str, 10)?;
    if size != data.len() - null_idx - 1 {
        return Err(anyhow!("Size does not match data size"));
    }
    let entries = parse_tree_entries(&data[null_idx + 1..])?;
    for entry in entries.iter() {
        println!("{}", &String::from_utf8_lossy(entry.name).to_string());
    }
    Ok(())
}

#[allow(dead_code)]
fn print_hex_byte_array(bytes: &[u8]) {
    for byte in bytes.iter() {
        print!("{:02x}", byte);
    }
    println!("");
}

pub fn write_tree() -> Result<()> {
    let cwd = std::env::current_dir()?;
    let (sha, _) = object::write_tree(&cwd)?;
    println!("{}", hex::encode(&sha));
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

        let buff = object::build_blob(&content)?;

        let sha = sha_encode(&buff);
        let sha_str: String = hex::encode(&sha);

        write_object_to_sha(&sha_str, &buff)?;
    }
    Ok(())
}

pub fn commit_tree(tree_sha: &str, parent_sha: &str, message: &str) -> Result<()> {
    let buff = object::build_commit_buff(tree_sha, parent_sha, message)?;
    let sha = sha_encode(&buff);
    let sha_str = hex::encode(&sha);
    println!("{}", &sha_str);
    write_object_to_sha(&sha_str, &buff)
}

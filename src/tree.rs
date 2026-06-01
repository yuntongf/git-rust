use anyhow::{Result, anyhow};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use crate::blob::{build_blob, parse_content_from_blob};
use crate::commit::EntryType;
use crate::utils::{compress_and_write_object_to_sha, sha_encode, write_content_to_path};

#[derive(Debug)]
pub struct TreeEntry<'a> {
    pub mode: &'a [u8],
    pub name: &'a [u8],
    pub sha: [u8; 20],
}

pub fn parse_entries_from_tree<'a>(data: &'a [u8]) -> Result<Vec<TreeEntry<'a>>> {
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
    parse_tree_entries(&data[null_idx + 1..])
}

pub fn clone_blob_contents(
    tree_sha_str: &str,
    pack_objs: &HashMap<String, (u8, Vec<u8>)>,
    prefix: &Path,
) -> Result<()> {
    let (obj_type, obj_raw) = pack_objs
        .get(tree_sha_str)
        .ok_or(anyhow!("Cannot find object in pack_objs"))?;

    if *obj_type != 2 {
        return Err(anyhow!("Should be tree object but is not"));
    }

    let entries = parse_entries_from_tree(&obj_raw)?;
    for entry in entries {
        let sha_str = hex::encode(&entry.sha);
        let sub_path = String::from_utf8_lossy(entry.name);
        let new_path = prefix.join(&*sub_path);
        if entry.mode == "40000".as_bytes() {
            // tree
            let new_path = prefix.join(&*sub_path);
            clone_blob_contents(&sha_str, pack_objs, &new_path)?;
        } else if entry.mode == "100644".as_bytes() {
            // blob
            let (_, blob_data) = pack_objs
                .get(&sha_str)
                .ok_or(anyhow!("Cannot find blob from pack_objs"))?;
            let content = parse_content_from_blob(blob_data)?;
            write_content_to_path(&new_path, &content)?;
        }
    }
    Ok(())
}

pub fn parse_tree_entries<'a>(bytes: &'a [u8]) -> Result<Vec<TreeEntry<'a>>> {
    let mut entries = Vec::new();
    let mut data = &bytes[..];
    while data.len() > 0 {
        // read mode
        let sp = data
            .iter()
            .position(|ch| {
                return *ch == b' ';
            })
            .ok_or(anyhow!("No space found"))?;
        let nul = data
            .iter()
            .position(|ch| {
                return *ch == 0;
            })
            .ok_or(anyhow!("No null byte found"))?;

        let mode = &data[..sp];
        let name = &data[sp + 1..nul];

        let sha_start = nul + 1;
        let sha_end = sha_start + 20;
        let sha: [u8; 20] = data
            .get(sha_start..sha_end)
            .ok_or(anyhow!("Does not read enough sha"))?
            .try_into()
            .unwrap();
        entries.push(TreeEntry { mode, name, sha });
        data = &data[sha_end..];
    }
    Ok(entries)
}

fn build_tree_buff(entries: BTreeMap<String, (String, [u8; 20])>) -> Result<Vec<u8>> {
    let mut body: Vec<u8> = vec![];
    for (name, (mode, sha)) in entries.iter() {
        body.extend_from_slice(mode.as_bytes());
        body.push(b' ');
        body.extend_from_slice(name.as_bytes());
        body.push(0);
        body.extend_from_slice(sha);
    }
    let mut buff = Vec::from("tree ".to_string().as_bytes());
    let size_str = body.len().to_string();
    buff.extend_from_slice(size_str.as_bytes());
    buff.push(0);
    buff.extend(body);

    Ok(buff)
}

pub fn write_tree(path: &Path) -> Result<([u8; 20], EntryType)> {
    // base case: object
    if path.is_file() {
        let data: Vec<u8> = fs::read(path)?;

        let buff = build_blob(&data)?;

        let sha = sha_encode(&buff);
        let sha_str: String = hex::encode(&sha);

        compress_and_write_object_to_sha(&sha_str, &buff)?;

        return Ok((sha, EntryType::Blob));
    }
    let mut entries = BTreeMap::new();
    for sub_path in fs::read_dir(path)? {
        let sub_path = sub_path?.path();
        let name: &str = sub_path
            // .to_str()
            // .ok_or(anyhow!("Cannot convert subpath to &str"))?;
            .file_name()
            .ok_or(anyhow!("cannot get filename from subpath"))?
            .to_str()
            .ok_or(anyhow!("Cannot convert filename to string"))?;
        if name.starts_with(".git") {
            continue;
        }

        let (sha, entry_type) = write_tree(&sub_path)?;
        let entry = match entry_type {
            EntryType::Blob => (String::from("100644"), sha),
            EntryType::Tree => (String::from("40000"), sha),
        };
        entries.insert(String::from(name), entry);
    }
    let buff = build_tree_buff(entries)?;
    let sha = sha_encode(&buff);
    let sha_str = hex::encode(sha);

    compress_and_write_object_to_sha(&sha_str, &buff)?;

    Ok((sha, EntryType::Tree))
}

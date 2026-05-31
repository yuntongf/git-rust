use anyhow::{Ok, Result, anyhow};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};
use std::collections::BTreeMap;
use std::fs;
use std::io::prelude::*;
use std::path::Path;

pub const OBJECT_BASE_DIR: &str = ".git/objects";

pub enum EntryType {
    Blob,
    Tree,
}

pub fn sha_encode(data: &[u8]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    hasher.update(&data);
    hasher.finalize().into()
}

fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>> {
    let mut decoder = ZlibDecoder::new(data);
    let mut data: Vec<u8> = Vec::new();
    decoder.read_to_end(&mut data)?;
    Ok(data)
}

fn zlib_compress(data: &[u8]) -> Result<Vec<u8>> {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
    e.write_all(&data)?;
    Ok(e.finish()?)
}

pub fn read_object_from_sha(sha_str: &str) -> Result<Vec<u8>> {
    let base_dir = String::from(OBJECT_BASE_DIR);
    let path = base_dir + "/" + &sha_str[..2] + "/" + &sha_str[2..];

    let data: Vec<u8> = fs::read(path)?;

    Ok(zlib_decompress(&data)?)
}

pub fn write_object_to_sha(sha_str: &str, data: &[u8]) -> Result<()> {
    let compressed = zlib_compress(&data)?;

    // create object file
    let base_dir = String::from(OBJECT_BASE_DIR);
    let target_dir: String = base_dir + "/" + &sha_str[..2];

    fs::create_dir_all(&target_dir)?;
    fs::write(target_dir + "/" + &sha_str[2..], &compressed)?;
    Ok(())
}

#[derive(Debug)]
pub struct TreeEntry<'a> {
    mode: &'a [u8],
    pub name: &'a [u8],
    sha: [u8; 20],
}

pub fn build_blob(data: &[u8]) -> Result<Vec<u8>> {
    let mut buff: Vec<u8> = Vec::with_capacity(data.len());
    // hash blob object
    buff.extend_from_slice("blob".as_bytes());
    buff.push(b' ');
    buff.extend_from_slice(data.len().to_string().as_bytes());
    buff.push(0);
    buff.extend(data);
    Ok(buff)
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

        write_object_to_sha(&sha_str, &buff)?;

        return Ok((sha, EntryType::Blob));
    }
    let mut entries = BTreeMap::new();
    for sub_path in fs::read_dir(path)? {
        let sub_path = sub_path?.path();
        let name: &str = sub_path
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

    write_object_to_sha(&sha_str, &buff)?;

    Ok((sha, EntryType::Tree))
}

pub fn build_commit_buff(tree_sha: &str, parent_sha: &str, message: &str) -> Result<Vec<u8>> {
    let mut body = String::new();
    body = body + "tree " + tree_sha + "\n";
    body = body + "parent " + parent_sha + "\n";
    body = body + "author John Doe <john@example.com> 1234567890 +0000\n";
    body = body + "committer John Doe <john@example.com> 1234567890 +0000\n";
    body += "\n";
    body = body + message + "\n";

    let mut buff = vec![];
    buff.extend_from_slice("commit ".as_bytes());
    let len_str = body.len().to_string();
    buff.extend_from_slice(len_str.as_bytes());
    buff.push(0);
    buff.extend_from_slice(body.as_bytes());

    Ok(buff)
}

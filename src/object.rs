use anyhow::{Result, anyhow};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};
use std::fs;
use std::io::prelude::*;
use std::ptr::null;

const OBJECT_BASE_DIR: &str = ".git/objects";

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
    pub mode: &'a [u8],
    pub name: &'a [u8],
    pub sha: [u8; 20],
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

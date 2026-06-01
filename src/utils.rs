use anyhow::{Result, anyhow};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};
use std::fs;
use std::io::prelude::*;
use std::path::Path;

use crate::actions::OBJECT_BASE_DIR;

#[allow(dead_code)]
fn print_hex_byte_array(bytes: &[u8]) {
    for byte in bytes.iter() {
        print!("{:02x}", byte);
    }
    println!("");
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

pub fn read_and_decompress_object_from_sha(sha_str: &str) -> Result<Vec<u8>> {
    let base_dir = String::from(OBJECT_BASE_DIR);
    let path = base_dir + "/" + &sha_str[..2] + "/" + &sha_str[2..];

    let data: Vec<u8> = fs::read(path)?;

    zlib_decompress(&data)
}

pub fn write_content_to_path(path: &Path, content: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent() {
        if !fs::exists(parent)? {
            fs::create_dir_all(parent)?;
        }
    }

    fs::write(path, content)?;
    Ok(())
}

pub fn compress_and_write_object_to_sha(sha_str: &str, data: &[u8]) -> Result<()> {
    let compressed = zlib_compress(&data)?;

    // create object file
    let base_dir = String::from(OBJECT_BASE_DIR);
    let target_dir: String = base_dir + "/" + &sha_str[..2];

    fs::create_dir_all(&target_dir)?;
    fs::write(target_dir + "/" + &sha_str[2..], &compressed)?;
    Ok(())
}

pub fn msb(byte: u8) -> bool {
    return (byte >> 7) == 1;
}

pub(crate) fn read_n_bytes(pos: &mut &[u8], n: usize) -> Result<Vec<u8>> {
    if pos.len() < n {
        return Err(anyhow!("not enough bytes left"));
    }
    let res = pos[..n].to_vec();
    *pos = &pos[n..];
    Ok(res)
}

pub fn peek_byte(pos: &mut &[u8]) -> Result<u8> {
    if pos.len() == 0 {
        return Err(anyhow!("No bytes to peek"));
    }
    Ok(pos[0])
}

pub fn read_byte(pos: &mut &[u8]) -> Result<u8> {
    Ok(read_n_bytes(pos, 1)?[0])
}

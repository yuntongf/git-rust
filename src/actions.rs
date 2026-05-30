use anyhow::{Result, anyhow};
use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use sha1::{Digest, Sha1};
use std::fs;
use std::io::prelude::*;
use std::path::Path;

const OBJECT_BASE_DIR: &str = ".git/objects";

pub fn init() -> Result<()> {
    fs::create_dir(".git").unwrap();
    fs::create_dir(".git/objects").unwrap();
    fs::create_dir(".git/refs").unwrap();
    fs::write(".git/HEAD", "ref: refs/heads/main\n").unwrap();
    println!("Initialized git directory");
    Ok(())
}

fn sha_encode(data: &[u8]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    hasher.update(&data);
    hasher.finalize().into()
}

fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>> {
    let mut decoder = ZlibDecoder::new(data);
    let mut decompressed: Vec<u8> = Vec::new();
    decoder.read_to_end(&mut decompressed)?;
    Ok(decompressed)
}

fn zlib_compress(data: &[u8]) -> Result<Vec<u8>> {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::default());
    e.write_all(&data)?;
    Ok(e.finish()?)
}

pub fn hash_object(file: &Path) -> Result<()> {
    let content: Vec<u8> = fs::read(file)?;

    let mut buff: Vec<u8> = Vec::with_capacity(content.len());
    // hash blob object
    buff.extend_from_slice("blob".as_bytes());
    buff.push(b' ');
    buff.extend_from_slice(content.len().to_string().as_bytes());
    buff.push(0);
    buff.extend(&content);

    let sha = sha_encode(&buff);
    let sha_str: String = hex::encode(&sha);

    let compressed = zlib_compress(&buff)?;

    // create object file
    let base_dir = String::from(OBJECT_BASE_DIR);
    let target_dir: String = base_dir + "/" + &sha_str[..2];

    fs::create_dir_all(&target_dir)?;
    fs::write(target_dir + "/" + &sha_str[2..], &compressed)?;

    println!("{}", sha_str);
    Ok(())
}

pub fn cat_file(sha: &String) -> Result<()> {
    let base_dir = String::from(OBJECT_BASE_DIR);
    let path = base_dir + "/" + &sha[..2] + "/" + &sha[2..];

    let data: Vec<u8> = fs::read(path)?;

    let decompressed = zlib_decompress(&data)?;

    if decompressed.starts_with("blob".as_bytes()) {
        let start = decompressed.iter().position(|&b| b == b' ').unwrap() + 1;
        let end = decompressed.iter().position(|&b| b == 0).unwrap();
        let len_str = std::str::from_utf8(&decompressed[start..end])?;
        let content_len: usize = len_str.parse()?;
        if content_len != decompressed.len() - end - 1 {
            return Err(anyhow!(
                "Content len {} does not match number of bytes left in the file {}",
                content_len,
                decompressed.len() - end - 1
            ));
        }
        std::io::stdout().write_all(&decompressed[end + 1..])?;
    } else {
        return Err(anyhow!("File does not start with blob"));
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

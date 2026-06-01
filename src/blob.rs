use anyhow::{Result, anyhow};
use std::fs;
use std::path::Path;

use crate::utils::{compress_and_write_object_to_sha, sha_encode};

pub fn hash_object(file: &Path) -> Result<()> {
    let content: Vec<u8> = fs::read(file)?;

    let buff = build_blob(&content)?;

    let sha = sha_encode(&buff);
    let sha_str: String = hex::encode(&sha);

    compress_and_write_object_to_sha(&sha_str, &buff)?;

    println!("{}", sha_str);
    Ok(())
}

pub fn parse_content_from_blob<'a>(data: &'a [u8]) -> Result<&'a [u8]> {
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
    Ok(&data[end + 1..])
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

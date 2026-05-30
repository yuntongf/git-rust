use anyhow::{Result, anyhow};
use sha1::{Digest, Sha1};
use std::fs;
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

pub fn hash_object(file: &Path) -> Result<()> {
    let content: Vec<u8> = fs::read(file)?;

    let mut buff: Vec<u8> = Vec::with_capacity(content.len());
    // hash blob object
    buff.extend_from_slice("blob".as_bytes());
    buff.push(b' ');
    buff.extend_from_slice(content.len().to_string().as_bytes());
    buff.push(0);
    buff.extend(&content);

    // sha
    let sha_buff = Vec::new();
    let mut hasher = Sha1::new();
    hasher.update(&sha_buff);
    let sha: [u8; 20] = hasher.finalize().into();
    let sha_str: String = hex::encode(&sha);

    // create object file
    let base_dir = String::from(OBJECT_BASE_DIR);
    let target_dir: String = base_dir + "/" + &sha_str[..2];

    fs::create_dir_all(&target_dir)?;
    fs::write(target_dir + "/" + &sha_str[2..], &buff)?;

    println!("{}", sha_str);
    Ok(())
}

pub fn cat_file(sha: &String) -> Result<()> {
    let base_dir = String::from(OBJECT_BASE_DIR);
    let path = base_dir + "/" + &sha[..2] + "/" + &sha[2..];

    let data: Vec<u8> = fs::read(path)?;

    if data.starts_with("blob".as_bytes()) {
        let start = data.iter().position(|&b| b == b' ').unwrap() + 1;
        let end = data.iter().position(|&b| b == 0).unwrap();
        let bytes: String = String::from_utf8_lossy(&data[start..end])
            .try_into()
            .unwrap();
        let content_len = u64::from_str_radix(&bytes, 10).unwrap();
        if content_len as usize != data.len() - end - 1 {
            return Err(anyhow!(
                "Content len {} does not match number of bytes left in the file {}",
                content_len,
                data.len() - end - 1
            ));
        }
        use std::io::Write;
        std::io::stdout().write_all(&data[end + 1..])?;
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

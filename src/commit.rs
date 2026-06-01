use anyhow::{Result, anyhow};
use std::collections::HashMap;

pub enum EntryType {
    Blob,
    Tree,
}

/// Extract the root tree SHA from a commit object stored in the pack.
pub fn root_tree_of_commit(
    commit_sha: &str,
    pack_objs: &HashMap<String, (u8, Vec<u8>)>,
) -> Result<String> {
    let (obj_type, obj_raw) = pack_objs
        .get(commit_sha)
        .ok_or(anyhow!("HEAD commit {} not found in pack", commit_sha))?;
    if *obj_type != 1 {
        return Err(anyhow!("expected commit object, got type {}", obj_type));
    }
    // skip the "commit <size>\0" header, then read the first line: "tree <40-hex>\n"
    let null_idx = obj_raw
        .iter()
        .position(|&b| b == 0)
        .ok_or(anyhow!("commit object has no header null byte"))?;
    let content = &obj_raw[null_idx + 1..];
    let line_end = content
        .iter()
        .position(|&b| b == b'\n')
        .ok_or(anyhow!("commit object has no newline"))?;
    let first_line = std::str::from_utf8(&content[..line_end])?;
    let tree_sha = first_line
        .strip_prefix("tree ")
        .ok_or(anyhow!("commit does not start with a tree line"))?;
    Ok(tree_sha.to_string())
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

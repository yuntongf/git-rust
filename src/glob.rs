use anyhow::Result;
use std::path::{Path, PathBuf};

pub fn glob(path: &Path) -> Result<Vec<PathBuf>> {
    let mut vec: Vec<PathBuf> = vec![];
    if path.is_file() {
        vec.push(PathBuf::from(path));
        return Ok(vec);
    }
    for sub_dir in std::fs::read_dir(path)? {
        let sub_dir = sub_dir?.path();
        let sub_glob = glob(&sub_dir)?;
        vec.extend_from_slice(&sub_glob);
    }
    Ok(vec)
}

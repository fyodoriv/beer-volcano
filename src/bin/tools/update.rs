use anyhow::{Context, Result, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File},
    os::unix::fs::PermissionsExt,
    path::{Component, Path},
};
use zip::ZipArchive;

// The shell has already verified the GitHub release asset and workflow attestation.
pub fn verify(work: &Path, asset: &str, target: &Path, sha: &str) -> Result<()> {
    ensure!(
        Path::new(asset).file_name().is_some_and(|n| n == asset),
        "invalid asset"
    );
    let source = work.join(asset);
    let digest = format!("{:x}  {asset}", Sha256::digest(fs::read(&source)?));
    ensure!(
        fs::read_to_string(work.join("SHA256SUMS"))?
            .lines()
            .any(|line| line == digest),
        "release checksum mismatch"
    );
    let mut archive = ZipArchive::new(File::open(source)?)?;
    ensure!(archive.comment() == sha.as_bytes(), "commit mismatch");
    let parent = target.parent().context("output folder")?;
    fs::create_dir_all(parent)?;
    let stage = tempfile::tempdir_in(parent)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let path = entry.enclosed_name().context("unsafe archive path")?;
        ensure!(
            path.components().all(|p| matches!(p, Component::Normal(_))) && !entry.is_symlink(),
            "unexpected archive entry"
        );
        let dest = stage.path().join(path);
        if entry.is_dir() {
            fs::create_dir_all(dest)?;
            continue;
        }
        fs::create_dir_all(dest.parent().context("parent")?)?;
        let mut file = File::create_new(&dest)?;
        std::io::copy(&mut entry, &mut file)?;
        if entry.unix_mode().unwrap_or_default() & 0o111 != 0 {
            file.set_permissions(fs::Permissions::from_mode(0o700))?;
        }
    }
    ensure!(
        !target.try_exists()? && !target.is_symlink(),
        "destination exists"
    );
    fs::rename(stage.path(), target)?;
    Ok(())
}

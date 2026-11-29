use std::fs::{File, OpenOptions};
use std::io;
use std::path::Path;
use std::sync::Arc;

use crate::error::Result;

#[derive(Clone)]
pub struct Storage {
    file: Arc<File>,
}

impl Storage {
    pub fn open(path: &Path, size: Option<u64>, fresh: bool) -> Result<Self> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(fresh)
            .open(path)?;
        if let Some(size) = size
            && file.metadata()?.len() != size
        {
            file.set_len(size)?;
        }
        Ok(Self {
            file: Arc::new(file),
        })
    }

    pub async fn write_at(&self, offset: u64, buf: Vec<u8>) -> Result<()> {
        let file = self.file.clone();
        tokio::task::spawn_blocking(move || write_all_at(&file, offset, &buf))
            .await
            .map_err(io::Error::other)??;
        Ok(())
    }

    pub async fn sync(&self) -> Result<()> {
        let file = self.file.clone();
        tokio::task::spawn_blocking(move || file.sync_data())
            .await
            .map_err(io::Error::other)??;
        Ok(())
    }
}

#[cfg(windows)]
fn write_all_at(file: &File, mut offset: u64, mut buf: &[u8]) -> io::Result<()> {
    use std::os::windows::fs::FileExt;
    // seek_write hepsini yazmayabilir, dongu sart
    while !buf.is_empty() {
        let n = file.seek_write(buf, offset)?;
        if n == 0 {
            return Err(io::ErrorKind::WriteZero.into());
        }
        buf = &buf[n..];
        offset += n as u64;
    }
    Ok(())
}

#[cfg(unix)]
fn write_all_at(file: &File, offset: u64, buf: &[u8]) -> io::Result<()> {
    use std::os::unix::fs::FileExt;
    file.write_all_at(buf, offset)
}

//! Response body >5 MB disk spool and streaming save (#539, #540).

use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use crate::error::StoreError;

/// Bodies larger than 5 MiB spill seamlessly from memory to `<base_dir>/spool/<exchange_id>.bin`.
pub const SPOOL_THRESHOLD_BYTES: usize = 5 * 1024 * 1024;

/// A paginated slice of a spooled or in-memory response body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpoolPage {
    pub exchange_id: String,
    pub offset: u64,
    pub bytes: Vec<u8>,
    pub total_bytes: u64,
    pub has_more: bool,
}

/// Summary returned when a `ResponseSpoolWriter` finishes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpoolFinish {
    pub exchange_id: String,
    pub total_bytes: u64,
    pub spilled: bool,
    pub disk_path: Option<PathBuf>,
}

/// Manages in-memory (<5 MiB) and disk-spooled (>5 MiB) response bodies under `<base_dir>/spool/`.
#[derive(Debug, Clone)]
pub struct ResponseSpool {
    spool_dir: PathBuf,
    threshold_bytes: usize,
    in_memory: Arc<Mutex<HashMap<String, Vec<u8>>>>,
}

impl ResponseSpool {
    /// Creates a `ResponseSpool` rooted at `<base_dir>/spool` with the default 5 MiB threshold.
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        Self::with_threshold(base_dir, SPOOL_THRESHOLD_BYTES)
    }

    /// Creates a `ResponseSpool` with a custom spill threshold (useful for tests).
    pub fn with_threshold(base_dir: impl Into<PathBuf>, threshold_bytes: usize) -> Self {
        Self {
            spool_dir: base_dir.into().join("spool"),
            threshold_bytes,
            in_memory: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Directory where spilled `<exchange_id>.bin` files live.
    pub fn spool_dir(&self) -> &Path {
        &self.spool_dir
    }

    /// Starts a streaming writer for `exchange_id`.
    pub fn begin_write(&self, exchange_id: &str) -> Result<ResponseSpoolWriter, StoreError> {
        validate_exchange_id(exchange_id)?;
        let disk_path = self.exchange_path(exchange_id);
        Ok(ResponseSpoolWriter {
            exchange_id: exchange_id.to_owned(),
            spool_dir: self.spool_dir.clone(),
            disk_path,
            threshold_bytes: self.threshold_bytes,
            in_memory_store: self.in_memory.clone(),
            state: WriterState::Memory(Vec::new()),
            total_bytes: 0,
        })
    }

    /// Reads a page of bytes `[offset .. offset + length)` for `exchange_id`.
    pub fn read_page(
        &self,
        exchange_id: &str,
        offset: u64,
        length: usize,
    ) -> Result<SpoolPage, StoreError> {
        validate_exchange_id(exchange_id)?;

        // Check in-memory store first.
        {
            let guard = self.lock_mem()?;
            if let Some(buf) = guard.get(exchange_id) {
                let total_bytes = buf.len() as u64;
                let start = usize::try_from(offset).unwrap_or(usize::MAX).min(buf.len());
                let end = start.saturating_add(length).min(buf.len());
                let bytes = buf[start..end].to_vec();
                let has_more = (end as u64) < total_bytes;
                return Ok(SpoolPage {
                    exchange_id: exchange_id.to_owned(),
                    offset,
                    bytes,
                    total_bytes,
                    has_more,
                });
            }
        }

        // Otherwise read from disk spool file.
        let path = self.exchange_path(exchange_id);
        let mut file = File::open(&path).map_err(|source| StoreError::Io {
            path: path.clone(),
            source,
        })?;
        let total_bytes = file
            .metadata()
            .map_err(|source| StoreError::Io {
                path: path.clone(),
                source,
            })?
            .len();

        let seek_pos = offset.min(total_bytes);
        file.seek(SeekFrom::Start(seek_pos))
            .map_err(|source| StoreError::Io {
                path: path.clone(),
                source,
            })?;

        let remaining = total_bytes.saturating_sub(seek_pos);
        let to_read = usize::try_from(remaining).unwrap_or(usize::MAX).min(length);
        let mut bytes = vec![0u8; to_read];
        let mut read_total = 0;
        while read_total < to_read {
            let n = file
                .read(&mut bytes[read_total..])
                .map_err(|source| StoreError::Io {
                    path: path.clone(),
                    source,
                })?;
            if n == 0 {
                break;
            }
            read_total += n;
        }
        bytes.truncate(read_total);
        let has_more = seek_pos.saturating_add(bytes.len() as u64) < total_bytes;

        Ok(SpoolPage {
            exchange_id: exchange_id.to_owned(),
            offset,
            bytes,
            total_bytes,
            has_more,
        })
    }

    /// Streams the full response body for `exchange_id` into `dest` using `std::io::copy`.
    pub fn save_to_file(&self, exchange_id: &str, dest: &Path) -> Result<u64, StoreError> {
        validate_exchange_id(exchange_id)?;

        if let Some(parent) = dest.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|source| StoreError::Io {
                    path: parent.to_path_buf(),
                    source,
                })?;
            }
        }

        let mut out = File::create(dest).map_err(|source| StoreError::Io {
            path: dest.to_path_buf(),
            source,
        })?;

        // Check in-memory store first (clone-free copy while holding lock, or drop lock before disk IO).
        let mem_bytes = {
            let guard = self.lock_mem()?;
            guard.get(exchange_id).cloned()
        };
        if let Some(buf) = mem_bytes {
            let mut cursor = Cursor::new(buf);
            let written = io::copy(&mut cursor, &mut out).map_err(|source| StoreError::Io {
                path: dest.to_path_buf(),
                source,
            })?;
            out.flush().map_err(|source| StoreError::Io {
                path: dest.to_path_buf(),
                source,
            })?;
            return Ok(written);
        }

        let src_path = self.exchange_path(exchange_id);
        let mut src = File::open(&src_path).map_err(|source| StoreError::Io {
            path: src_path.clone(),
            source,
        })?;
        let written = io::copy(&mut src, &mut out).map_err(|source| StoreError::Io {
            path: dest.to_path_buf(),
            source,
        })?;
        out.flush().map_err(|source| StoreError::Io {
            path: dest.to_path_buf(),
            source,
        })?;
        Ok(written)
    }

    /// Removes in-memory and on-disk spool data for a single exchange.
    pub fn cleanup_exchange(&self, exchange_id: &str) -> Result<(), StoreError> {
        validate_exchange_id(exchange_id)?;
        {
            let mut guard = self.lock_mem()?;
            guard.remove(exchange_id);
        }
        let path = self.exchange_path(exchange_id);
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
            Err(source) => Err(StoreError::Io { path, source }),
        }
    }

    /// Removes all in-memory and on-disk spooled response bodies.
    pub fn cleanup_all(&self) -> Result<(), StoreError> {
        {
            let mut guard = self.lock_mem()?;
            guard.clear();
        }
        let entries = match fs::read_dir(&self.spool_dir) {
            Ok(rd) => rd,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(source) => {
                return Err(StoreError::Io {
                    path: self.spool_dir.clone(),
                    source,
                });
            }
        };
        for entry in entries {
            let entry = entry.map_err(|source| StoreError::Io {
                path: self.spool_dir.clone(),
                source,
            })?;
            let path = entry.path();
            if path.is_file() {
                if let Err(source) = fs::remove_file(&path) {
                    if source.kind() != io::ErrorKind::NotFound {
                        return Err(StoreError::Io { path, source });
                    }
                }
            }
        }
        Ok(())
    }

    fn exchange_path(&self, exchange_id: &str) -> PathBuf {
        self.spool_dir.join(format!("{exchange_id}.bin"))
    }

    fn lock_mem(&self) -> Result<std::sync::MutexGuard<'_, HashMap<String, Vec<u8>>>, StoreError> {
        self.in_memory
            .lock()
            .map_err(|_| StoreError::InvalidArgument("response spool lock poisoned".to_owned()))
    }
}

enum WriterState {
    Memory(Vec<u8>),
    Disk(File),
}

/// Streaming writer that buffers in memory up to `threshold_bytes` and spills to disk above it.
pub struct ResponseSpoolWriter {
    exchange_id: String,
    spool_dir: PathBuf,
    disk_path: PathBuf,
    threshold_bytes: usize,
    in_memory_store: Arc<Mutex<HashMap<String, Vec<u8>>>>,
    state: WriterState,
    total_bytes: u64,
}

impl ResponseSpoolWriter {
    /// Writes a response body chunk, spilling to disk seamlessly when crossing the threshold.
    pub fn write_chunk(&mut self, chunk: &[u8]) -> Result<(), StoreError> {
        if chunk.is_empty() {
            return Ok(());
        }

        let should_spill = match &self.state {
            WriterState::Memory(buf) => {
                buf.len().saturating_add(chunk.len()) > self.threshold_bytes
            }
            WriterState::Disk(_) => false,
        };

        if should_spill {
            fs::create_dir_all(&self.spool_dir).map_err(|source| StoreError::Io {
                path: self.spool_dir.clone(),
                source,
            })?;
            let mut file = File::create(&self.disk_path).map_err(|source| StoreError::Io {
                path: self.disk_path.clone(),
                source,
            })?;
            if let WriterState::Memory(buf) = &mut self.state {
                if !buf.is_empty() {
                    file.write_all(buf).map_err(|source| StoreError::Io {
                        path: self.disk_path.clone(),
                        source,
                    })?;
                    buf.clear();
                }
            }
            file.write_all(chunk).map_err(|source| StoreError::Io {
                path: self.disk_path.clone(),
                source,
            })?;
            self.state = WriterState::Disk(file);
        } else {
            match &mut self.state {
                WriterState::Memory(buf) => buf.extend_from_slice(chunk),
                WriterState::Disk(file) => {
                    file.write_all(chunk).map_err(|source| StoreError::Io {
                        path: self.disk_path.clone(),
                        source,
                    })?;
                }
            }
        }

        self.total_bytes = self.total_bytes.saturating_add(chunk.len() as u64);
        Ok(())
    }

    /// Returns `true` if this writer has spilled to disk.
    pub fn is_spilled(&self) -> bool {
        matches!(self.state, WriterState::Disk(_))
    }

    /// Returns total bytes written so far.
    pub fn total_bytes(&self) -> u64 {
        self.total_bytes
    }

    /// Finalizes the response body so `read_page` and `save_to_file` can read it.
    pub fn finish(self) -> Result<SpoolFinish, StoreError> {
        match self.state {
            WriterState::Memory(buf) => {
                // Remove any stale disk file for the same exchange id.
                let _ = fs::remove_file(&self.disk_path);
                let mut guard = self.in_memory_store.lock().map_err(|_| {
                    StoreError::InvalidArgument("response spool lock poisoned".to_owned())
                })?;
                guard.insert(self.exchange_id.clone(), buf);
                Ok(SpoolFinish {
                    exchange_id: self.exchange_id,
                    total_bytes: self.total_bytes,
                    spilled: false,
                    disk_path: None,
                })
            }
            WriterState::Disk(mut file) => {
                file.flush().map_err(|source| StoreError::Io {
                    path: self.disk_path.clone(),
                    source,
                })?;
                let mut guard = self.in_memory_store.lock().map_err(|_| {
                    StoreError::InvalidArgument("response spool lock poisoned".to_owned())
                })?;
                guard.remove(&self.exchange_id);
                Ok(SpoolFinish {
                    exchange_id: self.exchange_id,
                    total_bytes: self.total_bytes,
                    spilled: true,
                    disk_path: Some(self.disk_path),
                })
            }
        }
    }
}

fn validate_exchange_id(exchange_id: &str) -> Result<(), StoreError> {
    if exchange_id.is_empty()
        || exchange_id.contains('/')
        || exchange_id.contains('\\')
        || exchange_id.contains("..")
        || exchange_id.contains('\0')
    {
        return Err(StoreError::InvalidPath {
            path: exchange_id.to_owned(),
            reason: "invalid exchange id for response spool",
        });
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn stays_in_memory_up_to_threshold_and_paginates() {
        let dir = tempdir().unwrap();
        let spool = ResponseSpool::with_threshold(dir.path(), 16);

        let mut writer = spool.begin_write("ex-mem").unwrap();
        writer.write_chunk(b"hello ").unwrap();
        writer.write_chunk(b"world!").unwrap();
        assert!(!writer.is_spilled());
        let done = writer.finish().unwrap();
        assert!(!done.spilled);
        assert_eq!(done.total_bytes, 12);

        let p1 = spool.read_page("ex-mem", 0, 5).unwrap();
        assert_eq!(p1.bytes, b"hello");
        assert_eq!(p1.total_bytes, 12);
        assert!(p1.has_more);

        let p2 = spool.read_page("ex-mem", 5, 20).unwrap();
        assert_eq!(p2.bytes, b" world!");
        assert!(!p2.has_more);

        let dest = dir.path().join("saved.txt");
        let copied = spool.save_to_file("ex-mem", &dest).unwrap();
        assert_eq!(copied, 12);
        assert_eq!(fs::read(&dest).unwrap(), b"hello world!");

        spool.cleanup_exchange("ex-mem").unwrap();
        assert!(spool.read_page("ex-mem", 0, 5).is_err());
    }

    #[test]
    fn spills_seamlessly_above_threshold_and_streams_to_file() {
        let dir = tempdir().unwrap();
        let spool = ResponseSpool::with_threshold(dir.path(), 10);

        let mut writer = spool.begin_write("ex-disk").unwrap();
        writer.write_chunk(b"01234567").unwrap();
        assert!(!writer.is_spilled());
        writer.write_chunk(b"89ABCDEF").unwrap();
        assert!(writer.is_spilled());
        let done = writer.finish().unwrap();
        assert!(done.spilled);
        assert_eq!(done.total_bytes, 16);
        assert!(done.disk_path.as_ref().unwrap().exists());

        let page = spool.read_page("ex-disk", 6, 4).unwrap();
        assert_eq!(page.bytes, b"6789");
        assert!(page.has_more);

        let dest = dir.path().join("out").join("copy.bin");
        let written = spool.save_to_file("ex-disk", &dest).unwrap();
        assert_eq!(written, 16);
        assert_eq!(fs::read(&dest).unwrap(), b"0123456789ABCDEF");

        spool.cleanup_all().unwrap();
        assert!(!done.disk_path.as_ref().unwrap().exists());
    }

    #[test]
    fn rejects_path_traversal_exchange_ids() {
        let dir = tempdir().unwrap();
        let spool = ResponseSpool::new(dir.path());
        assert!(spool.begin_write("../evil").is_err());
        assert!(spool.begin_write("a/b").is_err());
        assert!(spool.begin_write("").is_err());
    }
}

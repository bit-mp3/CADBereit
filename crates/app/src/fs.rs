//! All runtime file I/O is relative to an open directory capability.
use cadbereit_engine::{Error, Result, err, project::check_format};
use cap_std::{
    ambient_authority,
    fs::{Dir, OpenOptions},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{Hash, Hasher},
    io::{self, Read, Write},
    path::{Component, Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};
fn io_error(e: io::Error) -> Box<Error> {
    Error::new("IO", e.to_string())
}
fn digest(data: &[u8]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    data.hash(&mut h);
    h.finish()
}
pub fn extension(p: &str) -> String {
    Path::new(p)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
pub struct Root {
    dir: Dir,
    published: BTreeMap<String, u64>,
}
impl Root {
    pub fn open(path: &str) -> Result<Self> {
        if path.trim().is_empty() {
            return err("INVALID_ROOT", "Укажите существующую папку");
        }
        let dir = Dir::open_ambient_dir(path, ambient_authority()).map_err(io_error)?;
        Ok(Self {
            dir,
            published: BTreeMap::new(),
        })
    }
    pub fn fresh(&self) -> Result<Self> {
        Ok(Self {
            dir: self.dir.try_clone().map_err(io_error)?,
            published: BTreeMap::new(),
        })
    }
    fn checked(&self, name: &str) -> Result<PathBuf> {
        let bad = || {
            Error::new(
                "PATH_DENIED",
                "Допустим относительный путь внутри --root без ссылок и ..",
            )
        };
        if name.is_empty()
            || name.len() > 1024
            || name.contains(':')
            || name.chars().any(|c| c.is_control())
            || name.ends_with(['\\', '/'])
        {
            return Err(bad());
        }
        let normalized = name.replace('\\', "/");
        let path = Path::new(&normalized);
        let mut p = PathBuf::new();
        for c in path.components() {
            if c == Component::CurDir {
                continue;
            }
            let Component::Normal(part) = c else {
                return Err(bad());
            };
            let s = part.to_string_lossy().to_uppercase();
            let base = s.split('.').next().unwrap_or("").trim_end();
            if s.ends_with(['.', ' '])
                || s.contains(['*', '?', '<', '>', '|', '"'])
                || matches!(base, "CON" | "AUX" | "PRN" | "NUL" | "CONIN$" | "CONOUT$")
                || ((base.starts_with("COM") || base.starts_with("LPT")) && base.len() == 4)
            {
                return Err(bad());
            }
            p.push(part);
            match self.dir.symlink_metadata(&p) {
                Ok(m) if m.is_symlink() || (!m.is_dir() && !m.is_file()) => return Err(bad()),
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(bad()),
                _ => (),
            }
        }
        if p.as_os_str().is_empty() {
            return Err(bad());
        }
        Ok(p)
    }
    pub fn exists(&self, name: &str) -> Result<bool> {
        let path = self.checked(name)?;
        match self.dir.symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(io_error(e)),
        }
    }
    pub fn read(&self, name: &str, max: usize) -> Result<String> {
        String::from_utf8(self.read_bytes(name, max)?)
            .map_err(|_| Error::new("ENCODING", "Требуется текст в UTF-8"))
    }
    pub fn read_bytes(&self, name: &str, max: usize) -> Result<Vec<u8>> {
        let path = self.checked(name)?;
        let f = self.dir.open(path).map_err(io_error)?;
        if !f.metadata().map_err(io_error)?.is_file() {
            return err("PATH_DENIED", "Ожидался файл");
        }
        let mut data = Vec::new();
        f.take(max as u64 + 1)
            .read_to_end(&mut data)
            .map_err(io_error)?;
        if data.len() > max {
            return err("LIMIT", "Файл превышает лимит");
        }
        Ok(data)
    }
    fn available(&self, name: &str) -> Result<PathBuf> {
        let p = self.checked(name)?;
        if self.dir.symlink_metadata(&p).is_ok() {
            if let Some(expected) = self.published.get(name)
                && !matches!(extension(name).as_str(), "ap" | "aproj")
            {
                let mut data = vec![];
                self.dir
                    .open(&p)
                    .map_err(io_error)?
                    .take(33_554_433)
                    .read_to_end(&mut data)
                    .map_err(io_error)?;
                if digest(&data) == *expected {
                    return Ok(p);
                }
            }
            return err(
                "SOURCE_PROTECTED",
                format!("Файл {name} существует. Укажите новое имя"),
            );
        }
        Ok(p)
    }
    pub fn preflight(&self, paths: &[String], dwg: bool) -> Result<()> {
        if paths.len() > 23 {
            return err("LIMIT", "Пакет ограничен 23 файлами");
        }
        let mut keys = BTreeSet::<PathBuf>::new();
        for name in paths {
            let ext = extension(name);
            if !dwg || ext != "dwg" {
                check_format(&ext)?;
            }
            let path = PathBuf::from(self.available(name)?.to_string_lossy().to_lowercase());
            if keys
                .iter()
                .any(|k| k.starts_with(&path) || path.starts_with(k))
            {
                return err("DUPLICATE_PATH", name);
            }
            keys.insert(path);
        }
        Ok(())
    }
    pub fn publish(&mut self, name: &str, data: &[u8]) -> Result<()> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = self.available(name)?;
        let parent = path.parent().unwrap();
        let dir = if parent.as_os_str().is_empty() {
            self.dir.try_clone().map_err(io_error)?
        } else {
            self.dir.create_dir_all(parent).map_err(io_error)?;
            self.dir.open_dir(parent).map_err(io_error)?
        };
        let tmp = format!(
            ".cadbereit-{}-{}.tmp",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        let mut f = dir
            .open_with(&tmp, OpenOptions::new().create_new(true).write(true))
            .map_err(io_error)?;
        let dest = path.file_name().unwrap();
        let r = (|| -> Result<()> {
            f.write_all(data).map_err(io_error)?;
            f.sync_all().map_err(io_error)?;
            drop(f);
            self.available(name)?;
            if self.published.contains_key(name) {
                dir.rename(&tmp, &dir, dest).map_err(io_error)?
            } else {
                // A new name must appear without clobbering another client's file.
                finish_new(&dir, dest, data, dir.hard_link(&tmp, &dir, dest))?;
                dir.remove_file(&tmp).map_err(io_error)?;
            }
            Ok(())
        })();
        if r.is_err() {
            let _ = dir.remove_file(&tmp);
        } else {
            self.published.insert(name.into(), digest(data));
        }
        r
    }
}

// exFAT, FAT32 and some network shares cannot create hard links. In that case
// exclusive creation still protects originals, though publication is not atomic.
fn finish_new(dir: &Dir, dest: &std::ffi::OsStr, data: &[u8], link: io::Result<()>) -> Result<()> {
    let Err(e) = link else { return Ok(()) };
    let unsupported = e.kind() == io::ErrorKind::Unsupported
        || e.raw_os_error() == Some(1)
        || (cfg!(windows) && e.raw_os_error() == Some(50));
    if !unsupported {
        return Err(io_error(e));
    }
    let mut f = dir
        .open_with(dest, OpenOptions::new().create_new(true).write(true))
        .map_err(io_error)?;
    f.write_all(data)
        .and_then(|_| f.sync_all())
        .map_err(io_error)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exclusive_output_without_hard_links() {
        let path = std::env::temp_dir().join(format!(
            "ap-fs-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&path).unwrap();
        let d = Dir::open_ambient_dir(&path, ambient_authority()).unwrap();
        let no_links = || Err(io::Error::from(io::ErrorKind::Unsupported));
        let name = std::ffi::OsStr::new("safe.txt");
        finish_new(&d, name, b"original", no_links()).unwrap();
        assert!(finish_new(&d, name, b"replacement", no_links()).is_err());
        assert_eq!(d.read(name).unwrap(), b"original");
        let denied = Err(io::Error::from(io::ErrorKind::PermissionDenied));
        assert!(
            finish_new(
                &d,
                std::ffi::OsStr::new("denied.txt"),
                b"do not create",
                denied
            )
            .is_err()
        );
        assert!(!d.exists("denied.txt"));
        d.remove_file(name).unwrap();
        drop(d);
        std::fs::remove_dir(path).unwrap();
    }
}

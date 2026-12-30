//! Environment file (`environments/<name>.yml`) persistence (E08-S02).
use noj_core::{validate_environment_name, EnvironmentFile, FileSystem, ENV_SCHEMA_VERSION};

use crate::atomic::atomic_write;
use crate::error::StoreError;
use crate::path::WorkspaceRoot;
use crate::yaml::{from_yaml, to_yaml};

pub const ENVIRONMENTS_DIR: &str = "environments";

pub(crate) fn read_yaml_utf8(
    root: &WorkspaceRoot,
    fs: &dyn FileSystem,
    rel: &str,
    kind: &str,
) -> Result<String, StoreError> {
    let abs = root.resolve(rel)?.abs().to_path_buf();
    let bytes = fs.read(&abs).map_err(|e| StoreError::io(&abs, e))?;
    String::from_utf8(bytes).map_err(|_| StoreError::Corrupt {
        path: abs,
        message: format!("{kind} file is not valid UTF-8"),
    })
}

pub(crate) fn list_yaml_stems(
    root: &WorkspaceRoot,
    fs: &dyn FileSystem,
    dir_rel: &str,
) -> Result<Vec<String>, StoreError> {
    let dir_abs = root.resolve(dir_rel)?.abs().to_path_buf();
    if !fs.is_dir(&dir_abs) {
        return Ok(Vec::new());
    }
    let mut stems: Vec<String> = fs
        .read_dir(&dir_abs)
        .map_err(|e| StoreError::io(&dir_abs, e))?
        .into_iter()
        .filter(|e| !e.is_dir)
        .filter_map(|e| e.name.strip_suffix(".yml").map(str::to_owned))
        .collect();
    stems.sort();
    Ok(stems)
}

pub(crate) fn delete_yaml_if_exists(
    root: &WorkspaceRoot,
    fs: &dyn FileSystem,
    rel: &str,
) -> Result<(), StoreError> {
    let abs = root.resolve(rel)?.abs().to_path_buf();
    match fs.remove_file(&abs) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(StoreError::io(&abs, e)),
    }
}

fn env_rel(name: &str) -> Result<String, StoreError> {
    validate_environment_name(name).map_err(StoreError::InvalidArgument)?;
    Ok(format!("{ENVIRONMENTS_DIR}/{name}.yml"))
}

pub fn read_environment(
    root: &WorkspaceRoot,
    fs: &dyn FileSystem,
    name: &str,
) -> Result<EnvironmentFile, StoreError> {
    let rel = env_rel(name)?;
    let text = read_yaml_utf8(root, fs, &rel, "environment")?;
    let mut parsed: EnvironmentFile = from_yaml(&rel, &text)?;
    if parsed.schema_version > ENV_SCHEMA_VERSION {
        return Err(StoreError::UnsupportedSchemaVersion {
            path: rel,
            found: parsed.schema_version,
            supported: ENV_SCHEMA_VERSION,
        });
    }
    if parsed.name.is_empty() {
        parsed.name = name.to_owned();
    }
    Ok(parsed)
}

pub fn list_environments(
    root: &WorkspaceRoot,
    fs: &dyn FileSystem,
) -> Result<Vec<EnvironmentFile>, StoreError> {
    let stems = list_yaml_stems(root, fs, ENVIRONMENTS_DIR)?;
    let mut out = Vec::with_capacity(stems.len());
    for stem in stems {
        if validate_environment_name(&stem).is_err() {
            continue;
        }
        out.push(read_environment(root, fs, &stem)?);
    }
    Ok(out)
}

pub fn save_environment(
    root: &WorkspaceRoot,
    fs: &dyn FileSystem,
    env: &EnvironmentFile,
) -> Result<(), StoreError> {
    let rel = env_rel(&env.name)?;
    let dir_abs = root.resolve(ENVIRONMENTS_DIR)?.abs().to_path_buf();
    fs.create_dir_all(&dir_abs)
        .map_err(|e| StoreError::io(&dir_abs, e))?;
    let mut to_save = env.clone();
    to_save.schema_version = ENV_SCHEMA_VERSION;
    let yaml = to_yaml(&to_save)?;
    let abs = root.resolve(&rel)?.abs().to_path_buf();
    atomic_write(fs, &abs, yaml.as_bytes())?;
    Ok(())
}

pub fn delete_environment(
    root: &WorkspaceRoot,
    fs: &dyn FileSystem,
    name: &str,
) -> Result<(), StoreError> {
    let rel = env_rel(name)?;
    delete_yaml_if_exists(root, fs, &rel)
}

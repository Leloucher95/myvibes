use std::path::{Path, PathBuf};

/// Where Myvibes keeps its own data (database, covers, themes, tools).
/// Portable edition: a `portable.flag` file next to the exe puts everything in `<exe>/data`.
pub fn data_dir(app_data: &Path) -> PathBuf {
    portable_dir().unwrap_or_else(|| app_data.to_path_buf())
}

pub fn is_portable() -> bool {
    portable_dir().is_some()
}

fn portable_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    dir.join("portable.flag").exists().then(|| dir.join("data"))
}

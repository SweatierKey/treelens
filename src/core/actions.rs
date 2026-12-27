use std::fs;
use std::path::Path;

/// Move a file or directory safely to the OS Trash / Recycle Bin.
pub fn move_to_trash(path: &Path) -> Result<(), String> {
    trash::delete(path).map_err(|e| format!("Failed to move '{}' to Trash: {e}", path.display()))
}

/// Permanently delete a file or directory from disk (bypasses Trash).
pub fn delete_permanently(path: &Path) -> Result<(), String> {
    let meta = fs::symlink_metadata(path)
        .map_err(|e| format!("Cannot inspect '{}': {e}", path.display()))?;
    if meta.is_dir() && !meta.file_type().is_symlink() {
        fs::remove_dir_all(path)
            .map_err(|e| format!("Failed to delete folder '{}': {e}", path.display()))
    } else {
        fs::remove_file(path)
            .map_err(|e| format!("Failed to delete file '{}': {e}", path.display()))
    }
}

/// Open a file or folder with the default OS application.
pub fn open_item(path: &Path) -> Result<(), String> {
    open::that(path).map_err(|e| format!("Failed to open '{}': {e}", path.display()))
}

/// Reveal a file or directory in the native OS file manager (Explorer / Finder / File Manager).
pub fn reveal_in_file_manager(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        let arg = format!("/select,{}", path.display());
        std::process::Command::new("explorer")
            .arg(arg)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to launch Explorer: {e}"))
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg("-R")
            .arg(path)
            .spawn()
            .map(|_| ())
            .map_err(|e| format!("Failed to launch Finder: {e}"))
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        let target = if path.is_dir() {
            path
        } else {
            path.parent().unwrap_or(path)
        };
        open::that(target).map_err(|e| {
            format!(
                "Failed to open file manager for '{}': {e}",
                target.display()
            )
        })
    }
}

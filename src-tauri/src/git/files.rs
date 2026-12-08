//! Worktree browsing and file editing.
use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::*;

// ---------------------------------------------------------------------------
// Files: browse the worktree and edit plain text in place
// ---------------------------------------------------------------------------

/// Files above this size are shown read-only; the editor is not a hex viewer.
const MAX_EDIT_BYTES: u64 = 2_000_000;
/// A folder with more entries is cut off, but the UI is told the real total.
const MAX_DIR_ENTRIES: usize = 2000;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DirEntry {
    pub name: String,
    pub path: String,
    pub is_dir: bool,
    pub size: u64,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct DirListing {
    pub entries: Vec<DirEntry>,
    pub total: usize,
    pub truncated: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct FileText {
    pub path: String,
    pub text: String,
    pub size: u64,
    pub binary: bool,
    pub truncated: bool,
}

/// Resolves a repository-relative path, refusing `.git` and any escape.
fn fs_path(root: &str, rel: &str) -> GResult<PathBuf> {
    let rel = safe_rel_path(rel)?;
    let mut full = PathBuf::from(root);
    for part in Path::new(&rel).components() {
        let Component::Normal(name) = part else {
            return msg(format!("unsafe path: {rel}"));
        };
        // Case-insensitive: `.GIT` is the same folder on Windows and macOS.
        if name.eq_ignore_ascii_case(".git") {
            return msg("refusing to touch .git");
        }
        full.push(name);
    }
    Ok(full)
}

/// Rejects symlinked ancestors that point outside the repository.
fn ensure_inside(root: &str, full: &Path) -> GResult<()> {
    let root_canon = std::fs::canonicalize(root)
        .map_err(|e| GitError::Message(format!("cannot resolve the repository path: {e}")))?;
    let mut probe = full.to_path_buf();
    while !probe.exists() {
        let Some(parent) = probe.parent() else {
            return msg("path does not exist");
        };
        probe = parent.to_path_buf();
    }
    let real = std::fs::canonicalize(&probe)
        .map_err(|e| GitError::Message(format!("cannot resolve the path: {e}")))?;
    if !real.starts_with(&root_canon) {
        return msg("refusing to touch a path outside the repository");
    }
    Ok(())
}

fn refuse_symlink(full: &Path, rel: &str) -> GResult<()> {
    if let Ok(meta) = std::fs::symlink_metadata(full) {
        if meta.file_type().is_symlink() {
            return msg(format!("refusing to write through a symlink: {rel}"));
        }
    }
    Ok(())
}

/// The first path segment below `rel` for a repository-relative `path`.
fn immediate_child(rel: &str, path: &str) -> Option<String> {
    let rest = if rel.is_empty() {
        path
    } else {
        path.strip_prefix(&format!("{rel}/"))?
    };
    let first = rest.split('/').next()?;
    if first.is_empty() {
        return None;
    }
    Some(if rel.is_empty() {
        first.to_string()
    } else {
        format!("{rel}/{first}")
    })
}

/// Child paths that `.gitignore` (and friends) hide. Tracked files always win:
/// a force-added file is never hidden just because a pattern matches it.
async fn ignored_children(root: &str, rel: &str, entries: &[DirEntry]) -> GResult<HashSet<String>> {
    let mut ignored = HashSet::new();
    if entries.is_empty() {
        return Ok(ignored);
    }

    let mut input = Vec::new();
    for entry in entries {
        input.extend_from_slice(entry.path.as_bytes());
        input.push(0);
    }
    let out = run_raw_input(root, &["check-ignore", "-z", "--stdin"], &input).await?;
    // Exit code 1 simply means "nothing is ignored".
    if out.code != 0 && out.code != 1 {
        return Err(GitError::Failed(format!(
            "git check-ignore failed: {}",
            out.stderr.trim()
        )));
    }
    for path in out.stdout.split('\0').filter(|p| !p.is_empty()) {
        ignored.insert(path.to_string());
    }
    if ignored.is_empty() {
        return Ok(ignored);
    }

    // A tracked path inside an ignored folder must keep that folder visible.
    let spec = if rel.is_empty() { "." } else { rel };
    let tracked = run_raw(root, &["ls-files", "-z", "--cached", "--", spec]).await?;
    for path in tracked.stdout.split('\0').filter(|p| !p.is_empty()) {
        if let Some(child) = immediate_child(rel, path) {
            ignored.remove(&child);
        }
    }
    Ok(ignored)
}

pub async fn list_dir(root: &str, path: Option<&str>, show_ignored: bool) -> GResult<DirListing> {
    let rel = path.unwrap_or("").trim_matches('/').to_string();
    let full = if rel.is_empty() {
        PathBuf::from(root)
    } else {
        fs_path(root, &rel)?
    };
    ensure_inside(root, &full)?;
    let meta = std::fs::metadata(&full)
        .map_err(|e| GitError::Message(format!("cannot read {rel}: {e}")))?;
    if !meta.is_dir() {
        return msg(format!("not a folder: {rel}"));
    }

    let mut entries = Vec::new();
    let dir = std::fs::read_dir(&full)
        .map_err(|e| GitError::Message(format!("cannot read {rel}: {e}")))?;
    for entry in dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.eq_ignore_ascii_case(".git") {
            continue;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        let child = if rel.is_empty() {
            name.clone()
        } else {
            format!("{rel}/{name}")
        };
        let size = if file_type.is_dir() {
            0
        } else {
            entry.metadata().map(|m| m.len()).unwrap_or(0)
        };
        entries.push(DirEntry {
            name,
            path: child,
            is_dir: file_type.is_dir(),
            size,
        });
    }

    if !show_ignored {
        let hidden = ignored_children(root, &rel, &entries).await?;
        entries.retain(|entry| !hidden.contains(&entry.path));
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let total = entries.len();
    let truncated = total > MAX_DIR_ENTRIES;
    entries.truncate(MAX_DIR_ENTRIES);
    Ok(DirListing {
        entries,
        total,
        truncated,
    })
}

pub fn read_file(root: &str, path: &str) -> GResult<FileText> {
    use std::io::Read;

    let full = fs_path(root, path)?;
    ensure_inside(root, &full)?;
    let meta = std::fs::metadata(&full)
        .map_err(|e| GitError::Message(format!("cannot read {path}: {e}")))?;
    if !meta.is_file() {
        return msg(format!("not a file: {path}"));
    }

    let mut buf = Vec::new();
    std::fs::File::open(&full)
        .map_err(|e| GitError::Message(format!("cannot open {path}: {e}")))?
        .take(MAX_EDIT_BYTES + 1)
        .read_to_end(&mut buf)
        .map_err(|e| GitError::Message(format!("cannot read {path}: {e}")))?;

    let truncated = buf.len() as u64 > MAX_EDIT_BYTES;
    if truncated {
        buf.truncate(MAX_EDIT_BYTES as usize);
    }
    let binary = buf.iter().take(8192).any(|b| *b == 0);
    let text = if binary {
        String::new()
    } else {
        match String::from_utf8(buf) {
            Ok(text) => text,
            // Never round-trip bytes the editor cannot represent faithfully.
            Err(_) => {
                return Ok(FileText {
                    path: path.to_string(),
                    text: String::new(),
                    size: meta.len(),
                    binary: true,
                    truncated,
                })
            }
        }
    };
    Ok(FileText {
        path: path.to_string(),
        text,
        size: meta.len(),
        binary,
        truncated,
    })
}

pub async fn write_file(root: &str, path: &str, text: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    if text.len() as u64 > MAX_EDIT_BYTES {
        return msg("the file is too large to edit here");
    }
    let full = fs_path(root, path)?;
    ensure_inside(root, &full)?;
    refuse_symlink(&full, path)?;
    if full.is_dir() {
        return msg(format!("{path} is a folder"));
    }
    if let Some(parent) = full.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| GitError::Message(format!("cannot create {path}: {e}")))?;
    }
    // Re-check after creating parents: a symlinked directory cannot slip in.
    ensure_inside(root, &full)?;
    std::fs::write(&full, text)
        .map_err(|e| GitError::Message(format!("cannot write {path}: {e}")))?;
    state(root).await
}

pub async fn create_dir(root: &str, path: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let full = fs_path(root, path)?;
    ensure_inside(root, &full)?;
    if full.exists() {
        return msg(format!("{path} already exists"));
    }
    std::fs::create_dir_all(&full)
        .map_err(|e| GitError::Message(format!("cannot create {path}: {e}")))?;
    ensure_inside(root, &full)?;
    state(root).await
}

pub async fn rename_path(root: &str, from: &str, to: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let source = fs_path(root, from)?;
    let target = fs_path(root, to)?;
    ensure_inside(root, &source)?;
    ensure_inside(root, &target)?;
    refuse_symlink(&source, from)?;
    if !source.exists() {
        return msg(format!("{from} does not exist"));
    }
    if target.exists() {
        return msg(format!("{to} already exists"));
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| GitError::Message(format!("cannot create {to}: {e}")))?;
    }
    ensure_inside(root, &target)?;
    std::fs::rename(&source, &target)
        .map_err(|e| GitError::Message(format!("cannot move {from} to {to}: {e}")))?;
    state(root).await
}

pub async fn delete_path(root: &str, path: &str) -> GResult<RepoState> {
    let _guard = lock_repo(root).await;
    let rel = safe_rel_path(path)?;
    if rel.trim().is_empty() {
        return msg("refusing to delete the repository root");
    }
    let full = fs_path(root, &rel)?;
    ensure_inside(root, &full)?;
    let meta = std::fs::symlink_metadata(&full)
        .map_err(|e| GitError::Message(format!("cannot delete {rel}: {e}")))?;
    if meta.file_type().is_symlink() {
        std::fs::remove_file(&full)
            .map_err(|e| GitError::Message(format!("cannot delete {rel}: {e}")))?;
    } else if meta.is_dir() {
        std::fs::remove_dir_all(&full)
            .map_err(|e| GitError::Message(format!("cannot delete {rel}: {e}")))?;
    } else {
        std::fs::remove_file(&full)
            .map_err(|e| GitError::Message(format!("cannot delete {rel}: {e}")))?;
    }
    state(root).await
}

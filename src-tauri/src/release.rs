//! Prepare a release for any repository.
//!
//! The module finds version files, previews the exact edits, and applies only
//! the files the user selected. It is deliberately language-agnostic: known
//! manifests get a targeted field edit, and every other text file can be
//! updated through an explicit, opt-in literal replacement.
//!
//! Nothing here commits, tags, pushes, publishes or runs a build.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

const MAX_DEPTH: usize = 4;
const MAX_FILES: usize = 5000;
const MAX_KNOWN_BYTES: u64 = 2 * 1024 * 1024;
const MAX_OTHER_BYTES: u64 = 512 * 1024;
const MAX_OTHER_CHANGES: usize = 40;
const MAX_OTHER_READS: usize = 800;

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReleasePreview {
    pub current_version: Option<String>,
    /// The version found in the project, before any manual current-version
    /// override. `None` means no version file was detected.
    pub detected_version: Option<String>,
    pub version: String,
    pub suggested_version: Option<String>,
    pub suggestions: Option<VersionSuggestions>,
    pub changes: Vec<ReleaseChange>,
    pub warnings: Vec<ReleaseWarning>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct VersionSuggestions {
    pub patch: String,
    pub minor: String,
    pub major: String,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseChange {
    pub path: String,
    pub kind: String,
    pub current: String,
    pub count: u32,
    pub samples: Vec<ReleaseSample>,
    pub selected: bool,
    pub note: Option<String>,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseSample {
    pub line: u32,
    pub before: String,
    pub after: String,
}

#[derive(Serialize, Debug, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseWarning {
    pub code: String,
    pub detail: Option<String>,
}

#[derive(Clone, Debug)]
struct FileRef {
    rel: String,
    abs: PathBuf,
    kind: &'static str,
    handler: Handler,
    extra: Option<String>,
}

#[derive(Clone, Debug)]
enum Handler {
    Json,
    Toml(&'static [&'static str]),
    CargoLock,
    Ini(&'static str),
    SetupPy,
    Yaml { keep_build: bool },
    Dotnet,
    GradleProperties,
    GradleBuild,
    Ruby,
    Cabal,
    Plain,
}

#[derive(Debug)]
struct Discovered {
    files: Vec<(String, PathBuf)>,
    known: Vec<FileRef>,
    changelog: Option<(String, PathBuf)>,
    current: Option<String>,
    warnings: Vec<ReleaseWarning>,
}

#[derive(Debug)]
struct PlannedChange {
    rel: String,
    abs: PathBuf,
    kind: &'static str,
    current: String,
    content: String,
    count: u32,
    samples: Vec<ReleaseSample>,
    selected: bool,
    note: Option<&'static str>,
}

#[derive(Debug)]
struct FileEdit {
    current: String,
    content: String,
    count: u32,
    samples: Vec<ReleaseSample>,
}

/// Builds a preview. `version` may be empty, in which case the next patch of
/// the detected current version is proposed.
pub async fn preview(
    root: &str,
    current: Option<&str>,
    version: Option<&str>,
    date: &str,
    include_other: bool,
) -> Result<ReleasePreview, String> {
    let root_path = repo_root(root)?;
    validate_date(date)?;
    let discovered = discover(&root_path).await;

    let effective_current = normalize_current(
        clean_optional(current)
            .or_else(|| discovered.current.clone())
            .filter(|value| !value.is_empty()),
    );
    let suggestions = effective_current.as_deref().and_then(version_suggestions);

    let target = match clean_optional(version) {
        Some(value) => normalize_version(&value)?,
        None => suggestions
            .as_ref()
            .map(|value| value.patch.clone())
            .unwrap_or_default(),
    };

    if target.is_empty() {
        return Ok(ReleasePreview {
            current_version: effective_current,
            detected_version: discovered.current.clone(),
            version: String::new(),
            suggested_version: None,
            suggestions: None,
            changes: Vec::new(),
            warnings: discovered.warnings,
        });
    }

    validate_target(&target, effective_current.as_deref())?;
    let (planned, mut warnings) = plan_changes(
        &discovered,
        &target,
        date,
        include_other,
        effective_current.as_deref(),
    );
    warnings.extend(discovered.warnings.clone());
    if planned.is_empty() {
        warnings.push(ReleaseWarning {
            code: "noChanges".into(),
            detail: None,
        });
    }

    Ok(ReleasePreview {
        current_version: effective_current,
        detected_version: discovered.current.clone(),
        version: target,
        suggested_version: suggestions.as_ref().map(|value| value.patch.clone()),
        suggestions,
        changes: planned.iter().map(public_change).collect(),
        warnings,
    })
}

/// Applies only the selected files. Every path is re-validated against a fresh
/// preview, so a stale UI cannot write an unexpected file.
pub async fn apply(
    root: &str,
    current: Option<&str>,
    version: &str,
    date: &str,
    paths: &[String],
) -> Result<Vec<String>, String> {
    let root_path = repo_root(root)?;
    validate_date(date)?;
    let target = normalize_version(version)?;
    if paths.is_empty() {
        return Err("select at least one file".into());
    }

    let discovered = discover(&root_path).await;
    let effective_current = normalize_current(
        clean_optional(current)
            .or_else(|| discovered.current.clone())
            .filter(|value| !value.is_empty()),
    );
    validate_target(&target, effective_current.as_deref())?;

    let (planned, _) = plan_changes(
        &discovered,
        &target,
        date,
        true,
        effective_current.as_deref(),
    );

    let mut selected: Vec<&PlannedChange> = Vec::new();
    for path in paths {
        let Some(change) = planned.iter().find(|change| &change.rel == path) else {
            return Err(format!(
                "`{path}` no longer matches the current version; refresh the preview"
            ));
        };
        if !selected.iter().any(|existing| existing.rel == change.rel) {
            selected.push(change);
        }
    }

    let originals: Vec<(PathBuf, String)> = selected
        .iter()
        .map(|change| {
            fs::read_to_string(&change.abs)
                .map(|content| (change.abs.clone(), content))
                .map_err(|error| format!("could not read `{}`: {error}", change.rel))
        })
        .collect::<Result<_, _>>()?;

    let mut written: Vec<(PathBuf, String)> = Vec::new();
    for (index, change) in selected.iter().enumerate() {
        if let Err(error) = fs::write(&change.abs, &change.content) {
            for (path, old) in written.iter().rev() {
                let _ = fs::write(path, old);
            }
            return Err(format!("could not write `{}`: {error}", change.rel));
        }
        written.push(originals[index].clone());
    }

    Ok(selected.iter().map(|change| change.rel.clone()).collect())
}

fn public_change(change: &PlannedChange) -> ReleaseChange {
    ReleaseChange {
        path: change.rel.clone(),
        kind: change.kind.to_string(),
        current: change.current.clone(),
        count: change.count,
        samples: change.samples.clone(),
        selected: change.selected,
        note: change.note.map(str::to_string),
    }
}

fn repo_root(root: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(root);
    if !path.is_dir() {
        return Err("the repository folder is not available".into());
    }
    Ok(path)
}

fn clean_optional(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

/// A bare `1.2.3` is what manifests store, so a leading `v` typed by the user
/// is removed when the rest looks like a version.
fn normalize_current(value: Option<String>) -> Option<String> {
    value.map(|value| {
        if parse_core(&value).is_some() {
            value
                .strip_prefix('v')
                .or_else(|| value.strip_prefix('V'))
                .unwrap_or(&value)
                .to_string()
        } else {
            value
        }
    })
}

// ---------------------------------------------------------------------------
// Discovery
// ---------------------------------------------------------------------------

async fn discover(root: &Path) -> Discovered {
    let (files, limited) = file_list(root).await;
    let mut known: Vec<FileRef> = Vec::new();
    let mut changelogs: Vec<(String, PathBuf)> = Vec::new();
    let mut warnings: Vec<ReleaseWarning> = Vec::new();

    for (rel, abs) in &files {
        let name = rel.rsplit('/').next().unwrap_or(rel);
        if is_changelog(name) {
            changelogs.push((rel.clone(), abs.clone()));
            continue;
        }
        let Some((kind, handler)) = classify(name) else {
            continue;
        };
        let mut file = FileRef {
            rel: rel.clone(),
            abs: abs.clone(),
            kind,
            handler,
            extra: None,
        };
        if matches!(file.handler, Handler::CargoLock) {
            let Some(package) = cargo_lock_package(abs) else {
                continue;
            };
            file.extra = Some(package);
        }
        known.push(file);
    }

    known.sort_by(|a, b| a.rel.cmp(&b.rel));
    changelogs.sort_by_key(|(rel, _)| (rel.matches('/').count(), rel.clone()));
    let changelog = changelogs.into_iter().next();
    let (current, mut current_warnings) = detected_current(&known);
    warnings.append(&mut current_warnings);
    if current.is_none() {
        warnings.push(ReleaseWarning {
            code: "noVersion".into(),
            detail: None,
        });
    }
    if limited {
        warnings.push(ReleaseWarning {
            code: "scanLimited".into(),
            detail: Some(MAX_FILES.to_string()),
        });
    }

    Discovered {
        files,
        known,
        changelog,
        current,
        warnings,
    }
}

/// Uses Git as the source of truth for the file list. `git ls-files` applies
/// `.gitignore`, nested ignore files, `.git/info/exclude` and global excludes.
/// The filesystem walk is only a fallback for a folder Git refuses to read.
async fn file_list(root: &Path) -> (Vec<(String, PathBuf)>, bool) {
    let root_string = root.to_string_lossy().to_string();
    if let Ok(paths) = crate::git::project_files(&root_string).await {
        let limited = paths.len() > MAX_FILES;
        let files = paths
            .into_iter()
            .take(MAX_FILES)
            .filter_map(|rel| {
                let normalized = rel.replace('\\', "/");
                if normalized.starts_with('/') || normalized.split('/').any(|part| part == "..") {
                    return None;
                }
                let abs = root.join(&normalized);
                let metadata = fs::symlink_metadata(&abs).ok()?;
                if !metadata.file_type().is_file() {
                    return None;
                }
                Some((normalized, abs))
            })
            .collect();
        return (files, limited);
    }
    walk_files_fs(root)
}

fn walk_files_fs(root: &Path) -> (Vec<(String, PathBuf)>, bool) {
    let mut out = Vec::new();
    let mut limited = false;
    walk_dir(root, Path::new(""), 0, &mut out, &mut limited);
    (out, limited)
}

fn walk_dir(
    root: &Path,
    rel: &Path,
    depth: usize,
    out: &mut Vec<(String, PathBuf)>,
    limited: &mut bool,
) {
    if out.len() >= MAX_FILES {
        *limited = true;
        return;
    }
    let Ok(entries) = fs::read_dir(root.join(rel)) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|entry| entry.file_name());
    for entry in entries {
        if out.len() >= MAX_FILES {
            *limited = true;
            return;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue;
        }
        if file_type.is_dir() {
            if depth >= MAX_DEPTH || name.starts_with('.') {
                continue;
            }
            walk_dir(root, &rel.join(&name), depth + 1, out, limited);
        } else if file_type.is_file() {
            let rel_path = rel.join(&name);
            let rel_string = rel_path.to_string_lossy().replace('\\', "/");
            out.push((rel_string, entry.path()));
        }
    }
}

fn classify(name: &str) -> Option<(&'static str, Handler)> {
    let lower = name.to_ascii_lowercase();
    let extension = lower.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("");
    match lower.as_str() {
        "package.json" => Some(("npm", Handler::Json)),
        "manifest.json" => Some(("json", Handler::Json)),
        "composer.json" => Some(("composer", Handler::Json)),
        "deno.json" | "jsr.json" => Some(("json", Handler::Json)),
        "tauri.conf.json" => Some(("tauri", Handler::Json)),
        "cargo.toml" => Some(("cargo", Handler::Toml(&["package", "workspace.package"]))),
        "cargo.lock" => Some(("cargoLock", Handler::CargoLock)),
        "pyproject.toml" => Some((
            "python",
            Handler::Toml(&["project", "tool.poetry", "tool.pdm"]),
        )),
        "setup.cfg" => Some(("python", Handler::Ini("metadata"))),
        "setup.py" => Some(("python", Handler::SetupPy)),
        "pubspec.yaml" => Some(("pubspec", Handler::Yaml { keep_build: true })),
        "chart.yaml" => Some(("helm", Handler::Yaml { keep_build: false })),
        "gradle.properties" => Some(("gradle", Handler::GradleProperties)),
        "build.gradle" | "build.gradle.kts" => Some(("gradle", Handler::GradleBuild)),
        "version" | "version.txt" | ".version" => Some(("plain", Handler::Plain)),
        _ => match extension {
            "csproj" | "fsproj" | "vbproj" | "nuspec" => Some(("dotnet", Handler::Dotnet)),
            "gemspec" | "podspec" | "nimble" => Some(("ruby", Handler::Ruby)),
            "cabal" => Some(("cabal", Handler::Cabal)),
            "exs" if lower == "mix.exs" => Some(("elixir", Handler::Ruby)),
            _ => None,
        },
    }
}

fn is_changelog(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "changelog.md"
            | "changelog"
            | "changes.md"
            | "changes"
            | "history.md"
            | "history"
            | "news.md"
            | "news"
            | "releases.md"
    )
}

fn cargo_lock_package(lock_path: &Path) -> Option<String> {
    let toml_path = lock_path.parent()?.join("Cargo.toml");
    let text = read_text(&toml_path)?;
    find_toml_value(&text, "package", "name").map(|(value, _, _)| value)
}

fn kind_priority(kind: &str) -> u8 {
    match kind {
        "npm" => 0,
        "tauri" => 1,
        "cargo" => 2,
        "python" => 3,
        "composer" => 4,
        "pubspec" => 5,
        "dotnet" => 6,
        "gradle" => 7,
        "ruby" | "elixir" => 8,
        "helm" => 9,
        "cabal" => 10,
        "plain" => 11,
        _ => 12,
    }
}

fn detected_current(known: &[FileRef]) -> (Option<String>, Vec<ReleaseWarning>) {
    let mut found: Vec<(u8, String, String)> = Vec::new();
    for file in known {
        if file.kind == "cargoLock" {
            continue;
        }
        let Some(text) = read_text(&file.abs) else {
            continue;
        };
        if let Some((current, _)) = find_current(file, &text) {
            found.push((kind_priority(file.kind), file.rel.clone(), current));
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)));

    let current = found.first().map(|entry| entry.2.clone());
    let mut warnings = Vec::new();
    let unique: BTreeSet<&str> = found.iter().map(|entry| entry.2.as_str()).collect();
    if unique.len() > 1 {
        let detail = found
            .iter()
            .take(6)
            .map(|entry| format!("{} = {}", entry.1, entry.2))
            .collect::<Vec<_>>()
            .join(", ");
        warnings.push(ReleaseWarning {
            code: "versionsDiffer".into(),
            detail: Some(detail),
        });
    }
    (current, warnings)
}

// ---------------------------------------------------------------------------
// Planning
// ---------------------------------------------------------------------------

fn plan_changes(
    discovered: &Discovered,
    target: &str,
    date: &str,
    include_other: bool,
    current: Option<&str>,
) -> (Vec<PlannedChange>, Vec<ReleaseWarning>) {
    let mut changes: Vec<PlannedChange> = Vec::new();
    let mut warnings: Vec<ReleaseWarning> = Vec::new();

    for file in &discovered.known {
        let Some(text) = read_text(&file.abs) else {
            continue;
        };
        let Some(edit) = plan_file(file, &text, target) else {
            continue;
        };
        let matches_current = current
            .map(|value| edit.current.trim() == value.trim())
            .unwrap_or(true);
        changes.push(PlannedChange {
            rel: file.rel.clone(),
            abs: file.abs.clone(),
            kind: file.kind,
            current: edit.current,
            content: edit.content,
            count: edit.count,
            samples: edit.samples,
            selected: matches_current,
            note: if !matches_current {
                Some("differentVersion")
            } else if file.kind == "cargoLock" {
                Some("generated")
            } else {
                None
            },
        });
    }

    if let Some((rel, abs)) = &discovered.changelog {
        if let Some(text) = read_text(abs) {
            match plan_changelog(&text, target, date) {
                Some(edit) => changes.push(PlannedChange {
                    rel: rel.clone(),
                    abs: abs.clone(),
                    kind: "changelog",
                    current: edit.current,
                    content: edit.content,
                    count: edit.count,
                    samples: edit.samples,
                    selected: true,
                    note: None,
                }),
                None => warnings.push(ReleaseWarning {
                    code: "noUnreleased".into(),
                    detail: Some(rel.clone()),
                }),
            }
        }
    }

    if include_other {
        if let Some(current) = current {
            changes.extend(plan_other(discovered, current, target));
        }
    }

    (changes, warnings)
}

fn plan_file(file: &FileRef, text: &str, target: &str) -> Option<FileEdit> {
    let (current, ranges) = find_current(file, text)?;
    if ranges.is_empty() {
        return None;
    }
    let replacement = match &file.handler {
        Handler::Yaml { keep_build: true } => {
            if !target.contains('+') {
                match current.split_once('+') {
                    Some((_, build)) => format!("{target}+{build}"),
                    None => target.to_string(),
                }
            } else {
                target.to_string()
            }
        }
        _ => target.to_string(),
    };
    if current.trim() == replacement.trim() {
        return None;
    }
    let content = replace_ranges(text, &ranges, &replacement);
    let samples = ranges
        .iter()
        .take(3)
        .map(|(start, _)| sample_at(text, &content, *start))
        .collect();
    Some(FileEdit {
        current,
        content,
        count: ranges.len() as u32,
        samples,
    })
}

fn plan_changelog(text: &str, target: &str, date: &str) -> Option<FileEdit> {
    let (start, end, hashes, bracketed, line) = find_changelog_heading(text)?;
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let released = if bracketed {
        format!("{hashes} [{target}] — {date}")
    } else {
        format!("{hashes} {target} — {date}")
    };
    let replacement = format!("{hashes} Unreleased{newline}{newline}{released}");
    let content = format!("{}{replacement}{}", &text[..start], &text[end..]);
    let before = line_at(text, line);
    Some(FileEdit {
        current: "Unreleased".into(),
        content,
        count: 1,
        samples: vec![ReleaseSample {
            line,
            before,
            after: released,
        }],
    })
}

fn plan_other(discovered: &Discovered, current: &str, target: &str) -> Vec<PlannedChange> {
    let known: BTreeSet<&str> = discovered
        .known
        .iter()
        .map(|file| file.rel.as_str())
        .collect();
    let changelog = discovered.changelog.as_ref().map(|(rel, _)| rel.as_str());
    let mut changes = Vec::new();
    let mut reads = 0usize;

    for (rel, abs) in &discovered.files {
        if changes.len() >= MAX_OTHER_CHANGES || reads >= MAX_OTHER_READS {
            break;
        }
        if known.contains(rel.as_str()) || changelog == Some(rel.as_str()) || !other_candidate(rel)
        {
            continue;
        }
        let Some(text) = read_text_limited(abs, MAX_OTHER_BYTES) else {
            continue;
        };
        reads += 1;
        let ranges = find_literal_versions(&text, current);
        if ranges.is_empty() {
            continue;
        }
        let content = replace_ranges(&text, &ranges, target);
        let samples = ranges
            .iter()
            .take(3)
            .map(|(start, _)| sample_at(&text, &content, *start))
            .collect();
        changes.push(PlannedChange {
            rel: rel.clone(),
            abs: abs.clone(),
            kind: "other",
            current: current.to_string(),
            content,
            count: ranges.len() as u32,
            samples,
            selected: false,
            note: Some("otherMatches"),
        });
    }
    changes
}

fn other_candidate(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    if is_changelog(name) {
        return false;
    }
    const SKIP: &[&str] = &[
        "package-lock.json",
        "yarn.lock",
        "pnpm-lock.yaml",
        "poetry.lock",
        "gemfile.lock",
        "composer.lock",
        "pubspec.lock",
        "mix.lock",
        "go.sum",
        "pipfile.lock",
        "flake.lock",
        "cargo.lock",
    ];
    !SKIP.contains(&name)
        && !lower.ends_with(".lock")
        && !lower.ends_with(".min.js")
        && !lower.ends_with(".map")
}

// ---------------------------------------------------------------------------
// Version field finders
// ---------------------------------------------------------------------------

fn find_current(file: &FileRef, text: &str) -> Option<(String, Vec<(usize, usize)>)> {
    let found = match &file.handler {
        Handler::Json => find_json_top_level_string(text, "version"),
        Handler::Toml(sections) => sections
            .iter()
            .find_map(|section| find_toml_value(text, section, "version")),
        Handler::CargoLock => {
            let package = file.extra.as_deref()?;
            find_cargo_lock_version(text, package)
        }
        Handler::Ini(section) => find_ini_value(text, section, "version"),
        Handler::SetupPy => find_keyword_value(text, &["version"]),
        Handler::Yaml { .. } => find_yaml_value(text),
        Handler::Dotnet => find_dotnet_version(text),
        Handler::GradleProperties => find_gradle_properties(text),
        Handler::GradleBuild => find_gradle_build(text),
        Handler::Ruby => find_keyword_value(
            text,
            &["s.version", "spec.version", "pkg.version", "version"],
        ),
        Handler::Cabal => find_top_level_colon(text, "version"),
        Handler::Plain => find_plain_version(text),
    }?;
    Some((found.0, vec![(found.1, found.2)]))
}

fn find_json_top_level_string(text: &str, key: &str) -> Option<(String, usize, usize)> {
    let bytes = text.as_bytes();
    let mut index = 0;
    while index < bytes.len() && bytes[index].is_ascii_whitespace() {
        index += 1;
    }
    if bytes.get(index) != Some(&b'{') {
        return None;
    }
    index += 1;
    let mut depth = 1usize;

    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                let (name, after_name) = parse_json_string(text, index)?;
                index = after_name;
                if depth == 1 {
                    let mut cursor = index;
                    while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                        cursor += 1;
                    }
                    if bytes.get(cursor) == Some(&b':') {
                        cursor += 1;
                        while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                            cursor += 1;
                        }
                        if bytes.get(cursor) == Some(&b'"') {
                            let (value, after_value) = parse_json_string(text, cursor)?;
                            if name == key {
                                return Some((value.to_string(), cursor + 1, after_value - 1));
                            }
                            index = after_value;
                        }
                    }
                }
            }
            b'{' | b'[' => {
                depth += 1;
                index += 1;
            }
            b'}' | b']' => {
                depth = depth.saturating_sub(1);
                index += 1;
                if depth == 0 {
                    break;
                }
            }
            _ => index += 1,
        }
    }
    None
}

fn parse_json_string(text: &str, start: usize) -> Option<(&str, usize)> {
    let bytes = text.as_bytes();
    if bytes.get(start) != Some(&b'"') {
        return None;
    }
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'"' => return Some((&text[start + 1..index], index + 1)),
            _ => index += 1,
        }
    }
    None
}

fn find_toml_value(text: &str, section: &str, key: &str) -> Option<(String, usize, usize)> {
    let mut in_section = false;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line_body(line);
        let trimmed = body.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let name = trimmed[1..trimmed.len() - 1].trim();
            in_section = name == section;
            continue;
        }
        if !in_section || trimmed.starts_with('#') {
            continue;
        }
        if let Some((found_key, value, value_start, value_end)) =
            parse_equals_assignment(body, start)
        {
            if found_key == key {
                return Some((value, value_start, value_end));
            }
        }
    }
    None
}

fn parse_equals_assignment(line: &str, line_start: usize) -> Option<(&str, String, usize, usize)> {
    let equals = line.find('=')?;
    let key = line[..equals].trim();
    if key.is_empty() {
        return None;
    }
    let bytes = line.as_bytes();
    let mut pos = equals + 1;
    while pos < bytes.len() && bytes[pos].is_ascii_whitespace() {
        pos += 1;
    }
    let quote = *bytes.get(pos)?;
    if quote == b'"' || quote == b'\'' {
        let value_start = pos + 1;
        let mut index = value_start;
        while index < bytes.len() {
            if bytes[index] == b'\\' && quote == b'"' {
                index += 2;
            } else if bytes[index] == quote {
                return Some((
                    key,
                    line[value_start..index].to_string(),
                    line_start + value_start,
                    line_start + index,
                ));
            } else {
                index += 1;
            }
        }
        return None;
    }
    let mut index = pos;
    while index < bytes.len() && !bytes[index].is_ascii_whitespace() && bytes[index] != b'#' {
        index += 1;
    }
    if index == pos {
        return None;
    }
    Some((
        key,
        line[pos..index].to_string(),
        line_start + pos,
        line_start + index,
    ))
}

fn find_ini_value(text: &str, section: &str, key: &str) -> Option<(String, usize, usize)> {
    let mut in_section = false;
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line_body(line);
        let trimmed = body.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let name = trimmed[1..trimmed.len() - 1].trim();
            in_section = name == section;
            continue;
        }
        if !in_section || trimmed.starts_with('#') || trimmed.starts_with(';') {
            continue;
        }
        if let Some((found_key, value, value_start, value_end)) =
            parse_equals_assignment(body, start)
        {
            if found_key == key {
                return Some((value, value_start, value_end));
            }
        }
    }
    None
}

fn find_keyword_value(text: &str, keys: &[&str]) -> Option<(String, usize, usize)> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line_body(line);
        let trimmed = body.trim_start();
        let indent = body.len() - trimmed.len();
        for key in keys {
            if let Some((value, value_start, value_end)) = parse_keyword_quoted(trimmed, key) {
                return Some((
                    value,
                    start + indent + value_start,
                    start + indent + value_end,
                ));
            }
        }
    }
    None
}

fn parse_keyword_quoted(text: &str, key: &str) -> Option<(String, usize, usize)> {
    let rest = text.strip_prefix(key)?;
    if let Some(next) = rest.chars().next() {
        if next.is_ascii_alphanumeric() || matches!(next, '_' | '.') {
            return None;
        }
    }
    let bytes = text.as_bytes();
    let mut pos = key.len();
    skip_whitespace(bytes, &mut pos);
    if matches!(bytes.get(pos), Some(b'=') | Some(b':')) {
        pos += 1;
        skip_whitespace(bytes, &mut pos);
    }
    let quote = *bytes.get(pos)?;
    if quote != b'"' && quote != b'\'' {
        return None;
    }
    let value_start = pos + 1;
    let mut index = value_start;
    while index < bytes.len() && bytes[index] != quote {
        index += 1;
    }
    if index >= bytes.len() {
        return None;
    }
    Some((text[value_start..index].to_string(), value_start, index))
}

fn skip_whitespace(bytes: &[u8], pos: &mut usize) {
    while *pos < bytes.len() && bytes[*pos].is_ascii_whitespace() {
        *pos += 1;
    }
}

fn find_yaml_value(text: &str) -> Option<(String, usize, usize)> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line_body(line);
        if body.starts_with(char::is_whitespace) {
            continue;
        }
        if let Some(found) = parse_top_level_colon(body, start, "version") {
            return Some(found);
        }
    }
    None
}

fn find_top_level_colon(text: &str, key: &str) -> Option<(String, usize, usize)> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line_body(line);
        if body.starts_with(char::is_whitespace) {
            continue;
        }
        if let Some(found) = parse_top_level_colon(body, start, key) {
            return Some(found);
        }
    }
    None
}

fn parse_top_level_colon(
    body: &str,
    line_start: usize,
    key: &str,
) -> Option<(String, usize, usize)> {
    let rest = body.strip_prefix(key)?;
    let rest = rest.trim_start();
    let after = rest.strip_prefix(':')?;
    let leading = after.len() - after.trim_start().len();
    let value = after.trim();
    if value.is_empty() {
        return None;
    }
    let value_start = line_start + body.len() - after.len() + leading;
    let (value, value_start) = strip_quotes(value, value_start);
    Some((value.to_string(), value_start, value_start + value.len()))
}

fn find_dotnet_version(text: &str) -> Option<(String, usize, usize)> {
    let lower = text.to_ascii_lowercase();
    for tag in ["version", "versionprefix", "packageversion"] {
        let open = format!("<{tag}>");
        if let Some(position) = lower.find(&open) {
            let value_start = position + open.len();
            let close = format!("</{tag}>");
            if let Some(relative) = lower[value_start..].find(&close) {
                let value_end = value_start + relative;
                let raw = &text[value_start..value_end];
                let trimmed = raw.trim();
                let leading = raw.len() - raw.trim_start().len();
                return Some((
                    trimmed.to_string(),
                    value_start + leading,
                    value_start + leading + trimmed.len(),
                ));
            }
        }
    }
    None
}

fn find_gradle_properties(text: &str) -> Option<(String, usize, usize)> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line_body(line);
        if body.starts_with(char::is_whitespace) {
            continue;
        }
        if let Some((key, value, value_start, value_end)) = parse_equals_assignment(body, start) {
            if key == "version" {
                return Some((value, value_start, value_end));
            }
        }
    }
    None
}

fn find_gradle_build(text: &str) -> Option<(String, usize, usize)> {
    let mut offset = 0;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line_body(line);
        if body.starts_with(char::is_whitespace) {
            continue;
        }
        if let Some((value, value_start, value_end)) = parse_keyword_quoted(body, "version") {
            return Some((value, start + value_start, start + value_end));
        }
    }
    None
}

fn find_plain_version(text: &str) -> Option<(String, usize, usize)> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let prefix = if trimmed.starts_with('v') || trimmed.starts_with('V') {
        1
    } else {
        0
    };
    let core = &trimmed[prefix..];
    parse_core(core)?;
    let start = text.find(trimmed)? + prefix;
    Some((core.to_string(), start, start + core.len()))
}

fn find_cargo_lock_version(text: &str, package: &str) -> Option<(String, usize, usize)> {
    let mut offset = 0;
    let mut found_name = false;
    for line in text.split_inclusive('\n') {
        let start = offset;
        offset += line.len();
        let body = line_body(line);
        if body.trim() == "[[package]]" {
            found_name = false;
            continue;
        }
        if let Some((key, value, value_start, value_end)) = parse_equals_assignment(body, start) {
            if !found_name {
                if key == "name" && value == package {
                    found_name = true;
                }
            } else if key == "version" {
                return Some((value, value_start, value_end));
            }
        }
    }
    None
}

fn strip_quotes(value: &str, start: usize) -> (&str, usize) {
    if value.len() >= 2 {
        let bytes = value.as_bytes();
        let first = bytes[0];
        let last = bytes[value.len() - 1];
        if (first == b'"' || first == b'\'') && first == last {
            return (&value[1..value.len() - 1], start + 1);
        }
    }
    (value, start)
}

// ---------------------------------------------------------------------------
// Literal replacement for files we do not know
// ---------------------------------------------------------------------------

fn find_literal_versions(text: &str, current: &str) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    if current.is_empty() {
        return ranges;
    }
    let mut cursor = 0;
    while let Some(relative) = text[cursor..].find(current) {
        let start = cursor + relative;
        let end = start + current.len();
        let before = text[..start].chars().next_back();
        let after = text[end..].chars().next();
        let before_ok = match before {
            None => true,
            Some(character) if !is_version_char(character) => true,
            Some(character) if character == 'v' || character == 'V' => text[..start - 1]
                .chars()
                .next_back()
                .map(|previous| !is_version_char(previous))
                .unwrap_or(true),
            _ => false,
        };
        let after_ok = after
            .map(|character| !is_version_char(character))
            .unwrap_or(true);
        if before_ok && after_ok {
            ranges.push((start, end));
            cursor = end;
        } else {
            cursor = start + 1;
        }
    }
    ranges
}

fn is_version_char(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '+' | '_')
}

// ---------------------------------------------------------------------------
// Version helpers
// ---------------------------------------------------------------------------

fn normalize_version(value: &str) -> Result<String, String> {
    let value = value.trim();
    let value = value
        .strip_prefix('v')
        .or_else(|| value.strip_prefix('V'))
        .unwrap_or(value);
    if value.is_empty() || value.len() > 64 {
        return Err("enter a version like 1.2.3".into());
    }
    if value
        .chars()
        .any(|character| character.is_whitespace() || matches!(character, '/' | '\\' | ':'))
    {
        return Err("the version contains characters that are not allowed".into());
    }
    let core = value.split(['-', '+']).next().unwrap_or(value);
    let parts: Vec<&str> = core.split('.').collect();
    if parts.len() != 3
        || parts.iter().any(|part| {
            part.is_empty() || !part.chars().all(|character| character.is_ascii_digit())
        })
    {
        return Err("enter a version like 1.2.3".into());
    }
    if let Some(index) = value.find(['-', '+']) {
        if value[index + 1..].chars().any(|character| {
            !(character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '+'))
        }) {
            return Err("the version suffix contains characters that are not allowed".into());
        }
    }
    Ok(value.to_string())
}

fn parse_core(value: &str) -> Option<(u64, u64, u64)> {
    let value = value.trim();
    let value = value
        .strip_prefix('v')
        .or_else(|| value.strip_prefix('V'))
        .unwrap_or(value);
    let core = value.split(['-', '+']).next()?;
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next()?.parse().ok()?;
    let patch = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

fn version_suggestions(current: &str) -> Option<VersionSuggestions> {
    let (major, minor, patch) = parse_core(current)?;
    Some(VersionSuggestions {
        patch: format!("{major}.{minor}.{}", patch + 1),
        minor: format!("{major}.{}.0", minor + 1),
        major: format!("{}.0.0", major + 1),
    })
}

fn validate_target(target: &str, current: Option<&str>) -> Result<(), String> {
    let target_core = parse_core(target).ok_or_else(|| "enter a version like 1.2.3".to_string())?;
    if let Some(current) = current {
        if let Some(current_core) = parse_core(current) {
            if target_core < current_core {
                return Err("the new version must be higher than the current version".into());
            }
            if target_core == current_core && target == current.trim() {
                return Err("the new version is the same as the current version".into());
            }
        }
    }
    Ok(())
}

fn validate_date(date: &str) -> Result<(), String> {
    let mut parts = date.split('-');
    let year = parts.next().and_then(|part| part.parse::<u32>().ok());
    let month = parts.next().and_then(|part| part.parse::<u32>().ok());
    let day = parts.next().and_then(|part| part.parse::<u32>().ok());
    if parts.next().is_some() || year.is_none() || month.is_none() || day.is_none() {
        return Err("use a release date like 2026-12-11".into());
    }
    let month = month.unwrap();
    let day = day.unwrap();
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err("use a release date like 2026-12-11".into());
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Text helpers
// ---------------------------------------------------------------------------

fn replace_ranges(text: &str, ranges: &[(usize, usize)], replacement: &str) -> String {
    let mut sorted: Vec<(usize, usize)> = ranges.to_vec();
    sorted.sort_by_key(|(start, _)| *start);
    let mut output = String::with_capacity(text.len());
    let mut cursor = 0;
    for (start, end) in sorted {
        if start < cursor || end > text.len() || start > end {
            continue;
        }
        output.push_str(&text[cursor..start]);
        output.push_str(replacement);
        cursor = end;
    }
    output.push_str(&text[cursor..]);
    output
}

fn sample_at(text: &str, new_text: &str, offset: usize) -> ReleaseSample {
    let line = line_number(text, offset);
    ReleaseSample {
        line,
        before: line_at(text, line),
        after: line_at(new_text, line),
    }
}

fn line_number(text: &str, offset: usize) -> u32 {
    text.as_bytes()[..offset.min(text.len())]
        .iter()
        .filter(|byte| **byte == b'\n')
        .count() as u32
        + 1
}

fn line_at(text: &str, line: u32) -> String {
    text.lines()
        .nth(line.saturating_sub(1) as usize)
        .unwrap_or("")
        .trim()
        .to_string()
}

fn line_body(line: &str) -> &str {
    line.trim_end_matches(['\r', '\n'])
}

fn read_text(path: &Path) -> Option<String> {
    read_text_limited(path, MAX_KNOWN_BYTES)
}

fn read_text_limited(path: &Path, limit: u64) -> Option<String> {
    let metadata = fs::metadata(path).ok()?;
    if !metadata.is_file() || metadata.len() > limit {
        return None;
    }
    let bytes = fs::read(path).ok()?;
    String::from_utf8(bytes).ok()
}

fn find_changelog_heading(text: &str) -> Option<(usize, usize, String, bool, u32)> {
    let mut offset = 0;
    for (line_number, line) in (1u32..).zip(text.split_inclusive('\n')) {
        let body = line_body(line);
        let trimmed = body.trim();
        if trimmed.starts_with('#') {
            let hashes = trimmed
                .chars()
                .take_while(|character| *character == '#')
                .count();
            let rest = trimmed[hashes..].trim();
            let (bracketed, name) = if rest.starts_with('[') && rest.ends_with(']') {
                (true, &rest[1..rest.len() - 1])
            } else {
                (false, rest)
            };
            if name.eq_ignore_ascii_case("unreleased") {
                let start = offset + (body.len() - body.trim_start().len());
                let end = start + trimmed.len();
                return Some((
                    start,
                    end,
                    trimmed[..hashes].to_string(),
                    bracketed,
                    line_number,
                ));
            }
        }
        offset += line.len();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(root: &Path, path: &str, content: &str) {
        let path = root.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    fn read(root: &Path, path: &str) -> String {
        fs::read_to_string(root.join(path)).unwrap()
    }

    #[test]
    fn finds_the_top_level_json_version_only() {
        let text = r#"{
  "name": "demo",
  "version": "1.2.3",
  "dependencies": { "version": "9.9.9" }
}"#;
        let (value, start, end) = find_json_top_level_string(text, "version").unwrap();
        assert_eq!(value, "1.2.3");
        assert_eq!(&text[start..end], "1.2.3");
    }

    #[test]
    fn finds_cargo_package_version() {
        let text =
            "[package]\nname = \"demo\"\nversion = \"0.4.1\"\n\n[dependencies]\nversion = \"9\"\n";
        let (value, start, end) = find_toml_value(text, "package", "version").unwrap();
        assert_eq!(value, "0.4.1");
        assert_eq!(&text[start..end], "0.4.1");
    }

    #[test]
    fn finds_pubspec_version_and_keeps_the_build_suffix() {
        let text = "name: demo\nversion: 1.2.3+7\n";
        let file = FileRef {
            rel: "pubspec.yaml".into(),
            abs: PathBuf::from("pubspec.yaml"),
            kind: "pubspec",
            handler: Handler::Yaml { keep_build: true },
            extra: None,
        };
        let edit = plan_file(&file, text, "1.2.4").unwrap();
        assert!(edit.content.contains("version: 1.2.4+7"));
    }

    #[test]
    fn finds_dotnet_version() {
        let text = "<Project><PropertyGroup><Version>2.0.0</Version></PropertyGroup></Project>";
        let (value, start, end) = find_dotnet_version(text).unwrap();
        assert_eq!(value, "2.0.0");
        assert_eq!(&text[start..end], "2.0.0");
    }

    #[test]
    fn turns_unreleased_into_a_release_and_keeps_an_empty_unreleased() {
        let text = "# Changelog\n\n## Unreleased\n\n### Added\n\n- Something\n";
        let edit = plan_changelog(text, "0.3.0", "2026-12-11").unwrap();
        assert!(edit
            .content
            .contains("## Unreleased\n\n## 0.3.0 — 2026-12-11"));
        assert!(edit.content.contains("### Added"));
    }

    #[test]
    fn literal_replacement_respects_version_boundaries() {
        let text = "v1.2.3, 1.2.3, 11.2.3, 1.2.30, 1.2.3-beta";
        let ranges = find_literal_versions(text, "1.2.3");
        assert_eq!(ranges.len(), 2);
        let output = replace_ranges(text, &ranges, "1.2.4");
        assert_eq!(output, "v1.2.4, 1.2.4, 11.2.3, 1.2.30, 1.2.3-beta");
    }

    #[tokio::test]
    async fn previews_and_applies_a_generic_repository() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "package.json",
            "{\n  \"version\": \"1.0.0\"\n}\n",
        );
        write(dir.path(), "CHANGELOG.md", "## Unreleased\n\n- Work\n");
        write(
            dir.path(),
            "docs/install.md",
            "Install version 1.0.0 now.\n",
        );

        let root = dir.path().to_string_lossy().to_string();
        let preview = preview(&root, None, None, "2026-12-11", true)
            .await
            .unwrap();
        assert_eq!(preview.current_version.as_deref(), Some("1.0.0"));
        assert_eq!(preview.detected_version.as_deref(), Some("1.0.0"));
        assert_eq!(preview.version, "1.0.1");
        assert!(preview
            .changes
            .iter()
            .any(|change| change.path == "package.json"));
        assert!(preview
            .changes
            .iter()
            .any(|change| change.path == "docs/install.md" && !change.selected));

        let applied = apply(&root, None, "1.0.1", "2026-12-11", &["package.json".into()])
            .await
            .unwrap();
        assert_eq!(applied, vec!["package.json"]);
        assert!(read(dir.path(), "package.json").contains("\"1.0.1\""));
        assert!(read(dir.path(), "docs/install.md").contains("1.0.0"));
    }

    #[test]
    fn finds_python_project_version() {
        let text = "[project]\nname = \"demo\"\nversion = \"0.1.0\"\n";
        let (value, start, end) = find_toml_value(text, "project", "version").unwrap();
        assert_eq!(value, "0.1.0");
        assert_eq!(&text[start..end], "0.1.0");
    }

    #[tokio::test]
    async fn updates_cargo_manifest_and_lock() {
        let dir = tempfile::tempdir().unwrap();
        write(
            dir.path(),
            "Cargo.toml",
            "[package]\nname = \"demo\"\nversion = \"0.1.0\"\n",
        );
        write(
            dir.path(),
            "Cargo.lock",
            "[[package]]\nname = \"demo\"\nversion = \"0.1.0\"\n\n[[package]]\nname = \"other\"\nversion = \"9.9.9\"\n",
        );
        let root = dir.path().to_string_lossy().to_string();
        let preview = preview(&root, None, Some("0.1.1"), "2026-12-11", false)
            .await
            .unwrap();
        assert!(preview
            .changes
            .iter()
            .any(|change| change.path == "Cargo.toml"));
        assert!(preview
            .changes
            .iter()
            .any(|change| change.path == "Cargo.lock"));

        let applied = apply(
            &root,
            None,
            "0.1.1",
            "2026-12-11",
            &["Cargo.toml".into(), "Cargo.lock".into()],
        )
        .await
        .unwrap();
        assert_eq!(applied.len(), 2);
        assert!(read(dir.path(), "Cargo.toml").contains("version = \"0.1.1\""));
        let lock = read(dir.path(), "Cargo.lock");
        assert!(lock.contains("name = \"demo\"\nversion = \"0.1.1\""));
        assert!(lock.contains("name = \"other\"\nversion = \"9.9.9\""));
    }

    #[test]
    fn preserves_brackets_in_changelog_heading() {
        let text = "# Changelog\n\n## [Unreleased]\n\n- Work\n";
        let edit = plan_changelog(text, "2.0.0", "2026-12-11").unwrap();
        assert!(edit.content.contains("## [2.0.0] — 2026-12-11"));
    }

    #[test]
    fn keeps_crlf_in_changelog() {
        let text = "## Unreleased\r\n\r\n- Work\r\n";
        let edit = plan_changelog(text, "1.0.0", "2026-12-11").unwrap();
        assert!(edit.content.contains("\r\n\r\n## 1.0.0 — 2026-12-11\r\n"));
    }

    #[tokio::test]
    async fn warns_when_no_version_file_exists() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "README.md", "hello\n");
        let root = dir.path().to_string_lossy().to_string();
        let preview = preview(&root, None, None, "2026-12-11", false)
            .await
            .unwrap();
        assert!(preview.version.is_empty());
        assert!(preview.detected_version.is_none());
        assert!(preview
            .warnings
            .iter()
            .any(|warning| warning.code == "noVersion"));
    }

    #[tokio::test]
    async fn rejects_an_invalid_date() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "package.json", "{\"version\": \"1.0.0\"}");
        let root = dir.path().to_string_lossy().to_string();
        assert!(preview(&root, None, Some("1.0.1"), "2026-13-01", false)
            .await
            .is_err());
    }

    #[tokio::test]
    async fn leaves_a_manifest_with_another_version_unselected() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "package.json", "{\"version\": \"1.0.0\"}");
        write(
            dir.path(),
            "packages/old/package.json",
            "{\"version\": \"0.9.0\"}",
        );
        let root = dir.path().to_string_lossy().to_string();
        let preview = preview(&root, None, Some("1.0.1"), "2026-12-11", false)
            .await
            .unwrap();
        let root_manifest = preview
            .changes
            .iter()
            .find(|change| change.path == "package.json")
            .unwrap();
        let old_manifest = preview
            .changes
            .iter()
            .find(|change| change.path == "packages/old/package.json")
            .unwrap();
        assert!(root_manifest.selected);
        assert!(!old_manifest.selected);
        assert_eq!(old_manifest.note.as_deref(), Some("differentVersion"));
    }

    #[tokio::test]
    async fn respects_the_project_gitignore() {
        let git_available = std::process::Command::new("git")
            .arg("--version")
            .output()
            .map(|output| output.status.success())
            .unwrap_or(false);
        if !git_available {
            return;
        }

        let dir = tempfile::tempdir().unwrap();
        let status = std::process::Command::new("git")
            .args(["init", "-q"])
            .current_dir(dir.path())
            .status()
            .unwrap();
        assert!(status.success());

        write(dir.path(), ".gitignore", "ignored/\n");
        write(dir.path(), "package.json", "{\"version\": \"1.0.0\"}");
        write(
            dir.path(),
            "ignored/package.json",
            "{\"version\": \"9.9.9\"}",
        );

        let root = dir.path().to_string_lossy().to_string();
        let preview = preview(&root, None, Some("1.0.1"), "2026-12-11", false)
            .await
            .unwrap();
        assert!(preview
            .changes
            .iter()
            .any(|change| change.path == "package.json"));
        assert!(!preview
            .changes
            .iter()
            .any(|change| change.path.starts_with("ignored/")));
    }

    #[tokio::test]
    async fn refuses_a_lower_version() {
        let dir = tempfile::tempdir().unwrap();
        write(dir.path(), "package.json", "{\"version\": \"2.0.0\"}");
        let root = dir.path().to_string_lossy().to_string();
        assert!(preview(&root, None, Some("1.9.9"), "2026-12-11", false)
            .await
            .is_err());
    }
}

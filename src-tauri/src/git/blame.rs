//! Blame.
use super::*;

// ---------------------------------------------------------------------------
// Blame
// ---------------------------------------------------------------------------

const MAX_BLAME_LINES: usize = 3000;

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BlameLine {
    pub oid: String,
    pub short_oid: String,
    pub author: String,
    pub author_time: u64,
    pub summary: String,
    pub line_no: u32,
    pub content: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct BlameResult {
    pub path: String,
    pub revision: Option<String>,
    pub lines: Vec<BlameLine>,
    pub truncated: bool,
    pub binary: bool,
}

pub fn parse_blame(out: &str, path: String, revision: Option<String>) -> BlameResult {
    let mut lines: Vec<BlameLine> = Vec::new();
    let mut pending: Option<(String, u32)> = None;
    let mut author = String::new();
    let mut author_time: u64 = 0;
    let mut summary = String::new();

    for line in out.lines() {
        if let Some((oid, line_no)) = pending.take() {
            if let Some(content) = line.strip_prefix('\t') {
                lines.push(BlameLine {
                    short_oid: oid.chars().take(7).collect(),
                    oid,
                    author: author.clone(),
                    author_time,
                    summary: summary.clone(),
                    line_no,
                    content: content.to_string(),
                });
                continue;
            }
            if let Some(v) = line.strip_prefix("author ") {
                author = v.to_string();
            } else if let Some(v) = line.strip_prefix("author-time ") {
                author_time = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("summary ") {
                summary = v.to_string();
            }
            pending = Some((oid, line_no));
            continue;
        }

        let mut parts = line.split(' ');
        let oid = parts.next().unwrap_or("");
        if oid.len() == 40 && oid.chars().all(|c| c.is_ascii_hexdigit()) {
            let _orig = parts.next();
            if let Some(final_no) = parts.next().and_then(|v| v.parse::<u32>().ok()) {
                pending = Some((oid.to_string(), final_no));
                author.clear();
                author_time = 0;
                summary.clear();
            }
        }
    }

    let truncated = lines.len() > MAX_BLAME_LINES;
    lines.truncate(MAX_BLAME_LINES);
    BlameResult {
        path,
        revision,
        lines,
        truncated,
        binary: false,
    }
}

pub async fn blame(root: &str, path: &str, rev: Option<String>) -> GResult<BlameResult> {
    let rel = safe_rel_path(path)?;
    let full = Path::new(root).join(&rel);
    if !full.exists() {
        return msg(format!("file not found: {rel}"));
    }

    if let Ok(sample) = std::fs::read(&full) {
        if sample.iter().take(8000).any(|b| *b == 0) {
            return Ok(BlameResult {
                path: rel,
                revision: rev,
                lines: Vec::new(),
                truncated: false,
                binary: true,
            });
        }
    }

    let range = format!("1,{}", MAX_BLAME_LINES + 1);
    let mut args: Vec<String> = vec![
        "blame".into(),
        "-L".into(),
        range,
        "--line-porcelain".into(),
        "--".into(),
    ];
    let mut revision = None;
    if let Some(r) = rev.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        validate_rev_arg(r)?;
        revision = Some(r.to_string());
        let path_arg = args.pop().unwrap_or_else(|| "--".into());
        args.push(r.to_string());
        args.push(path_arg);
    }
    args.push(rel.clone());

    let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let out = run_ok(root, &refs).await?;
    Ok(parse_blame(&out, rel, revision))
}

use crate::types::{CollectedSource, LineRange, MAX_FILES, MAX_SOURCE_BYTES, SECRET_VARS};
use std::collections::BTreeMap;
use std::error::Error;
use std::io::Read;
use std::process::{Command, Stdio};

const RISK_PATH_MARKERS: [&str; 24] = [
    "auth",
    "login",
    "session",
    "password",
    "token",
    "oauth",
    "permission",
    "policy",
    "admin",
    "upload",
    "crypto",
    "cipher",
    "sql",
    "query",
    "inject",
    "xss",
    "csrf",
    "jwt",
    "secret",
    "credential",
    "payment",
    "billing",
    "middleware",
    "guard",
];

pub fn collect_source(
    repo: &str,
    commit: &str,
    paths: &[String],
) -> Result<CollectedSource, Box<dyn Error>> {
    validate_commit_sha(commit)?;
    if paths.is_empty() || paths.len() > MAX_FILES {
        return Err("select between 1 and 20 source files".into());
    }
    if git_read(repo, &["cat-file", "-t", commit], 16)? != b"commit\n" {
        return Err("the requested SHA must identify a commit".into());
    }

    let mut files = BTreeMap::new();
    let mut remaining = MAX_SOURCE_BYTES;
    for path in paths {
        validate_path(path)?;
        if files.contains_key(path) {
            return Err("source paths must be unique".into());
        }
        let object = format!("{commit}:{path}");
        let bytes = git_read(repo, &["cat-file", "blob", &object], remaining)?;
        remaining -= bytes.len();
        if bytes.contains(&0) {
            return Err("selected source includes a binary file".into());
        }
        files.insert(
            path.clone(),
            String::from_utf8(bytes).map_err(|_| "source must be UTF-8")?,
        );
    }
    Ok(CollectedSource {
        files,
        changed_lines: BTreeMap::new(),
    })
}

pub fn collect_auto_diff(
    repo: &str,
    commit: &str,
    base: &str,
) -> Result<CollectedSource, Box<dyn Error>> {
    validate_commit_sha(commit)?;
    validate_commit_sha(base)?;
    if git_read(repo, &["cat-file", "-t", commit], 16)? != b"commit\n" {
        return Err("the requested SHA must identify a commit".into());
    }
    if git_read(repo, &["cat-file", "-t", base], 16)? != b"commit\n" {
        return Err("the --auto-diff BASE SHA must identify a commit".into());
    }
    let diff = git_read(
        repo,
        &[
            "diff",
            "--no-ext-diff",
            "--name-only",
            "--diff-filter=ACMR",
            base,
            commit,
        ],
        256 * 1024,
    )?;
    let mut candidates: Vec<(i32, String)> = String::from_utf8(diff)
        .map_err(|_| "git diff path list must be UTF-8")?
        .lines()
        .filter(|path| looks_like_source(path))
        .map(|path| (risk_score(path), path.to_owned()))
        .collect();
    candidates.sort_by(|left, right| right.0.cmp(&left.0).then(left.1.cmp(&right.1)));
    if candidates.is_empty() {
        return Err("--auto-diff found no reviewable source files between the commits".into());
    }

    // Read each candidate blob once and keep only UTF-8 text files within the budget.
    let mut files = BTreeMap::new();
    let mut remaining = MAX_SOURCE_BYTES;
    for (_, path) in candidates {
        if files.len() >= MAX_FILES {
            break;
        }
        validate_path(&path)?;
        let object = format!("{commit}:{path}");
        let Ok(bytes) = git_read(repo, &["cat-file", "blob", &object], remaining) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        remaining -= text.len();
        files.insert(path, text);
    }
    if files.is_empty() {
        return Err("--auto-diff could not fit any changed source under the 64 KiB budget".into());
    }

    let selected: Vec<String> = files.keys().cloned().collect();
    let changed_lines = collect_changed_line_ranges(repo, base, commit, &selected)?;
    Ok(CollectedSource {
        files,
        changed_lines,
    })
}

/// Risk-ranked pass over the whole tree at `commit` (not a true unbounded full
/// scan). Selects up to [`MAX_FILES`] source-like paths within [`MAX_SOURCE_BYTES`].
pub fn collect_auto_tree(repo: &str, commit: &str) -> Result<CollectedSource, Box<dyn Error>> {
    validate_commit_sha(commit)?;
    if git_read(repo, &["cat-file", "-t", commit], 16)? != b"commit\n" {
        return Err("the requested SHA must identify a commit".into());
    }
    let listing = git_read(
        repo,
        &["ls-tree", "-r", "--name-only", "-z", commit],
        1024 * 1024,
    )?;
    let mut candidates: Vec<(i32, String)> = listing
        .split(|&byte| byte == 0)
        .filter(|bytes| !bytes.is_empty())
        .filter_map(|bytes| String::from_utf8(bytes.to_vec()).ok())
        .filter(|path| looks_like_source(path) && !looks_like_test_path(path))
        .map(|path| (risk_score(&path), path))
        .collect();
    candidates.sort_by(|left, right| right.0.cmp(&left.0).then(left.1.cmp(&right.1)));
    if candidates.is_empty() {
        return Err("--auto-tree found no reviewable source files at the commit".into());
    }

    let mut files = BTreeMap::new();
    let mut remaining = MAX_SOURCE_BYTES;
    for (_, path) in candidates {
        if files.len() >= MAX_FILES {
            break;
        }
        validate_path(&path)?;
        let object = format!("{commit}:{path}");
        let Ok(bytes) = git_read(repo, &["cat-file", "blob", &object], remaining) else {
            continue;
        };
        if bytes.contains(&0) {
            continue;
        }
        let Ok(text) = String::from_utf8(bytes) else {
            continue;
        };
        remaining -= text.len();
        files.insert(path, text);
    }
    if files.is_empty() {
        return Err("--auto-tree could not fit any source under the 64 KiB input budget".into());
    }
    Ok(CollectedSource {
        files,
        changed_lines: BTreeMap::new(),
    })
}

fn collect_changed_line_ranges(
    repo: &str,
    base: &str,
    commit: &str,
    paths: &[String],
) -> Result<BTreeMap<String, Vec<LineRange>>, Box<dyn Error>> {
    let mut args = vec![
        "diff",
        "--no-ext-diff",
        "-U0",
        "--no-color",
        base,
        commit,
        "--",
    ];
    for path in paths {
        args.push(path.as_str());
    }
    // Cap unified diff inspection at 512 KiB; fall back to empty map if a diff is huge.
    let Ok(raw) = git_read(repo, &args, 512 * 1024) else {
        return Ok(BTreeMap::new());
    };
    let text = String::from_utf8_lossy(&raw);
    Ok(parse_unified_diff_hunks(&text))
}

pub fn parse_unified_diff_hunks(diff: &str) -> BTreeMap<String, Vec<LineRange>> {
    let mut map: BTreeMap<String, Vec<LineRange>> = BTreeMap::new();
    let mut current_path: Option<String> = None;

    for line in diff.lines() {
        if let Some(rest) = line.strip_prefix("+++ b/") {
            current_path = Some(rest.to_owned());
            continue;
        }
        if line == "+++ /dev/null" {
            current_path = None;
            continue;
        }
        if let Some(path) = current_path.as_deref()
            && line.starts_with("@@ ")
            && let Some(range) = parse_hunk_new_range(line)
        {
            let entry = map.entry(path.to_owned()).or_default();
            if let Some(last) = entry.last_mut()
                && range.start <= last.end + 1
            {
                last.end = last.end.max(range.end);
            } else {
                entry.push(range);
            }
        }
    }
    map
}

fn parse_hunk_new_range(header: &str) -> Option<LineRange> {
    // Format: @@ -a,b +start,count @@ ... or @@ -a +start @@
    let plus_pos = header.find('+')?;
    let after_plus = &header[plus_pos + 1..];
    let token = after_plus.split([' ', '@']).next()?;
    let (start_str, count_str) = match token.split_once(',') {
        Some((s, c)) => (s, Some(c)),
        None => (token, None),
    };
    let start: usize = start_str.parse().ok()?;
    let count: usize = match count_str {
        Some(c) => c.parse().ok()?,
        None => 1,
    };
    if start == 0 || count == 0 {
        return None;
    }
    Some(LineRange {
        start,
        end: start + count - 1,
    })
}

pub fn looks_like_source(path: &str) -> bool {
    const EXT: [&str; 18] = [
        ".rs",
        ".php",
        ".py",
        ".ts",
        ".tsx",
        ".js",
        ".jsx",
        ".go",
        ".java",
        ".kt",
        ".cs",
        ".rb",
        ".swift",
        ".scala",
        ".sql",
        ".vue",
        ".blade.php",
        ".twig",
    ];
    let lower = path.to_ascii_lowercase();
    EXT.iter().any(|ext| lower.ends_with(ext))
        && !lower.contains("/vendor/")
        && !lower.contains("/node_modules/")
        && !lower.contains("/target/")
}

pub fn looks_like_test_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    let segments: Vec<&str> = lower.split('/').collect();
    if segments.iter().any(|seg| {
        matches!(
            *seg,
            "e2e"
                | "tests"
                | "test"
                | "spec"
                | "specs"
                | "__tests__"
                | "__mocks__"
                | "fixtures"
                | "testdata"
        )
    }) {
        return true;
    }
    let file = segments.last().copied().unwrap_or("");
    file.contains(".spec.")
        || file.contains(".test.")
        || file.ends_with("test.php")
        || file.ends_with("test.java")
        || file.ends_with("test.kt")
        || file.ends_with("tests.cs")
        || file.ends_with("test.cs")
        || file.ends_with("_test.go")
        || file.ends_with("_test.py")
        || file.ends_with("_test.rs")
        || file.ends_with("_spec.rb")
        || file.starts_with("test_")
}

fn risk_score(path: &str) -> i32 {
    let lower = path.to_ascii_lowercase();
    let mut score = 1;
    for marker in RISK_PATH_MARKERS {
        if lower.contains(marker) {
            score += 3;
        }
    }
    if lower.contains("/routes/") || lower.contains("/controllers/") || lower.contains("/api/") {
        score += 2;
    }
    score
}

pub fn validate_commit_sha(commit: &str) -> Result<(), Box<dyn Error>> {
    if !matches!(commit.len(), 40 | 64)
        || !commit
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err("supply a full lowercase Git commit SHA".into());
    }
    Ok(())
}

pub fn validate_path(path: &str) -> Result<(), Box<dyn Error>> {
    if path.contains(['\\', ':'])
        || path.chars().any(char::is_control)
        || path.split('/').any(|part| matches!(part, "" | "." | ".."))
    {
        return Err("supply normal repository-relative file paths".into());
    }
    Ok(())
}

pub fn git_read(repo: &str, args: &[&str], limit: usize) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut child = Command::new("git")
        .args([
            "-c",
            "safe.directory=*",
            "-c",
            "core.fsmonitor=false",
            "--no-replace-objects",
            "-C",
            repo,
        ])
        .args(args)
        .env("GIT_NO_LAZY_FETCH", "1")
        .env_remove(SECRET_VARS[0])
        .env_remove(SECRET_VARS[1])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let mut bytes = Vec::new();
    let output = child.stdout.take().expect("Git stdout is piped");
    let result = output.take((limit + 1) as u64).read_to_end(&mut bytes);
    let status = child.wait()?;
    result?;
    if bytes.len() > limit {
        return Err("selected source exceeds the 64 KiB input budget".into());
    }
    if !status.success() {
        return Err("Git could not read the requested commit or source blob".into());
    }
    Ok(bytes)
}

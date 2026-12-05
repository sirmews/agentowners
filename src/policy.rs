//! Parsing one `AGENTOWNERS` file (ADR 0002, decision 1).

use globset::{GlobBuilder, GlobSet, GlobSetBuilder};

pub const FILE_NAME: &str = "AGENTOWNERS";

/// A line that contributes skills: a directory line, or a per-file line.
pub struct Line {
    pub line: usize,
    pub skills: Vec<String>,
}

pub struct PolicyFile {
    pub noparent: bool,
    dir_lines: Vec<Line>,
    per_file: Vec<Line>,
    matcher: GlobSet,
}

/// A skill name as the Agent Skills specification defines it: 1 to 64
/// characters of `a-z`, `0-9` and `-`, with no leading, trailing or
/// doubled hyphen (Research 0003, S2).
pub fn valid_id(id: &str) -> bool {
    (1..=64).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && !id.starts_with('-')
        && !id.ends_with('-')
        && !id.contains("--")
}

fn valid_segment(segment: &str) -> bool {
    if segment.is_empty() || segment == "." || segment == ".." {
        return false;
    }
    if !segment
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '*' | '?'))
    {
        return false;
    }
    segment == "**" || !segment.contains("**")
}

fn valid_pattern(pattern: &str) -> bool {
    !pattern.is_empty() && pattern.split('/').all(valid_segment)
}

fn skill_list(line: usize, fields: &[&str]) -> Result<Vec<String>, String> {
    let mut skills: Vec<String> = Vec::new();
    for skill in fields {
        if !valid_id(skill) {
            return Err(format!("line {line}: invalid skill id {skill:?}"));
        }
        if !skills.iter().any(|s| s == skill) {
            skills.push(skill.to_string());
        }
    }
    skills.sort();
    Ok(skills)
}

impl PolicyFile {
    pub fn parse(text: &str) -> Result<Self, String> {
        let mut noparent = false;
        let mut dir_lines = Vec::new();
        let mut per_file = Vec::new();
        let mut builder = GlobSetBuilder::new();
        // Some editors put a byte-order mark at the start of a UTF-8 file.
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        for (idx, raw) in text.lines().enumerate() {
            let line = idx + 1;
            let trimmed = raw.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            let fields: Vec<&str> = raw.split_ascii_whitespace().collect();
            match fields[0] {
                "set" => {
                    if fields != ["set", "noparent"] {
                        return Err(format!("line {line}: expected `set noparent`"));
                    }
                    noparent = true;
                }
                "per-file" => {
                    if fields.len() < 3 {
                        return Err(format!(
                            "line {line}: expected `per-file <pattern> <skill> [<skill> ...]`"
                        ));
                    }
                    let pattern = fields[1];
                    if !valid_pattern(pattern) {
                        return Err(format!("line {line}: invalid pattern {pattern:?}"));
                    }
                    let skills = skill_list(line, &fields[2..])?;
                    let glob = GlobBuilder::new(pattern)
                        .literal_separator(true)
                        .backslash_escape(false)
                        .build()
                        .map_err(|e| format!("line {line}: {e}"))?;
                    builder.add(glob);
                    per_file.push(Line { line, skills });
                }
                _ => dir_lines.push(Line {
                    line,
                    skills: skill_list(line, &fields)?,
                }),
            }
        }
        let matcher = builder.build().map_err(|e| e.to_string())?;
        Ok(PolicyFile {
            noparent,
            dir_lines,
            per_file,
            matcher,
        })
    }

    /// The lines that apply to `relative`, a path relative to this file's
    /// directory: every directory line, then each matching per-file line.
    pub fn lines_for<'a>(&'a self, relative: &str) -> Vec<&'a Line> {
        let mut lines: Vec<&Line> = self.dir_lines.iter().collect();
        let mut matched = self.matcher.matches(relative);
        matched.sort_unstable();
        lines.extend(matched.into_iter().map(|i| &self.per_file[i]));
        lines.sort_by_key(|l| l.line);
        lines
    }
}

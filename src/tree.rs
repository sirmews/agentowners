//! Reading the policy tree and resolving changed paths (ADR 0002, decisions 2 and 3).

use std::collections::{BTreeSet, HashMap};
use std::fs::{self, FileType};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::policy::{FILE_NAME, PolicyFile};

#[derive(Serialize)]
pub struct Resolution {
    paths: Vec<PathRouting>,
    skills: BTreeSet<String>,
    unmatched_paths: Vec<String>,
    policy_changes: Vec<String>,
}

#[cfg(feature = "hooks")]
impl Resolution {
    pub fn skills(&self) -> &BTreeSet<String> {
        &self.skills
    }
}

#[derive(Serialize)]
struct PathRouting {
    path: String,
    skills: BTreeSet<String>,
    sources: Vec<Source>,
}

#[derive(Serialize)]
struct Source {
    file: String,
    line: usize,
    skills: Vec<String>,
}

fn valid_path(path: &str) -> bool {
    if path.is_empty() || path.contains(['\\', ':', '\0']) {
        return false;
    }
    path.split('/')
        .all(|s| !s.is_empty() && s != "." && s != "..")
}

/// The repository-relative path of the policy file in directory `dir`.
fn file_rel(dir: &str) -> String {
    if dir.is_empty() {
        FILE_NAME.to_string()
    } else {
        format!("{dir}/{FILE_NAME}")
    }
}

pub struct Tree {
    root: PathBuf,
    files: HashMap<String, Option<PolicyFile>>,
    listings: HashMap<String, HashMap<String, FileType>>,
}

impl Tree {
    pub fn open(root: &Path) -> Result<Self, String> {
        let meta = fs::metadata(root).map_err(|e| format!("{}: {e}", root.display()))?;
        if !meta.is_dir() {
            return Err(format!("{}: not a directory", root.display()));
        }
        Ok(Tree {
            root: root.to_path_buf(),
            files: HashMap::new(),
            listings: HashMap::new(),
        })
    }

    fn display(&self, rel: &str) -> String {
        self.root.join(rel).display().to_string()
    }

    /// The type of `name` in directory `dir`, matched exactly. Listing the
    /// directory keeps lookups case sensitive on case-insensitive filesystems,
    /// as Git paths are. Entry types do not follow symlinks.
    fn entry(&mut self, dir: &str, name: &str) -> Result<Option<FileType>, String> {
        if !self.listings.contains_key(dir) {
            let abs = self.root.join(dir);
            let mut listing = HashMap::new();
            let entries = fs::read_dir(&abs).map_err(|e| format!("{}: {e}", abs.display()))?;
            for entry in entries {
                let entry = entry.map_err(|e| format!("{}: {e}", abs.display()))?;
                if let Some(entry_name) = entry.file_name().to_str() {
                    let kind = entry
                        .file_type()
                        .map_err(|e| format!("{}: {e}", abs.display()))?;
                    listing.insert(entry_name.to_string(), kind);
                }
            }
            self.listings.insert(dir.to_string(), listing);
        }
        Ok(self.listings[dir].get(name).copied())
    }

    fn read_file(&self, rel: &str, kind: FileType) -> Result<PolicyFile, String> {
        let path = self.root.join(rel);
        if kind.is_symlink() {
            return Err(format!("{}: is a symlink", path.display()));
        }
        if !kind.is_file() {
            return Err(format!("{}: not a regular file", path.display()));
        }
        let text = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        PolicyFile::parse(&text).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The policy file in `dir`, read once and cached.
    fn file(&mut self, dir: &str) -> Result<Option<&PolicyFile>, String> {
        if !self.files.contains_key(dir) {
            let parsed = match self.entry(dir, FILE_NAME)? {
                Some(kind) => Some(self.read_file(&file_rel(dir), kind)?),
                None => None,
            };
            self.files.insert(dir.to_string(), parsed);
        }
        Ok(self.files[dir].as_ref())
    }

    /// The directories whose policy files govern `path`, nearest first.
    /// A symlink is a leaf in a Git tree, so nothing below one is governed
    /// by a policy file inside it.
    fn governing_dirs(&mut self, path: &str) -> Result<Vec<String>, String> {
        let mut dirs = vec![String::new()];
        let segments: Vec<&str> = path.split('/').collect();
        let mut dir = String::new();
        for segment in &segments[..segments.len() - 1] {
            let is_dir = self.entry(&dir, segment)?.is_some_and(|k| k.is_dir());
            if !is_dir {
                break;
            }
            if !dir.is_empty() {
                dir.push('/');
            }
            dir.push_str(segment);
            dirs.push(dir.clone());
        }
        dirs.reverse();
        Ok(dirs)
    }

    fn route(&mut self, path: &str) -> Result<Vec<Source>, String> {
        let mut sources = Vec::new();
        for dir in self.governing_dirs(path)? {
            let Some(file) = self.file(&dir)? else {
                continue;
            };
            let relative = if dir.is_empty() {
                path
            } else {
                &path[dir.len() + 1..]
            };
            let rel = file_rel(&dir);
            let mut found: Vec<Source> = file
                .lines_for(relative)
                .into_iter()
                .map(|l| Source {
                    file: rel.clone(),
                    line: l.line,
                    skills: l.skills.clone(),
                })
                .collect();
            let stop = file.noparent;
            // Walking nearest first; prepend so sources read root first.
            found.append(&mut sources);
            sources = found;
            if stop {
                break;
            }
        }
        Ok(sources)
    }

    pub fn resolve(&mut self, paths: Vec<String>) -> Result<Resolution, String> {
        let sorted: BTreeSet<String> = paths
            .into_iter()
            .map(|p| {
                if valid_path(&p) {
                    Ok(p)
                } else {
                    Err(format!("invalid repository-relative path: {p:?}"))
                }
            })
            .collect::<Result<_, _>>()?;
        let mut routed = Vec::new();
        let mut all_skills = BTreeSet::new();
        let mut unmatched_paths = Vec::new();
        let mut policy_changes = Vec::new();
        for path in sorted {
            if path.rsplit('/').next() == Some(FILE_NAME) {
                policy_changes.push(path.clone());
            }
            let sources = self.route(&path)?;
            let skills: BTreeSet<String> = sources
                .iter()
                .flat_map(|s| s.skills.iter().cloned())
                .collect();
            if skills.is_empty() {
                unmatched_paths.push(path);
                continue;
            }
            all_skills.extend(skills.iter().cloned());
            routed.push(PathRouting {
                path,
                skills,
                sources,
            });
        }
        Ok(Resolution {
            paths: routed,
            skills: all_skills,
            unmatched_paths,
            policy_changes,
        })
    }

    /// Parse every policy file under the root. Returns the files that contain
    /// `set noparent`, as repository-relative paths, sorted.
    pub fn validate(&self) -> Result<Vec<String>, String> {
        let mut noparent = Vec::new();
        let mut pending = vec![String::new()];
        while let Some(dir) = pending.pop() {
            let abs = self.root.join(&dir);
            let entries = fs::read_dir(&abs).map_err(|e| format!("{}: {e}", abs.display()))?;
            for entry in entries {
                let entry = entry.map_err(|e| format!("{}: {e}", abs.display()))?;
                let name = entry.file_name();
                let Some(name) = name.to_str() else {
                    continue;
                };
                let rel = if dir.is_empty() {
                    name.to_string()
                } else {
                    format!("{dir}/{name}")
                };
                let kind = entry
                    .file_type()
                    .map_err(|e| format!("{}: {e}", self.display(&rel)))?;
                if name == FILE_NAME {
                    if self.read_file(&rel, kind)?.noparent {
                        noparent.push(rel);
                    }
                } else if kind.is_dir() && name != ".git" {
                    pending.push(rel);
                }
            }
        }
        noparent.sort();
        Ok(noparent)
    }
}

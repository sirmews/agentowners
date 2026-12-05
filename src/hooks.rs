//! Agent hooks, compiled only with the `hooks` feature (ADR 0004).
//!
//! `hook` runs inside an agent's pre-tool hook: before the agent edits a file,
//! it hands the agent the `SKILL.md` of each skill routed to that file.
//! `init` adds or removes that hook in the agent's project config.

use std::fs;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use clap::ValueEnum;
use serde_json::{Value, json};

use crate::tree::Tree;

/// Agents whose pre-tool hook is checked to accept added context.
#[derive(Clone, Copy, ValueEnum)]
pub enum Agent {
    /// Claude Code
    Claude,
}

const CLAUDE_COMMAND: &str = "agentowners hook claude";
const CLAUDE_MATCHER: &str = "Edit|Write";

/// What the agent sent: the session, the project root and the file to edit.
struct Request {
    session: String,
    root: PathBuf,
    file: Option<PathBuf>,
}

fn claude_request(input: &Value) -> Request {
    let text = |v: &Value| v.as_str().map(str::to_string);
    let root = std::env::var_os("CLAUDE_PROJECT_DIR")
        .map(PathBuf::from)
        .or_else(|| text(&input["cwd"]).map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("."));
    Request {
        session: text(&input["session_id"]).unwrap_or_default(),
        root,
        file: text(&input["tool_input"]["file_path"]).map(PathBuf::from),
    }
}

fn claude_response(context: &str) -> Value {
    json!({"hookSpecificOutput": {"hookEventName": "PreToolUse", "additionalContext": context}})
}

/// The file's path relative to the project root, or `None` if it is outside.
fn relative(root: &Path, file: &Path) -> Option<String> {
    let rel = match file.strip_prefix(root) {
        Ok(rel) => rel.to_path_buf(),
        // The root may be reached through a symlink, as /tmp is on macOS.
        Err(_) => {
            let root = root.canonicalize().ok()?;
            let parent = file.parent()?.canonicalize().ok()?;
            parent.strip_prefix(root).ok()?.join(file.file_name()?)
        }
    };
    let rel = rel.to_str()?.to_string();
    (!rel.is_empty()).then_some(rel)
}

fn skill_body(root: &Path, skill: &str) -> Option<String> {
    [".claude/skills", ".agents/skills"]
        .iter()
        .find_map(|dir| fs::read_to_string(root.join(dir).join(skill).join("SKILL.md")).ok())
}

/// Skills already sent in this session, kept in a temp file named after it.
fn state_path(session: &str) -> PathBuf {
    let safe: String = session
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect();
    std::env::temp_dir().join(format!("agentowners-hook-{safe}"))
}

/// The context to give the agent before it edits `rel`, or `None` for nothing.
fn context(root: &Path, rel: &str, session: &str) -> Option<String> {
    let routed = Tree::open(root).and_then(|mut tree| tree.resolve(vec![rel.to_string()]));
    let skills = match routed {
        Ok(resolution) => resolution.skills().clone(),
        // A failed resolve is a routing failure, never "no skills" (ADR 0003).
        Err(e) => {
            return Some(format!(
                "agentowners could not route {rel}, so its skills are unknown: {e}"
            ));
        }
    };
    // Without a session there is nothing to dedupe against, and on a shared
    // temp directory a symlink at the state path could redirect the append.
    let state = (!session.is_empty())
        .then(|| state_path(session))
        .filter(|p| !fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()));
    let sent = state
        .as_ref()
        .and_then(|p| fs::read_to_string(p).ok())
        .unwrap_or_default();
    let sent: Vec<&str> = sent.lines().collect();
    let new: Vec<&String> = skills
        .iter()
        .filter(|s| !sent.contains(&s.as_str()))
        .collect();
    if new.is_empty() {
        return None;
    }
    let mut text =
        format!("These skills apply to {rel} under this repository's AGENTOWNERS files:\n");
    for skill in &new {
        match skill_body(root, skill) {
            Some(body) => text.push_str(&format!(
                "\n<skill name=\"{skill}\">\n{}\n</skill>\n",
                body.trim_end()
            )),
            None => text.push_str(&format!(
                "\n- {skill} (no SKILL.md found in .claude/skills or .agents/skills)\n"
            )),
        }
    }
    let mut record = state.and_then(|p| {
        fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(p)
            .ok()
    });
    for skill in &new {
        if let Some(f) = record.as_mut() {
            let _ = writeln!(f, "{skill}");
        }
    }
    Some(text)
}

/// Runs as the agent's hook. Never blocks the edit: problems go to stderr.
pub fn hook(agent: Agent) -> Result<(), String> {
    let mut raw = String::new();
    io::stdin()
        .read_to_string(&mut raw)
        .map_err(|e| format!("reading hook input: {e}"))?;
    let input: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("agentowners hook: invalid hook input: {e}");
            return Ok(());
        }
    };
    let Agent::Claude = agent;
    let request = claude_request(&input);
    let Some(file) = request.file else {
        return Ok(());
    };
    let Some(rel) = relative(&request.root, &file) else {
        return Ok(());
    };
    if let Some(text) = context(&request.root, &rel, &request.session) {
        let out = claude_response(&text);
        println!("{out}");
    }
    Ok(())
}

fn is_ours(hook: &Value) -> bool {
    hook["command"].as_str() == Some(CLAUDE_COMMAND)
}

/// Adds the hook to, or removes it from, `<root>/.claude/settings.json`.
pub fn init(agent: Agent, root: &Path, uninstall: bool) -> Result<String, String> {
    let Agent::Claude = agent;
    let path = root.join(".claude/settings.json");
    let mut settings: Value = match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?,
        Err(e) if e.kind() == io::ErrorKind::NotFound => json!({}),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let obj = settings
        .as_object_mut()
        .ok_or(format!("{}: not a JSON object", path.display()))?;
    let hooks = obj.entry("hooks").or_insert_with(|| json!({}));
    let pre = hooks
        .as_object_mut()
        .ok_or(format!("{}: `hooks` is not an object", path.display()))?
        .entry("PreToolUse")
        .or_insert_with(|| json!([]));
    let groups = pre.as_array_mut().ok_or(format!(
        "{}: `hooks.PreToolUse` is not an array",
        path.display()
    ))?;
    let installed = groups.iter().any(|g| {
        g["hooks"]
            .as_array()
            .is_some_and(|hs| hs.iter().any(is_ours))
    });

    let message = if uninstall {
        if !installed {
            return Ok(format!("not installed: {}", path.display()));
        }
        for g in groups.iter_mut() {
            if let Some(hs) = g["hooks"].as_array_mut() {
                hs.retain(|h| !is_ours(h));
            }
        }
        groups.retain(|g| g["hooks"].as_array().is_none_or(|hs| !hs.is_empty()));
        format!("removed: {}", path.display())
    } else {
        if installed {
            return Ok(format!("already installed: {}", path.display()));
        }
        groups.push(json!({"matcher": CLAUDE_MATCHER, "hooks": [{"type": "command", "command": CLAUDE_COMMAND}]}));
        format!("installed: {}", path.display())
    };
    if groups.is_empty() {
        hooks.as_object_mut().unwrap().remove("PreToolUse");
    }
    if hooks.as_object().is_some_and(|h| h.is_empty()) {
        obj.remove("hooks");
    }
    fs::create_dir_all(path.parent().unwrap()).map_err(|e| format!("{}: {e}", path.display()))?;
    let text = serde_json::to_string_pretty(&settings).map_err(|e| e.to_string())?;
    fs::write(&path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(message)
}

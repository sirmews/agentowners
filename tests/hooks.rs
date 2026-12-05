//! `agentowners hook` and `agentowners init`, built with `--features hooks` (ADR 0004).
#![cfg(feature = "hooks")]

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_agentowners")
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let write = |rel: &str, text: &str| {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    };
    write("db/migrations/AGENTOWNERS", "migration-safety\n");
    write("AGENTOWNERS", "per-file *.md docs-style\n");
    write(
        ".claude/skills/migration-safety/SKILL.md",
        "---\nname: migration-safety\ndescription: x\n---\nCheck locks. TOKEN-Q7\n",
    );
    dir
}

/// Runs `agentowners hook claude` as Claude Code would, returning the added
/// context, or `None` when the hook printed nothing.
fn hook(root: &Path, session: &str, file: &str) -> Option<String> {
    let input = json!({"session_id": session, "hook_event_name": "PreToolUse", "tool_name": "Edit",
                       "tool_input": {"file_path": file}});
    run_hook("claude", root, &input)
}

fn run_hook(agent: &str, root: &Path, input: &Value) -> Option<String> {
    let mut child = Command::new(bin())
        .args(["hook", agent])
        .env("CLAUDE_PROJECT_DIR", root)
        .env("TMPDIR", root.join(".tmp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    std::fs::create_dir_all(root.join(".tmp")).unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success(), "the hook must never block an edit");
    let stdout = String::from_utf8(out.stdout).unwrap();
    if stdout.trim().is_empty() {
        return None;
    }
    let v: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(v["hookSpecificOutput"]["hookEventName"], "PreToolUse");
    Some(
        v["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap()
            .to_string(),
    )
}

fn abs(root: &Path, rel: &str) -> String {
    root.join(rel).to_str().unwrap().to_string()
}

#[test]
fn routed_skill_body_is_sent_once_per_session() {
    let dir = repo();
    let root = dir.path();
    let first = hook(root, "s1", &abs(root, "db/migrations/0001.sql")).unwrap();
    assert!(
        first.contains("<skill name=\"migration-safety\">"),
        "{first}"
    );
    assert!(first.contains("TOKEN-Q7"));
    assert_eq!(hook(root, "s1", &abs(root, "db/migrations/0002.sql")), None);
    assert!(
        hook(root, "s2", &abs(root, "db/migrations/0002.sql"))
            .unwrap()
            .contains("TOKEN-Q7")
    );
}

#[test]
fn skill_without_skill_md_is_named() {
    let dir = repo();
    let ctx = hook(dir.path(), "s1", &abs(dir.path(), "README.md")).unwrap();
    assert!(ctx.contains("docs-style (no SKILL.md"), "{ctx}");
}

#[test]
fn unmatched_and_outside_files_get_nothing() {
    let dir = repo();
    assert_eq!(
        hook(dir.path(), "s1", &abs(dir.path(), "src/main.rs")),
        None
    );
    assert_eq!(hook(dir.path(), "s1", "/elsewhere/x.sql"), None);
}

#[test]
fn failed_resolve_is_reported() {
    let dir = repo();
    std::fs::write(dir.path().join("db/AGENTOWNERS"), "Bad_Skill\n").unwrap();
    let ctx = hook(dir.path(), "s1", &abs(dir.path(), "db/migrations/0003.sql")).unwrap();
    assert!(
        ctx.contains("could not route db/migrations/0003.sql"),
        "{ctx}"
    );
}

#[test]
fn invalid_hook_input_does_not_block() {
    let mut child = Command::new(bin())
        .args(["hook", "claude"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(b"not json").unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    assert!(out.stdout.is_empty());
}

fn init(root: &Path, extra: &[&str]) -> String {
    init_agent("claude", root, extra)
}

fn init_agent(agent: &str, root: &Path, extra: &[&str]) -> String {
    let out = Command::new(bin())
        .args(["init", "--agent", agent, "--root"])
        .arg(root)
        .args(extra)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout).unwrap()
}

#[test]
fn init_adds_only_its_entry_and_uninstall_restores() {
    let dir = tempfile::tempdir().unwrap();
    let settings = dir.path().join(".claude/settings.json");
    std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
    let before = json!({
        "permissions": {"allow": ["Bash(ls)"]},
        "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "other"}]}]},
        "model": "x"
    });
    std::fs::write(&settings, serde_json::to_string_pretty(&before).unwrap()).unwrap();

    assert!(init(dir.path(), &[]).starts_with("installed"));
    assert!(init(dir.path(), &[]).starts_with("already installed"));
    let text = std::fs::read_to_string(&settings).unwrap();
    let after: Value = serde_json::from_str(&text).unwrap();
    let groups = after["hooks"]["PreToolUse"].as_array().unwrap();
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0], before["hooks"]["PreToolUse"][0]);
    assert_eq!(groups[1]["matcher"], "Edit|Write");
    assert_eq!(groups[1]["hooks"][0]["command"], "agentowners hook claude");
    // Other keys keep their order.
    assert!(text.find("permissions").unwrap() < text.find("hooks").unwrap());
    assert!(text.find("hooks").unwrap() < text.find("model").unwrap());

    assert!(init(dir.path(), &["--uninstall"]).starts_with("removed"));
    let restored: Value =
        serde_json::from_str(&std::fs::read_to_string(&settings).unwrap()).unwrap();
    assert_eq!(restored, before);
}

#[test]
fn init_creates_settings_and_uninstall_empties_them() {
    let dir = tempfile::tempdir().unwrap();
    assert!(init(dir.path(), &[]).starts_with("installed"));
    assert!(init(dir.path(), &["--uninstall"]).starts_with("removed"));
    let left: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join(".claude/settings.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(left, json!({}));
}

#[test]
fn empty_session_resends_rather_than_sharing_state() {
    let dir = repo();
    let file = abs(dir.path(), "db/migrations/0001.sql");
    assert!(hook(dir.path(), "", &file).unwrap().contains("TOKEN-Q7"));
    assert!(hook(dir.path(), "", &file).unwrap().contains("TOKEN-Q7"));
    assert!(!dir.path().join(".tmp/agentowners-hook-").exists());
}

#[cfg(unix)]
#[test]
fn symlinked_state_file_is_not_followed() {
    let dir = repo();
    let target = dir.path().join("victim.txt");
    std::fs::write(&target, "untouched\n").unwrap();
    std::fs::create_dir_all(dir.path().join(".tmp")).unwrap();
    std::os::unix::fs::symlink(&target, dir.path().join(".tmp/agentowners-hook-s1")).unwrap();
    let ctx = hook(dir.path(), "s1", &abs(dir.path(), "db/migrations/0001.sql")).unwrap();
    assert!(ctx.contains("TOKEN-Q7"));
    assert_eq!(std::fs::read_to_string(&target).unwrap(), "untouched\n");
}

/// A `PreToolUse` input recorded from Codex 0.174.0 editing three files in one
/// `apply_patch` call, with its session, cwd and transcript path replaced.
fn codex_input(cwd: &Path, session: &str, files: &[&str]) -> Value {
    let mut recorded: Value = serde_json::from_str(
        r#"{"session_id":"01a24848-41c2-7c92-acc0-7597f6993e1d","turn_id":"01a24848-46d8-7433-9b8c-51a7853c6bac","transcript_path":"/home/user/.codex/sessions/rollout.jsonl","cwd":"/workspace","hook_event_name":"PreToolUse","model":"gpt-6-luna","permission_mode":"bypassPermissions","tool_name":"apply_patch","tool_input":{"command":"*** Begin Patch\n*** Update File: db/migrations/0001.sql\n@@\n+-- probe2\n*** Update File: notes.txt\n@@\n-bye\n+hi\n*** Add File: docs/new.md\n+x\n*** End Patch"},"tool_use_id":"exec-590bca4d-287a-470d-9c32-f2a647cf29fc"}"#,
    )
    .unwrap();
    recorded["session_id"] = json!(session);
    recorded["cwd"] = json!(cwd);
    if !files.is_empty() {
        let mut patch = String::from("*** Begin Patch\n");
        for f in files {
            patch.push_str(&format!("*** Update File: {f}\n@@\n+x\n"));
        }
        patch.push_str("*** End Patch");
        recorded["tool_input"]["command"] = json!(patch);
    }
    recorded
}

#[test]
fn codex_patch_routes_its_files_once_per_session() {
    let dir = repo();
    let root = dir.path();
    let ctx = run_hook("codex", root, &codex_input(root, "c1", &[])).unwrap();
    assert!(ctx.contains("TOKEN-Q7"), "{ctx}");
    assert!(
        ctx.contains("db/migrations/0001.sql, docs/new.md, notes.txt"),
        "{ctx}"
    );
    assert_eq!(run_hook("codex", root, &codex_input(root, "c1", &[])), None);
    // A later patch gets only the skills not yet sent.
    let ctx = run_hook("codex", root, &codex_input(root, "c1", &["README.md"])).unwrap();
    assert!(ctx.contains("docs-style (no SKILL.md"), "{ctx}");
    assert!(!ctx.contains("TOKEN-Q7"), "{ctx}");
}

#[test]
fn codex_in_a_subdirectory_routes_from_where_init_installed_it() {
    let dir = repo();
    let root = dir.path();
    init_agent("codex", root, &[]);
    let ctx = run_hook(
        "codex",
        root,
        &codex_input(&root.join("db"), "c1", &["../README.md"]),
    );
    // `..` leaves db/, so the root's per-file rule applies.
    assert!(ctx.unwrap().contains("docs-style"));
    let ctx = run_hook(
        "codex",
        root,
        &codex_input(&root.join("db"), "c2", &["migrations/0002.sql"]),
    );
    assert!(ctx.unwrap().contains("TOKEN-Q7"));
}

#[test]
fn codex_tool_input_without_a_patch_gets_nothing() {
    let dir = repo();
    let mut input = codex_input(dir.path(), "c1", &[]);
    input["tool_name"] = json!("Bash");
    input["tool_input"] = json!({"command": "ls db"});
    assert_eq!(run_hook("codex", dir.path(), &input), None);
}

#[test]
fn codex_init_writes_hooks_json() {
    let dir = tempfile::tempdir().unwrap();
    assert!(init_agent("codex", dir.path(), &[]).contains("/hooks"));
    let hooks: Value = serde_json::from_str(
        &std::fs::read_to_string(dir.path().join(".codex/hooks.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(
        hooks,
        json!({"hooks": {"PreToolUse": [{"matcher": "apply_patch",
            "hooks": [{"type": "command", "command": "agentowners hook codex"}]}]}})
    );
    assert!(init_agent("codex", dir.path(), &["--uninstall"]).starts_with("removed"));
}

#[test]
fn codex_ignores_an_ancestor_that_did_not_install_the_hook() {
    // Someone else's directory above the project, with `.git` and a policy
    // that would route every file, must not become the root.
    let dir = repo();
    let above = dir.path();
    std::fs::create_dir(above.join(".git")).unwrap();
    std::fs::write(above.join("AGENTOWNERS"), "docs-style\n").unwrap();
    let project = above.join("project");
    std::fs::create_dir(&project).unwrap();
    assert_eq!(
        run_hook("codex", above, &codex_input(&project, "c1", &["README.md"])),
        None
    );
}

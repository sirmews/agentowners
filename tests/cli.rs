use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_agentowners")
}

/// A temporary base-branch tree holding the given files.
fn tree(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (rel, contents) in files {
        let path = dir.path().join(rel);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }
    dir
}

fn resolve(root: &Path, input: &str) -> Output {
    let mut child = Command::new(bin())
        .args(["resolve", "--root"])
        .arg(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // The process may exit before reading stdin; ignore a broken pipe.
    let _ = child.stdin.as_mut().unwrap().write_all(input.as_bytes());
    child.wait_with_output().unwrap()
}

fn validate(root: &Path) -> Output {
    Command::new(bin())
        .args(["validate", "--root"])
        .arg(root)
        .output()
        .unwrap()
}

fn resolve_json(files: &[(&str, &str)], input: &str) -> Value {
    let dir = tree(files);
    let out = resolve(dir.path(), input);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// The skills each path gets, as {path: [skills]}, unmatched paths omitted.
fn skills_by_path(files: &[(&str, &str)], input: &str) -> Value {
    let result = resolve_json(files, input);
    let mut map = serde_json::Map::new();
    for p in result["paths"].as_array().unwrap() {
        map.insert(p["path"].as_str().unwrap().to_string(), p["skills"].clone());
    }
    Value::Object(map)
}

fn unmatched(files: &[(&str, &str)], input: &str) -> Value {
    resolve_json(files, input)["unmatched_paths"].clone()
}

fn assert_fails(out: &Output, needles: &[&str]) {
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&out.stderr);
    for needle in needles {
        assert!(stderr.contains(needle), "{needle:?} not in {stderr}");
    }
}

#[test]
fn skills_combine_up_the_tree_with_sources() {
    let files = [
        ("AGENTOWNERS", "# root\ncode-review\n"),
        (
            "api/AGENTOWNERS",
            "api-contract\nper-file *.proto schema-review\n",
        ),
    ];
    let input = r#"["src/lib.rs","api/v1/users.rs","api/users.proto","api/users.proto"]"#;
    let result = resolve_json(&files, input);
    assert_eq!(
        result,
        json!({
            "paths": [
                {"path": "api/users.proto",
                 "skills": ["api-contract", "code-review", "schema-review"],
                 "sources": [
                     {"file": "AGENTOWNERS", "line": 2, "skills": ["code-review"]},
                     {"file": "api/AGENTOWNERS", "line": 1, "skills": ["api-contract"]},
                     {"file": "api/AGENTOWNERS", "line": 2, "skills": ["schema-review"]}
                 ]},
                {"path": "api/v1/users.rs",
                 "skills": ["api-contract", "code-review"],
                 "sources": [
                     {"file": "AGENTOWNERS", "line": 2, "skills": ["code-review"]},
                     {"file": "api/AGENTOWNERS", "line": 1, "skills": ["api-contract"]}
                 ]},
                {"path": "src/lib.rs",
                 "skills": ["code-review"],
                 "sources": [
                     {"file": "AGENTOWNERS", "line": 2, "skills": ["code-review"]}
                 ]}
            ],
            "skills": ["api-contract", "code-review", "schema-review"],
            "unmatched_paths": [],
            "policy_changes": []
        })
    );

    let dir = tree(&files);
    let forward = resolve(dir.path(), input);
    let reversed = resolve(
        dir.path(),
        r#"["api/users.proto","api/v1/users.rs","src/lib.rs"]"#,
    );
    assert_eq!(forward.stdout, reversed.stdout);
}

#[test]
fn a_skill_listed_twice_on_the_way_up_loads_once() {
    let files = [
        ("AGENTOWNERS", "code-review\n"),
        ("api/AGENTOWNERS", "code-review api-contract\n"),
    ];
    assert_eq!(
        skills_by_path(&files, r#"["api/x.rs"]"#),
        json!({"api/x.rs": ["api-contract", "code-review"]})
    );
}

#[test]
fn noparent_stops_inheritance_and_validate_lists_it() {
    let files = [
        ("AGENTOWNERS", "code-review\n"),
        (
            "vendor/AGENTOWNERS",
            "set noparent\nper-file **/*.c license-check\n",
        ),
        ("vendor/zlib/AGENTOWNERS", "zlib-notes\n"),
    ];
    assert_eq!(
        skills_by_path(
            &files,
            r#"["vendor/zlib/inflate.c","vendor/README.md","src/a.rs"]"#
        ),
        json!({
            "src/a.rs": ["code-review"],
            "vendor/zlib/inflate.c": ["license-check", "zlib-notes"]
        })
    );
    assert_eq!(
        unmatched(&files, r#"["vendor/README.md"]"#),
        json!(["vendor/README.md"])
    );

    let dir = tree(&files);
    let out = validate(dir.path());
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        "noparent: vendor/AGENTOWNERS\n"
    );
}

#[test]
fn per_file_patterns_are_relative_to_their_directory() {
    let files = [
        (
            "db/AGENTOWNERS",
            "per-file migrations/*.sql migration-safety\n",
        ),
        ("db/migrations/AGENTOWNERS", "per-file *.sql sql-style\n"),
        ("AGENTOWNERS", "per-file **/Dockerfile container-review\n"),
    ];
    assert_eq!(
        skills_by_path(
            &files,
            r#"["db/migrations/0007.sql","db/migrations/old/0001.sql","db/migrations/README.md","Dockerfile","svc/api/Dockerfile"]"#
        ),
        json!({
            "Dockerfile": ["container-review"],
            "db/migrations/0007.sql": ["migration-safety", "sql-style"],
            "svc/api/Dockerfile": ["container-review"]
        })
    );
}

#[test]
fn policy_changes_are_listed_and_routed_by_the_tree_copy() {
    let files = [
        (
            "AGENTOWNERS",
            "code-review\nper-file **/AGENTOWNERS policy-review\n",
        ),
        ("api/AGENTOWNERS", "api-contract\n"),
    ];
    let result = resolve_json(
        &files,
        r#"["api/AGENTOWNERS","new/AGENTOWNERS","AGENTOWNERS","api/AGENTOWNERS.md"]"#,
    );
    assert_eq!(
        result["policy_changes"],
        json!(["AGENTOWNERS", "api/AGENTOWNERS", "new/AGENTOWNERS"])
    );
    assert_eq!(
        skills_by_path(&files, r#"["api/AGENTOWNERS","new/AGENTOWNERS"]"#),
        json!({
            "api/AGENTOWNERS": ["api-contract", "code-review", "policy-review"],
            "new/AGENTOWNERS": ["code-review", "policy-review"]
        })
    );
}

#[test]
fn paths_without_skills_are_unmatched_and_an_empty_tree_is_valid() {
    let empty = tree(&[]);
    assert!(validate(empty.path()).status.success());
    assert_eq!(
        resolve_json(&[], r#"["a","b/c"]"#),
        json!({"paths": [], "skills": [], "unmatched_paths": ["a", "b/c"], "policy_changes": []})
    );
    // A file with only comments contributes nothing.
    assert_eq!(
        unmatched(&[("AGENTOWNERS", "# nothing yet\n")], r#"["a"]"#),
        json!(["a"])
    );
}

#[test]
fn a_broken_file_on_the_way_up_fails_the_resolve() {
    let files = [
        ("AGENTOWNERS", "code-review\n"),
        ("api/AGENTOWNERS", "\n# comment\nper-file a**b skill\n"),
    ];
    let dir = tree(&files);
    assert_fails(
        &resolve(dir.path(), r#"["api/x.rs"]"#),
        &["api/AGENTOWNERS", "line 3"],
    );
    assert_fails(&validate(dir.path()), &["api/AGENTOWNERS", "line 3"]);

    // A broken file no changed path passes through is not read by resolve.
    let out = resolve(dir.path(), r#"["src/a.rs"]"#);
    assert!(out.status.success());
}

#[test]
fn invalid_lines_are_rejected_with_a_line_number() {
    for (text, line) in [
        ("per-file api/ c\n", "line 1"),
        ("per-file /api/** c\n", "line 1"),
        ("ok\nper-file !x s\n", "line 2"),
        ("per-file api/**\n", "line 1"),
        ("per-file\n", "line 1"),
        ("-skill\n", "line 1"),
        ("skill-\n", "line 1"),
        ("code--review\n", "line 1"),
        ("Code-review\n", "line 1"),
        ("code_review\n", "line 1"),
        ("per-file *.sql Migration\n", "line 1"),
        (&format!("{}\n", "a".repeat(65)), "line 1"),
        ("s,t\n", "line 1"),
        ("per-file api/[ab] s\n", "line 1"),
        ("set parent\n", "line 1"),
        ("set\n", "line 1"),
        ("set noparent please\n", "line 1"),
        ("skill # inline comment\n", "line 1"),
    ] {
        let dir = tree(&[("AGENTOWNERS", text)]);
        assert_fails(&validate(dir.path()), &["AGENTOWNERS", line]);
    }
}

#[test]
fn crlf_comments_byte_order_mark_and_duplicates_are_normalized() {
    let result = resolve_json(
        &[(
            "AGENTOWNERS",
            "\u{feff}  # indented comment\r\n\r\ns s t\r\n",
        )],
        r#"["a/b"]"#,
    );
    assert_eq!(
        result["paths"][0]["sources"],
        json!([{"file": "AGENTOWNERS", "line": 3, "skills": ["s", "t"]}])
    );
}

#[test]
fn star_stays_within_a_segment() {
    assert_eq!(
        unmatched(
            &[("AGENTOWNERS", "per-file *.rs rust\n")],
            r#"["main.rs","src/main.rs"]"#
        ),
        json!(["src/main.rs"])
    );
}

#[test]
fn question_mark_matches_exactly_one_byte() {
    assert_eq!(
        unmatched(
            &[("AGENTOWNERS", "per-file ?.rs s\n")],
            r#"["a.rs","ab.rs","é.rs",".rs"]"#
        ),
        json!([".rs", "ab.rs", "é.rs"])
    );
}

#[test]
fn double_star_zero_segment_behaviour() {
    // Leading and inner `**` match zero segments; trailing `/**` needs one.
    assert_eq!(
        unmatched(
            &[(
                "AGENTOWNERS",
                "per-file api/** c\nper-file a/**/b m\nper-file **/z p\n"
            )],
            r#"["api","api/x","a/b","a/x/y/b","z","q/z"]"#
        ),
        json!(["api"])
    );
}

#[test]
fn matching_is_case_sensitive_and_wildcards_match_dotfiles() {
    assert_eq!(
        unmatched(
            &[("AGENTOWNERS", "per-file api/** c\nper-file src/* s\n")],
            r#"["API/x.rs","api/.env","src/.hidden"]"#
        ),
        json!(["API/x.rs"])
    );
    // Directory lookup is case sensitive too.
    assert_eq!(
        unmatched(&[("api/AGENTOWNERS", "c\n")], r#"["API/x.rs"]"#),
        json!(["API/x.rs"])
    );
}

#[cfg(unix)]
#[test]
fn symlinks_are_errors_for_policy_files_and_leaves_for_directories() {
    use std::os::unix::fs::symlink;
    let dir = tree(&[
        ("AGENTOWNERS", "code-review\n"),
        ("real/AGENTOWNERS", "real\n"),
    ]);

    // A symlinked directory is a leaf: its target's policy file does not apply.
    symlink(dir.path().join("real"), dir.path().join("link")).unwrap();
    let out = resolve(dir.path(), r#"["link/x.rs"]"#);
    assert!(out.status.success());
    let result: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(result["paths"][0]["skills"], json!(["code-review"]));
    assert!(validate(dir.path()).status.success());

    // A symlinked policy file is an error.
    std::fs::create_dir(dir.path().join("other")).unwrap();
    symlink(
        dir.path().join("real/AGENTOWNERS"),
        dir.path().join("other/AGENTOWNERS"),
    )
    .unwrap();
    assert_fails(
        &resolve(dir.path(), r#"["other/x.rs"]"#),
        &["other/AGENTOWNERS", "symlink"],
    );
    assert_fails(&validate(dir.path()), &["other/AGENTOWNERS", "symlink"]);
}

#[test]
fn validate_skips_git_directory() {
    let dir = tree(&[
        (".git/AGENTOWNERS", "not a policy!\n"),
        ("AGENTOWNERS", "s\n"),
    ]);
    let out = validate(dir.path());
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(out.stdout.is_empty());
}

#[test]
fn invalid_changed_paths_fail_the_whole_resolve() {
    let dir = tree(&[("AGENTOWNERS", "s\n")]);
    for input in [
        r#"["../secret"]"#,
        r#"["/absolute"]"#,
        r#"["a//b"]"#,
        r#"["a\\b"]"#,
        "not json",
        r#"["ok.rs","docs/a:b.md"]"#,
        r#"["ok.rs","a\u0000b"]"#,
        r#"["ok.rs",""]"#,
        r#"["ok.rs","./a"]"#,
        r#"["ok.rs",1]"#,
    ] {
        let out = resolve(dir.path(), input);
        assert_eq!(out.status.code(), Some(1), "{input}");
        assert!(out.stdout.is_empty(), "{input}");
    }
}

#[test]
fn whitespace_and_control_characters_in_paths_are_preserved() {
    let result = resolve_json(&[("AGENTOWNERS", "s\n")], r#"[" lead","trail ","a\tb"]"#);
    let paths: Vec<&str> = result["paths"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, [" lead", "a\tb", "trail "]);
}

#[test]
fn usage_errors_exit_2_and_write_nothing_to_stdout() {
    for args in [
        vec![],
        vec!["resolve"],
        vec!["validate"],
        vec!["bogus", "--root", "x"],
        vec!["resolve", "--root", "x", "--unknown"],
        vec!["resolve", "--policy", "x"],
    ] {
        let out = Command::new(bin()).args(&args).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{args:?}");
        assert!(out.stdout.is_empty(), "{args:?}");
        assert!(!out.stderr.is_empty(), "{args:?}");
    }
}

#[test]
fn missing_or_non_directory_root_exits_1_and_names_the_path() {
    let dir = tempfile::tempdir().unwrap();
    let missing = dir.path().join("nowhere");
    let file = dir.path().join("plain-file");
    std::fs::write(&file, "x").unwrap();
    for root in [&missing, &file] {
        let name = root.file_name().unwrap().to_str().unwrap();
        assert_fails(&validate(root), &[name]);
        let out = Command::new(bin())
            .args(["resolve", "--root"])
            .arg(root)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        assert_fails(&out, &[name]);
    }
}

/// Without the `hooks` feature the binary has only `validate` and `resolve` (ADR 0004).
#[cfg(not(feature = "hooks"))]
#[test]
fn default_build_has_no_hook_commands() {
    for cmd in ["hook", "init"] {
        let out = Command::new(bin()).arg(cmd).output().unwrap();
        assert_eq!(out.status.code(), Some(2), "{cmd} should be unknown");
        assert!(String::from_utf8_lossy(&out.stderr).contains("unrecognized subcommand"));
    }
}

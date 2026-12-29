use serde_json::{Value, json};
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output, Stdio},
};

struct Fixture {
    dir: PathBuf,
}
impl Fixture {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("kitrun-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(dir.join("repo")).unwrap();
        fs::create_dir_all(dir.join("bin")).unwrap();
        let f = Self { dir };
        f.codex_snapshot(
            r#"printf '%s\n' "$@" > "$HOME/argv"
        [ "$TEST_TOKEN" = 'fixture value' ]"#,
        );
        f
    }
    fn script(&self, name: &str, text: &str) {
        let p = self.dir.join("bin").join(name);
        fs::write(&p, text).unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o700)).unwrap();
    }
    fn codex_snapshot(&self, script: &str) {
        self.script(
            "codex",
            &format!(
                r#"#!/bin/sh
    printf '%s' "$CODEX_HOME" > "$HOME/last-run"
    rm -rf "$HOME/snapshot"
    cp -R "$CODEX_HOME" "$HOME/snapshot" || exit 1
    {script}
    "#
            ),
        );
    }
    fn run(&self, args: &[&str]) -> Output {
        self.at("repo", args)
    }
    fn at(&self, cwd: &str, args: &[&str]) -> Output {
        self.command(cwd, args).output().unwrap()
    }
    fn command(&self, cwd: &str, args: &[&str]) -> Command {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let path = std::env::join_paths(
            std::iter::once(self.dir.join("bin")).chain(std::env::split_paths(&path)),
        )
        .unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_kitrun"));
        command
            .args(args)
            .env_clear()
            .env("HOME", &self.dir)
            .env("FIXTURE", &self.dir)
            .env("PATH", path)
            .current_dir(self.dir.join(cwd));
        command
    }
    fn ok(&self, args: &[&str]) -> String {
        let o = self.run(args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8(o.stdout).unwrap()
    }
    fn skill(&self, root: &str, name: &str) {
        let p = self.dir.join(root).join(name);
        fs::create_dir_all(&p).unwrap();
        fs::write(
            p.join("SKILL.md"),
            format!("---\nname: {name}\ndescription: {name}\n---\nTest"),
        )
        .unwrap();
    }
    fn settings(&self, value: Value) {
        fs::write(
            self.dir.join(".config/kitrun/settings.jsonc"),
            value.to_string(),
        )
        .unwrap();
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn explicit_setup_and_bundled_admin() {
    let f = Fixture::new();
    assert!(String::from_utf8_lossy(&f.run(&["codex"]).stderr).contains("kitrun init"));
    f.ok(&["init"]);
    assert!(!f.run(&["init"]).status.success());
    let v: Value =
        serde_json::from_str(&f.ok(&["codex", "-s", "profile:kitrun-admin", "--dry-run"])).unwrap();
    assert_eq!(v["skills"].as_array().unwrap().len(), 3);
    for skill in v["skills"].as_array().unwrap() {
        assert!(
            Path::new(skill["path"].as_str().unwrap())
                .join("SKILL.md")
                .is_file()
        );
    }
}

#[test]
fn resolution_and_real_launch_agree() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.script("helper","#!/bin/sh\n[ \"$1\" = 'a $b' ] || exit 3\necho invoked >> \"$HOME/helper-runs\"\nprintf 'fixture value\\r\\n'\n");
    f.settings(json!({"skillsDir":"$FIXTURE/personal","profilesDir":"profiles","standingInstructions":["base"],
   "credentialHelpers":{"test":{"command":"${FIXTURE}/bin/helper","args":["a $b"]}},
   "harnesses":{"codex":{"defaultTarget":"alpha","skills":["profile:ui"]}},
   "targets":{"alpha":{"provider":"fixture","harnesses":{"codex":{"defaultModel":"one","models":{"one":"exact-model"},"env":{"TEST_TOKEN":{"helper":"test"}}}}}}}));
    let profiles = f.dir.join(".config/kitrun/profiles");
    fs::write(
        profiles.join("skills/ui.jsonc"),
        "[\"same\",/*ok*/\"versioned\",]",
    )
    .unwrap();
    f.skill("personal", "same");
    f.skill("repo/.agents/skills", "same");
    f.skill("personal/versioned", "codex");
    fs::write(
        profiles.join("instructions/base.md"),
        "Always use Conventional Commits.",
    )
    .unwrap();
    let v: Value = serde_json::from_str(&f.ok(&["codex", "--dry-run"])).unwrap();
    assert_eq!(v["modelId"], "exact-model");
    let overridden = f.ok(&["codex", "--dry-run", "--", "--model", "native model"]);
    let overridden_plan: Value = serde_json::from_str(&overridden).unwrap();
    assert_eq!(overridden_plan["modelId"], "exact-model");
    assert_eq!(overridden_plan["nativeArgumentsPresent"], true);
    assert!(!overridden.contains("native model"));
    assert_eq!(v["skills"][0]["origin"], "repository");
    assert!(
        v["skills"][1]["path"]
            .as_str()
            .unwrap()
            .ends_with("/versioned/codex")
    );
    assert!(!f.dir.join("helper-runs").exists());
    assert!(!f.dir.join("last-run").exists());
    f.ok(&[
        "codex",
        "--ignore",
        "repo-skills",
        "--",
        "--model",
        "native model",
    ]);
    let run = f.dir.join("snapshot");
    assert!(run.join("skills/same/SKILL.md").is_file());
    assert!(
        fs::read_to_string(run.join("AGENTS.md"))
            .unwrap()
            .contains("Conventional")
    );
    assert_eq!(
        fs::read_to_string(f.dir.join("helper-runs")).unwrap(),
        "invoked\n"
    );
    assert_eq!(
        fs::read_to_string(f.dir.join("argv")).unwrap(),
        "--no-daemon\n--model\nnative model\n"
    );
    assert!(
        !fs::read_to_string(run.join("config.toml"))
            .unwrap()
            .contains("fixture value")
    );
}

#[test]
fn invalid_selector_and_unsupported_hook_stop_launch() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill(".config/kitrun/skills", "ui");
    fs::write(f.dir.join(".config/kitrun/profiles/skills/ui.jsonc"), "[]").unwrap();
    let r = f.run(&["codex", "-s", "ui"]);
    assert!(!r.status.success());
    assert!(String::from_utf8_lossy(&r.stderr).contains("profile:ui"));
    let r = f.run(&["codex", "-H", "buzzer", "--dry-run"]);
    assert!(!r.status.success());
    let err = String::from_utf8_lossy(&r.stderr);
    assert!(err.contains("buzzer") && err.contains("codex"));
    assert!(!f.dir.join("last-run").exists());
}

#[test]
fn preview_identifies_native_model_and_missing_mappings_stop_before_helpers() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let alt = f.dir.join(".config/kitrun/alt.toml");
    fs::write(
        &alt,
        "model='base'\n[profiles.custom]\nmodel='custom-model'\n",
    )
    .unwrap();
    f.settings(json!({"skillsDir":"skills", "profilesDir":"profiles",
        "harnesses":{"codex":{"baseConfig":"alt.toml"}},
        "targets":{"test":{"harnesses":{"codex":{"models":{"tutor":"remote-id"},
            "env":{"TOKEN":{"helper":"unused"}}}}}},
        "credentialHelpers":{"unused":{"command":"$FIXTURE/bin/helper"}}
    }));
    f.script("helper", "#!/bin/sh\ntouch \"$HOME/helper-called\"\n");
    let v: Value = serde_json::from_str(&f.ok(&["codex", "--dry-run"])).unwrap();
    assert_eq!(v["modelId"], "base");
    assert_eq!(v["baseConfig"], alt.to_str().unwrap());
    assert_eq!(v["sources"]["model"], "native");
    let v: Value = serde_json::from_str(&f.ok(&[
        "codex",
        "--model",
        "tutor",
        "--target",
        "test",
        "--dry-run",
    ]))
    .unwrap();
    assert_eq!(v["modelId"], "remote-id");
    assert_eq!(v["sources"]["model"], "flag");
    let o = f.run(&["codex", "--model", "missing", "--target", "test"]);
    assert!(!o.status.success());
    let message = String::from_utf8_lossy(&o.stderr);
    assert!(message.contains("missing") && message.contains("test"));
    assert!(!f.dir.join("last-run").exists());
    assert!(!f.dir.join("helper-called").exists());
}

#[test]
fn repeatable_selections_preserve_registration_order_and_deduplicate_skills() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let profiles = f.dir.join(".config/kitrun/profiles");
    for name in ["impeccable", "contrast", "grid"] {
        f.skill(".config/kitrun/skills", name);
    }
    fs::write(profiles.join("skills/ui.jsonc"), r#"["impeccable","grid"]"#).unwrap();
    fs::write(
        profiles.join("skills/accessibility.jsonc"),
        r#"["contrast","impeccable"]"#,
    )
    .unwrap();
    for name in ["orca", "buzzer"] {
        let dir = profiles.join("hooks").join(name).join("codex");
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("hooks.json"),
            json!({"hooks":{"Stop":[{"hooks":[{"type":"command","command":name}]}]}}).to_string(),
        )
        .unwrap();
    }
    for name in ["base", "review", "terse", "accessibility"] {
        fs::write(profiles.join(format!("instructions/{name}.md")), name).unwrap();
    }
    f.settings(
        json!({"skillsDir":"skills","profilesDir":"profiles","standingInstructions":["base"]}),
    );
    let args = [
        "codex",
        "-s",
        "profile:ui,profile:accessibility",
        "--skills",
        "skill:impeccable",
        "-H",
        "orca",
        "--hooks",
        "buzzer",
        "-i",
        "review,terse",
        "--instructions",
        "accessibility",
    ];
    let preview: Value =
        serde_json::from_str(&f.ok(&[&args[..], &["--dry-run"]].concat())).unwrap();
    assert_eq!(preview["skills"].as_array().unwrap().len(), 3);
    assert_eq!(preview["instructions"][0]["origin"], "standing");
    f.codex_snapshot("");
    f.ok(&args);
    let dir = f.dir.join("snapshot");
    let hooks: Value = serde_json::from_slice(&fs::read(dir.join("hooks.json")).unwrap()).unwrap();
    assert_eq!(hooks["hooks"]["Stop"][0]["hooks"][0]["command"], "orca");
    assert_eq!(hooks["hooks"]["Stop"][1]["hooks"][0]["command"], "buzzer");
    assert_eq!(
        fs::read_to_string(dir.join("AGENTS.md")).unwrap().trim(),
        "base\n\nreview\n\nterse\n\naccessibility"
    );
    fs::create_dir(f.dir.join(".config/kitrun/skills/impeccable/codex")).unwrap();
    let failed = f.run(&["codex", "-s", "impeccable", "--dry-run"]);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("impeccable/codex"));
}

#[test]
fn configured_paths_are_independent_of_worktree_and_missing_variables_fail_early() {
    let f = Fixture::new();
    f.ok(&["init"]);
    fs::create_dir(f.dir.join("second repo")).unwrap();
    f.skill("dot files/shared", "tutor");
    let mut settings = json!({"skillsDir":"${FIXTURE}/dot files/shared","profilesDir":"profiles",
        "credentialHelpers":{"key":{"command":"$FIXTURE/dot files/get key","args":["exact $ARG"]}},
        "harnesses":{"codex":{"defaultTarget":"test","skills":["skill:tutor"]}},
        "targets":{"test":{"harnesses":{"codex":{"defaultModel":"one","models":{"one":"primary"},
            "env":{"TEST_TOKEN":{"helper":"key"}}},"claude":{"defaultModel":"two","models":{"two":"second"}}}}}});
    f.settings(settings.clone());
    let file = f.dir.join("dot files/get key");
    fs::write(
        &file,
        "#!/bin/sh\n[ \"$1\" = 'exact $ARG' ] || exit 4\nprintf 'fixture value'\n",
    )
    .unwrap();
    fs::set_permissions(&file, fs::Permissions::from_mode(0o700)).unwrap();
    let args = ["codex", "--dry-run"];
    let a: Value = serde_json::from_str(&f.ok(&args)).unwrap();
    let b: Value = serde_json::from_slice(&f.at("second repo", &args).stdout).unwrap();
    for k in ["skillsDir", "profilesDir", "credentials", "modelId"] {
        assert_eq!(a[k], b[k]);
    }
    assert_eq!(a["modelId"], "primary");
    let c: Value =
        serde_json::from_str(&f.ok(&["claude", "--target", "test", "--dry-run"])).unwrap();
    assert_eq!(c["modelId"], "second");
    assert!(f.at("second repo", &["codex"]).status.success());
    fs::remove_file(f.dir.join("last-run")).unwrap();
    settings["skillsDir"] = json!("~/dot files/shared");
    f.settings(settings.clone());
    let tilde: Value = serde_json::from_str(&f.ok(&args)).unwrap();
    assert_eq!(a["skillsDir"], tilde["skillsDir"]);
    settings["credentialHelpers"]["key"]["command"] = json!("${MISSING}/get key");
    f.settings(settings);
    for args in [&["codex", "--dry-run"][..], &["codex"][..]] {
        let o = f.run(args);
        assert!(!o.status.success());
        let message = String::from_utf8_lossy(&o.stderr);
        assert!(message.contains("MISSING") && message.contains("command"));
    }
    assert!(!f.dir.join("last-run").exists());
}

#[test]
fn picker_reloads_selection_after_an_intervening_resume() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let native = f.dir.join(".codex");
    fs::create_dir_all(&native).unwrap();
    fs::write(native.join("rollout.jsonl"), "fixture").unwrap();
    let id = "00000000-0000-4000-9000-000000000099";
    let sql = format!(
        "create table threads(id, cwd, title, updated_at, rollout_path, archived, model_provider); insert into threads values('{id}', '{}', 'fixture', 1, '{}', 0, 'fixture');",
        f.dir.join("repo").display(),
        native.join("rollout.jsonl").display()
    );
    assert!(
        Command::new("sqlite3")
            .arg(native.join("state_5.sqlite"))
            .arg(sql)
            .status()
            .unwrap()
            .success()
    );
    f.skill(".config/kitrun/skills", "first");
    f.skill(".config/kitrun/skills", "second");
    f.codex_snapshot("");
    for dry_run in [false, true] {
        f.ok(&["codex", "--resume", id, "-s", "first"]);
        let mut args = vec!["codex", "--resume"];
        if dry_run {
            args.push("--dry-run");
        }
        let mut picker = f
            .command("repo", &args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stderr = BufReader::new(picker.stderr.take().unwrap());
        let mut prompt = Vec::new();
        stderr.read_until(b']', &mut prompt).unwrap();
        assert!(String::from_utf8_lossy(&prompt).contains("Select a conversation"));
        f.ok(&["codex", "--resume", id, "-s", "second"]);
        picker.stdin.take().unwrap().write_all(b"1\n").unwrap();
        let output = picker.wait_with_output().unwrap();
        assert!(output.status.success());
        let later = f.ok(&["codex", "--resume", id, "--dry-run"]);
        if dry_run {
            assert_eq!(output.stdout, later.as_bytes());
        }
        let plan: Value = serde_json::from_str(&later).unwrap();
        assert_eq!(plan["skills"][0]["name"], "second");
    }
}

#[test]
fn adoption_with_reset_retains_other_effective_defaults() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let native = f.dir.join(".codex");
    fs::create_dir_all(&native).unwrap();
    fs::write(native.join("rollout.jsonl"), "fixture").unwrap();
    let id = "00000000-0000-4000-9000-000000000099";
    let sql = format!(
        "create table threads(id, cwd, title, updated_at, rollout_path, archived, model_provider); insert into threads values('{id}', '{}', 'fixture', 1, '{}', 0, 'fixture');",
        f.dir.join("repo").display(),
        native.join("rollout.jsonl").display()
    );
    assert!(
        Command::new("sqlite3")
            .arg(native.join("state_5.sqlite"))
            .arg(sql)
            .status()
            .unwrap()
            .success()
    );
    f.skill(".config/kitrun/skills", "first");
    f.skill(".config/kitrun/skills", "second");
    f.settings(json!({"skillsDir":"skills","profilesDir":"profiles","harnesses":{"codex":{"skills":["first"]}}}));
    f.codex_snapshot("");
    f.ok(&["codex", "--resume", id, "--reset", "repo-skills"]);
    f.settings(json!({"skillsDir":"skills","profilesDir":"profiles","harnesses":{"codex":{"skills":["second"]}}}));
    let later: Value =
        serde_json::from_str(&f.ok(&["codex", "--resume", id, "--dry-run"])).unwrap();
    assert_eq!(later["skills"][0]["name"], "first");
    assert_eq!(later["sources"]["skills"], "saved-selection");
}

#[test]
fn resume_resolves_current_profile_and_preserves_other_saved_selections() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let repo = f.dir.join("repo");
    let native = f.dir.join(".codex");
    fs::create_dir_all(&native).unwrap();
    fs::write(native.join("rollout.jsonl"), "fixture").unwrap();
    let id = "00000000-0000-4000-9000-000000000099";
    let sql = format!(
        "create table threads(id, cwd, title, updated_at, rollout_path, archived, model_provider); insert into threads values('{id}', '{}', 'fixture', 1, '{}', 0, 'fixture');",
        repo.display(),
        native.join("rollout.jsonl").display()
    );
    assert!(
        Command::new("sqlite3")
            .arg(native.join("state_5.sqlite"))
            .arg(sql)
            .status()
            .unwrap()
            .success()
    );
    let profiles = f.dir.join(".config/kitrun/profiles/hooks");
    for (name, cmd) in [("alpha", "first"), ("beta", "replacement")] {
        let p = profiles.join(name).join("codex");
        fs::create_dir_all(&p).unwrap();
        fs::write(
            p.join("hooks.json"),
            json!({"hooks":{"Stop":[{"hooks":[{"type":"command","command":cmd}]}]}}).to_string(),
        )
        .unwrap();
    }
    f.skill(".config/kitrun/skills", "saved");
    f.skill(".config/kitrun/skills", "different");
    f.codex_snapshot("");
    f.ok(&[
        "codex",
        "--resume",
        id,
        "-H",
        "alpha",
        "-s",
        "saved",
        "--ignore",
        "repo-skills",
    ]);
    f.settings(json!({"skillsDir":"skills","profilesDir":"profiles","harnesses":{"codex":{"hooks":["beta"],"skills":["different"]}}}));
    fs::write(
        profiles.join("alpha/codex/hooks.json"),
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"edited"}]}]}}"#,
    )
    .unwrap();
    f.ok(&["codex", "--resume", id]);
    let run = f.dir.join("snapshot");
    assert!(
        fs::read_to_string(run.join("hooks.json"))
            .unwrap()
            .contains("edited")
    );
    assert!(run.join("skills/saved/SKILL.md").is_file());
    assert!(!run.join("skills/different").exists());
    fs::remove_dir_all(profiles.join("alpha")).unwrap();
    assert!(!f.run(&["codex", "--resume", id]).status.success());
    let v: Value =
        serde_json::from_str(&f.ok(&["codex", "--resume", id, "-H", "beta", "--dry-run"])).unwrap();
    assert_eq!(v["hooks"][0]["name"], "beta");
    assert_eq!(v["skills"][0]["name"], "saved");
    f.skill("repo/.agents/skills", "project-skill");
    let args = [
        "codex",
        "--resume",
        id,
        "--reset",
        "hooks,skills,repo-skills",
        "--dry-run",
    ];
    let reset: Value = serde_json::from_str(&f.ok(&args)).unwrap();
    assert_eq!(reset["sources"]["skills"], "settings");
    assert_eq!(reset["sources"]["hooks"], "settings");
    assert_eq!(reset["hooks"][0]["name"], "beta");
    for name in ["different", "project-skill"] {
        assert!(
            reset["skills"]
                .as_array()
                .unwrap()
                .iter()
                .any(|s| s["name"] == name)
        );
    }
    let explicit: Value =
        serde_json::from_str(&f.ok(&[&args[..], &["-s", "saved"]].concat())).unwrap();
    assert_eq!(explicit["sources"]["skills"], "flag");
    assert!(
        explicit["skills"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["name"] == "saved")
    );
    assert!(!f.run(&["codex", "--reset", "skills"]).status.success());
    f.ok(&[
        "codex",
        "--resume",
        id,
        "--reset",
        "hooks,skills,repo-skills",
    ]);
    f.skill(".config/kitrun/skills", "new-default");
    f.settings(json!({"skillsDir":"skills","profilesDir":"profiles","harnesses":{"codex":{"skills":["new-default"]}}}));
    let later: Value =
        serde_json::from_str(&f.ok(&["codex", "--resume", id, "--dry-run"])).unwrap();
    assert_eq!(later["sources"]["skills"], "settings");
    assert_eq!(later["sources"]["hooks"], "native");
    assert!(
        later["skills"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["name"] == "new-default")
    );
    assert!(
        later["skills"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["name"] == "project-skill")
    );
}

#[test]
fn discover_categories_and_expand_skill_globs() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let skills = ".config/kitrun/skills";
    for (category, name) in [
        ("aws", "iam"),
        ("aws", "lambda"),
        ("aws/db", "rds-postgres"),
        ("aws/db", "rds-oracle"),
        ("aws/db", "dynamo"),
        ("aws/db/rds-postgres", "codex"),
        ("aws/iam/resources", "example"),
        ("ui-ux/favorites", "impeccable"),
        ("", "flat"),
    ] {
        f.skill(&format!("{skills}/{category}"), name);
    }
    std::os::unix::fs::symlink(f.dir.join(skills), f.dir.join(skills).join("aws/loop")).unwrap();
    let preview = |selector: &str| -> Value {
        serde_json::from_str(&f.ok(&["codex", "-s", selector, "--dry-run"])).unwrap()
    };
    for (selector, expected) in [
        ("skill:aws/*", vec!["iam", "lambda"]),
        ("skill:ui-ux/favorites/*", vec!["impeccable"]),
        ("skill:aws/db/rds*", vec!["rds-oracle", "rds-postgres"]),
        ("impeccable", vec!["impeccable"]),
        ("flat", vec!["flat"]),
    ] {
        let plan = preview(selector);
        let found: Vec<_> = plan["skills"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect();
        assert_eq!(found, expected, "{selector}");
    }
    assert!(
        preview("rds-postgres")["skills"][0]["path"]
            .as_str()
            .unwrap()
            .ends_with("/rds-postgres/codex")
    );
    f.skill("repo/.agents/skills", "iam");
    fs::write(
        f.dir.join(".config/kitrun/profiles/skills/work.jsonc"),
        r#"["skill:aws/*","iam","skill:aws/db/rds*"]"#,
    )
    .unwrap();
    let selected = preview("profile:work");
    assert_eq!(selected["skills"].as_array().unwrap().len(), 4);
    assert_eq!(selected["skills"][0]["origin"], "repository");
    f.codex_snapshot("");
    f.ok(&["codex", "-s", "profile:work", "--ignore", "repo-skills"]);
    let run = f.dir.join("snapshot");
    assert!(run.join("skills/rds-postgres/SKILL.md").is_file());
    assert!(!run.join("skills/example").exists());
}

#[test]
fn ambiguous_and_unmatched_category_selectors_fail_before_launch() {
    let f = Fixture::new();
    f.ok(&["init"]);
    for category in ["aws", "ui-ux"] {
        f.skill(&format!(".config/kitrun/skills/{category}"), "review");
    }
    for selector in [
        "review",
        "skill:*/review",
        "skill:aws/no-match*",
        "skill:../*",
        "skill:/aws/*",
    ] {
        let out = f.run(&["codex", "-s", selector]);
        assert!(!out.status.success(), "{selector}");
        let msg = String::from_utf8_lossy(&out.stderr);
        if matches!(selector, "review" | "skill:*/review") {
            assert!(
                msg.contains("aws/review") && msg.contains("ui-ux/review"),
                "{msg}"
            );
        } else {
            assert!(msg.contains(selector), "{msg}");
        }
    }
    assert!(!f.dir.join("last-run").exists());
    let plan: Value =
        serde_json::from_str(&f.ok(&["codex", "-s", "skill:aws/review", "--dry-run"])).unwrap();
    assert!(
        plan["skills"][0]["path"]
            .as_str()
            .unwrap()
            .ends_with("/aws/review")
    );
}

#[test]
fn recursive_globs_match_zero_or_more_categories_for_all_content() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let profiles = f.dir.join(".config/kitrun/profiles");
    for rel in [
        "aws/rds-root",
        "aws/db/rds-one",
        "aws/db/pg/rds-two",
        "aws/db/dynamo",
        "other/rds-out",
    ] {
        let (dir, name) = rel.rsplit_once('/').unwrap();
        f.skill(&format!(".config/kitrun/skills/{dir}"), name);
        let hook = profiles.join("hooks").join(rel).join("codex");
        fs::create_dir_all(&hook).unwrap();
        fs::write(
            hook.join("hooks.json"),
            json!({"hooks":{"Stop":[{"hooks":[{"type":"command","command":rel}]}]}}).to_string(),
        )
        .unwrap();
        let instr = profiles.join("instructions").join(dir);
        fs::create_dir_all(&instr).unwrap();
        fs::write(instr.join(format!("{name}.md")), rel).unwrap();
    }
    f.settings(json!({"skillsDir":"skills","profilesDir":"profiles","standingInstructions":["instruction:aws/rds-root"]}));
    let args = [
        "codex",
        "-s",
        "skill:aws/**/rds*",
        "-H",
        "hook:aws/**/rds*",
        "-H",
        "rds-root",
        "-i",
        "aws/**/rds*",
    ];
    let plan: Value = serde_json::from_str(&f.ok(&[&args[..], &["--dry-run"]].concat())).unwrap();
    let names = |key: &str| {
        plan[key]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["name"].as_str().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(names("skills"), ["rds-one", "rds-root", "rds-two"]);
    assert_eq!(
        names("hooks"),
        ["aws/db/pg/rds-two", "aws/db/rds-one", "aws/rds-root"]
    );
    assert_eq!(
        names("instructions"),
        ["aws/rds-root", "aws/db/pg/rds-two", "aws/db/rds-one"]
    );
    f.codex_snapshot("");
    f.ok(&args);
    let run = f.dir.join("snapshot");
    let hooks: Value = serde_json::from_slice(&fs::read(run.join("hooks.json")).unwrap()).unwrap();
    assert_eq!(hooks["hooks"]["Stop"].as_array().unwrap().len(), 3);
    assert_eq!(
        fs::read_to_string(run.join("AGENTS.md")).unwrap().trim(),
        "aws/rds-root\n\naws/db/pg/rds-two\n\naws/db/rds-one"
    );
    fs::remove_file(f.dir.join("last-run")).unwrap();
    fs::create_dir_all(profiles.join("hooks/aws/claude-only/claude")).unwrap();
    let error = f.run(&["codex", "-H", "aws/*"]);
    assert!(!error.status.success());
    let message = String::from_utf8_lossy(&error.stderr);
    assert!(message.contains("aws/claude-only") && message.contains("codex"));
    for (flag, selector) in [
        ("-H", "hook:aws/**/missing*"),
        ("-i", "instruction:aws/**/missing*"),
    ] {
        assert!(!f.run(&["codex", flag, selector]).status.success());
    }
    assert!(!f.dir.join("last-run").exists());
}

#[test]
fn preview_and_launch_reject_invalid_native_configs_before_staging() {
    let f = Fixture::new();
    f.ok(&["init"]);
    for (harness, file, invalid) in [
        ("claude", ".claude/settings.json", "[]"),
        ("codex", ".codex/config.toml", "[broken"),
        ("grok", ".grok/config.toml", "[broken"),
        ("kimi", ".kimi-code/config.toml", "[broken"),
        ("opencode", ".config/opencode/opencode.jsonc", "[]"),
    ] {
        let path = f.dir.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, invalid).unwrap();
        assert_rejected_before_staging(&f, &[harness], path.file_name().unwrap().to_str().unwrap());
    }
}

#[test]
fn preview_and_launch_reject_invalid_hook_profiles_before_staging() {
    let f = Fixture::new();
    f.ok(&["init"]);
    for (harness, file, invalid, error) in [
        (
            "claude",
            "hooks.json",
            r#"{"hooks":{"Stop":[{"hooks":[{"type":"command"}]}]}}"#,
            "without command",
        ),
        (
            "codex",
            "hooks.json",
            r#"{"hooks":{"Stop":[{}]}}"#,
            "without a hooks array",
        ),
        (
            "grok",
            "hooks.json",
            r#"{"hooks":{"Stop":{}}}"#,
            "must contain an array",
        ),
        (
            "kimi",
            "hooks.toml",
            "[[hooks]]\nevent = 'SessionStart'",
            "no command",
        ),
        (
            "opencode",
            "plugins/README.md",
            "No plugin",
            "no plugin entry",
        ),
    ] {
        let path = f
            .dir
            .join(".config/kitrun/profiles/hooks/broken")
            .join(harness)
            .join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, invalid).unwrap();
        assert_rejected_before_staging(&f, &[harness, "-H", "broken"], error);
    }
}

#[test]
fn preview_and_launch_agree_on_adapter_target_errors() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.settings(json!({
        "skillsDir": "skills",
        "profilesDir": "profiles",
        "targets": {
            "bad": {
                "provider": "missing",
                "harnesses": {
                    "claude": {},
                    "grok": {"defaultModel": "test", "models": {"test":"example"}},
                    "kimi": {"defaultModel": "test", "models": {"test":"example"}},
                    "opencode": {}
                }
            }
        }
    }));
    for (harness, error) in [
        ("claude", "provider missing is not supported"),
        ("grok", "missing from [model_providers]"),
        ("kimi", "missing from the native configuration"),
        ("opencode", "requires a model mapping"),
    ] {
        assert_rejected_before_staging(&f, &[harness, "--target", "bad"], error);
    }
}

#[test]
fn claude_preserves_hook_disable_settings_and_rejects_conflicts() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let settings = f.dir.join(".claude/settings.json");
    fs::create_dir_all(settings.parent().unwrap()).unwrap();
    fs::write(
        &settings,
        r#"{"disableAllHooks":true,"hooks":{"Stop":[{"hooks":[{"type":"command","command":"old"}]}]}}"#,
    )
    .unwrap();
    let profile = f.dir.join(".config/kitrun/profiles/hooks/marker/claude");
    fs::create_dir_all(&profile).unwrap();
    fs::write(
        profile.join("hooks.json"),
        r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"new"}]}]}}"#,
    )
    .unwrap();
    f.script(
        "claude",
        r#"#!/bin/sh
    [ "$CLAUDE_SECURESTORAGE_CONFIG_DIR" = "$HOME/.claude" ] || exit 2
    [ -L "$CLAUDE_CONFIG_DIR/.claude.json" ] || exit 3
    [ -L "$CLAUDE_CONFIG_DIR/projects" ] || exit 4
    for arg do
        case "$arg" in --settings|--setting-sources) exit 5 ;; esac
    done
    cat "$CLAUDE_CONFIG_DIR/settings.json"
    "#,
    );
    assert_rejected_before_staging(&f, &["claude", "-H", "marker"], "disableAllHooks");
    fs::write(&settings, r#"{"disableAllHooks":"true"}"#).unwrap();
    assert_rejected_before_staging(&f, &["claude", "-H", "marker"], "must be a boolean");
    fs::write(&settings, r#"{"disableAllHooks":true}"#).unwrap();
    let overlay: Value = serde_json::from_str(&f.ok(&["claude", "--hooks="])).unwrap();
    assert_eq!(overlay["disableAllHooks"], true);
    assert_eq!(overlay["hooks"], json!({}));
    fs::write(&settings, r#"{"disableAllHooks":false}"#).unwrap();
    let project = f.dir.join("repo/.claude/settings.local.json");
    fs::create_dir_all(project.parent().unwrap()).unwrap();
    fs::write(&project, r#"{"disableAllHooks":true}"#).unwrap();
    for args in [
        vec!["claude", "-H", "marker"],
        vec!["claude", "-H", "marker", "--dry-run"],
    ] {
        let output = f.run(&args);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("settings.local.json"));
    }
    let overlay: Value = serde_json::from_str(&f.ok(&["claude", "--hooks="])).unwrap();
    assert_eq!(overlay["disableAllHooks"], false);
    fs::write(
        &settings,
        r#"{"disableAllHooks":true,"model":"personal-model"}"#,
    )
    .unwrap();
    fs::write(
        &project,
        r#"{"disableAllHooks":false,"model":"local-model"}"#,
    )
    .unwrap();
    let overlay: Value = serde_json::from_str(&f.ok(&["claude", "-H", "marker"])).unwrap();
    assert_eq!(overlay["disableAllHooks"], true);
    assert_eq!(overlay["model"], "personal-model");
    assert_eq!(overlay["hooks"]["Stop"][0]["hooks"][0]["command"], "new");
}

#[test]
fn claude_skill_selection_keeps_personal_settings_at_the_user_tier() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill(".claude/skills", "native");
    let user = r#"{"model":"personal-model","disableAllHooks":false,"hooks":{"Stop":[]}}"#;
    fs::write(f.dir.join(".claude/settings.json"), user).unwrap();
    fs::create_dir_all(f.dir.join("repo/.claude")).unwrap();
    let project = r#"{"model":"project-model","disableAllHooks":true}"#;
    fs::write(f.dir.join("repo/.claude/settings.json"), project).unwrap();
    f.script(
        "claude",
        r#"#!/bin/sh
[ ! -e "$CLAUDE_CONFIG_DIR/skills/native/SKILL.md" ] || exit 2
for arg do
    case "$arg" in --settings|--setting-sources) exit 3 ;; esac
done
cat "$CLAUDE_CONFIG_DIR/settings.json"
"#,
    );
    assert!(
        f.run(&["claude", "--skills=", "--dry-run"])
            .status
            .success()
    );
    let staged: Value = serde_json::from_str(&f.ok(&["claude", "--skills="])).unwrap();
    assert_eq!(staged, serde_json::from_str::<Value>(user).unwrap());
    assert_eq!(
        fs::read_to_string(f.dir.join("repo/.claude/settings.json")).unwrap(),
        project
    );
}

#[test]
fn grok_preserves_configured_roots_by_scope_on_launch_and_resume() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let repo = f.dir.join("repo");
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(&repo)
            .status()
            .unwrap()
            .success()
    );
    fs::create_dir_all(repo.join("sub")).unwrap();
    let absolute = repo.join("absolute-skills");
    let personal = f.dir.join("outside-skills");
    f.skill("repo/relative-skills/nested", "relative");
    f.skill("repo/relative-skills", "ignored");
    f.skill("repo/absolute-skills", "on-disk-folder");
    fs::write(
        absolute.join("on-disk-folder/SKILL.md"),
        "---\nname: Absolute_Alias\ndescription: custom name\n---\nTest",
    )
    .unwrap();
    f.skill("outside-skills", "personal");
    f.skill(".config/kitrun/skills", "absolute-alias");
    let id = "00000000-0000-4000-9000-000000000112";
    let session = f.dir.join(".grok/sessions/fixture").join(id);
    fs::create_dir_all(&session).unwrap();
    fs::write(
        session.join("summary.json"),
        json!({"info": {"id": id, "cwd": repo.join("sub")}}).to_string(),
    )
    .unwrap();
    fs::write(session.join("system_prompt.txt"), "Native prompt").unwrap();
    fs::write(
        f.dir.join(".grok/config.toml"),
        format!(
            "[skills]\npaths = [\"../relative-skills\", {:?}, {:?}]\nignore = [\"../relative-skills/ignored/SKILL.md\"]\n",
            absolute.join("on-disk-folder/SKILL.md").to_str().unwrap(),
            personal.to_str().unwrap()
        ),
    )
    .unwrap();
    f.script(
        "grok",
        r#"#!/bin/sh
    while [ "$#" -gt 0 ]; do
        if [ "$1" = "--system-prompt-file" ]; then
            cp "$2" "$HOME/resume-prompt" || exit 1
            shift
        fi
        shift
    done
    cat "$GROK_HOME/config.toml"
    "#,
    );
    for resume in [
        vec!["grok"],
        vec!["grok", "--resume", id, "--reset", "skills,repo-skills"],
    ] {
        for (options, expected, expected_skills, scope) in [
            (
                &["--skills=absolute-alias"][..],
                vec![
                    "../relative-skills".to_owned(),
                    absolute
                        .join("on-disk-folder/SKILL.md")
                        .to_string_lossy()
                        .into_owned(),
                ],
                vec!["absolute-alias", "relative"],
                "repository",
            ),
            (
                &["--ignore", "repo-skills"][..],
                vec![personal.to_string_lossy().into_owned()],
                vec!["personal"],
                "native",
            ),
            (
                &["--skills=", "--ignore", "repo-skills"][..],
                vec![],
                vec![],
                "",
            ),
        ] {
            let args = [resume.as_slice(), options].concat();
            let preview = f.at("repo/sub", &[args.as_slice(), &["--dry-run"]].concat());
            assert!(
                preview.status.success(),
                "{}",
                String::from_utf8_lossy(&preview.stderr)
            );
            let preview: Value = serde_json::from_slice(&preview.stdout).unwrap();
            let skills = preview["skills"].as_array().unwrap();
            assert_eq!(
                skills
                    .iter()
                    .map(|skill| skill["name"].as_str().unwrap())
                    .collect::<Vec<_>>(),
                expected_skills
            );
            assert!(skills.iter().all(|skill| skill["origin"] == scope));
            let launch = f.at("repo/sub", &args);
            assert!(
                launch.status.success(),
                "{}",
                String::from_utf8_lossy(&launch.stderr)
            );
            let config = String::from_utf8(launch.stdout)
                .unwrap()
                .parse::<toml_edit::DocumentMut>()
                .unwrap();
            let found: Vec<_> = config["skills"]["paths"]
                .as_array()
                .unwrap()
                .iter()
                .map(|entry| entry.as_str().unwrap())
                .collect();
            assert_eq!(found, expected);
            if resume.contains(&"--resume") {
                let prompt = fs::read_to_string(f.dir.join("resume-prompt")).unwrap();
                for skill in skills {
                    let path = Path::new(skill["path"].as_str().unwrap()).join("SKILL.md");
                    assert!(
                        prompt.contains(&format!(
                            "{}: {}",
                            skill["name"].as_str().unwrap(),
                            path.display()
                        )),
                        "{prompt}"
                    );
                }
                assert!(prompt.contains("Grok's current registry"));
                assert!(!prompt.contains("description: custom name"));
                assert!(!prompt.contains("ignored/SKILL.md"));
                assert!(!prompt.contains(".config/kitrun/skills/absolute-alias"));
            }
        }
    }
}

#[test]
fn grok_selects_personal_paths_by_folder_or_native_alias() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill("custom", "on-disk");
    fs::create_dir_all(f.dir.join(".grok")).unwrap();
    f.skill("custom", "unselected");
    f.skill("custom", "ignored");
    f.skill("custom/on-disk", "nested-unselected");
    f.skill("direct", "direct-entry");
    f.skill("repo/.agents/skills", "repository");
    fs::write(
        f.dir.join("custom/on-disk/SKILL.md"),
        "---\nname: Personal_Alias\ndescription: selected\n---\nTest",
    )
    .unwrap();
    fs::write(
        f.dir.join(".grok/config.toml"),
        "[skills]\npaths = [\"~/custom\", \"~/direct/direct-entry/SKILL.md\"]\nignore = [\"~/custom/ignored\"]\n",
    )
    .unwrap();
    fs::write(
        f.dir
            .join(".config/kitrun/profiles/skills/personal-alias.jsonc"),
        r#"["direct-entry"]"#,
    )
    .unwrap();
    f.script(
        "grok",
        r#"#!/bin/sh
    [ -f "$GROK_HOME/kitrun-skills/personal-alias/SKILL.md" ] || exit 2
    [ -f "$GROK_HOME/kitrun-skills/direct-entry/SKILL.md" ] || exit 3
    [ ! -e "$GROK_HOME/kitrun-skills/unselected" ] || exit 4
    cat "$GROK_HOME/config.toml"
    "#,
    );
    let preview: Value = serde_json::from_str(&f.ok(&[
        "grok",
        "-s",
        "on-disk,skill:personal-alias,profile:personal-alias",
        "--dry-run",
    ]))
    .unwrap();
    let skills = preview["skills"].as_array().unwrap();
    assert_eq!(
        skills
            .iter()
            .map(|skill| skill["name"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["direct-entry", "personal-alias", "repository"]
    );
    let overlay = f
        .ok(&["grok", "-s", "on-disk,direct-entry"])
        .parse::<toml_edit::DocumentMut>()
        .unwrap();
    let paths = overlay["skills"]["paths"].as_array().unwrap();
    assert_eq!(paths.len(), 2);
    for (path, name) in paths.iter().zip(["direct-entry", "personal-alias"]) {
        assert!(
            path.as_str()
                .unwrap()
                .ends_with(&format!("/kitrun-skills/{name}/SKILL.md"))
        );
    }
    for (name, message) in [
        ("personal-alias", "ambiguous personal-alias"),
        ("ignored", "skill ignored not found"),
    ] {
        let output = f.run(&["grok", "-s", name, "--dry-run"]);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains(message));
    }
    f.skill("repo/.agents/skills", "personal-alias");
    let preview: Value =
        serde_json::from_str(&f.ok(&["grok", "-s", "on-disk", "--dry-run"])).unwrap();
    assert_eq!(preview["shadowedSkills"][0]["name"], "personal-alias");

    // A malformed manifest in a discarded personal root cannot affect empty selection.
    fs::write(f.dir.join("custom/unselected/SKILL.md"), [0xff]).unwrap();
    let preview: Value = serde_json::from_str(&f.ok(&["grok", "--skills=", "--dry-run"])).unwrap();
    let skills = preview["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 2);
    assert!(skills.iter().all(|skill| skill["origin"] == "repository"));
}

#[test]
fn grok_ignores_personal_skill_symlink_targets_outside_native_roots() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill("dotfiles/shared", "local");
    f.skill("dotfiles/external", "linked");
    f.skill("dotfiles/external", "ignored");
    fs::create_dir_all(f.dir.join(".claude")).unwrap();
    std::os::unix::fs::symlink(f.dir.join("dotfiles/shared"), f.dir.join(".claude/skills"))
        .unwrap();
    for name in ["linked", "ignored"] {
        std::os::unix::fs::symlink(
            f.dir.join("dotfiles/external").join(name),
            f.dir.join("dotfiles/shared").join(name),
        )
        .unwrap();
    }
    fs::create_dir(f.dir.join(".claude/commands")).unwrap();
    let command = f.dir.join("dotfiles/command.md");
    fs::write(&command, "A command").unwrap();
    std::os::unix::fs::symlink(&command, f.dir.join(".claude/commands/command.md")).unwrap();
    let command = command.canonicalize().unwrap();
    fs::create_dir_all(f.dir.join(".grok")).unwrap();
    fs::write(
        f.dir.join(".grok/config.toml"),
        "[skills]\nignore = [\"~/.claude/skills/ignored\"]\n",
    )
    .unwrap();
    f.script("grok", "#!/bin/sh\ncat \"$GROK_HOME/config.toml\"\n");

    for selection in ["--skills=", "--skills=linked"] {
        let config = f
            .ok(&["grok", selection])
            .parse::<toml_edit::DocumentMut>()
            .unwrap();
        let ignores = config["skills"]["ignore"].as_array().unwrap();
        assert!(ignores.iter().any(|item| item.as_str() == command.to_str()));
        for name in ["linked", "ignored"] {
            let target = f.dir.join("dotfiles/external").join(name).join("SKILL.md");
            let target = target.canonicalize().unwrap();
            assert!(ignores.iter().any(|item| item.as_str() == target.to_str()));
        }
        let paths = config["skills"]["paths"].as_array().unwrap();
        if selection == "--skills=linked" {
            assert_eq!(paths.len(), 1);
            assert!(
                paths
                    .get(0)
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .ends_with("/kitrun-skills/linked/SKILL.md")
            );
        } else {
            assert!(paths.is_empty());
        }
    }
    let output = f.run(&["grok", "--skills=ignored", "--dry-run"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("skill ignored not found"));
    let repository = f.dir.join("repo/.agents/skills");
    fs::create_dir_all(&repository).unwrap();
    std::os::unix::fs::symlink(
        f.dir.join("dotfiles/external/linked"),
        repository.join("linked"),
    )
    .unwrap();
    for args in [
        &["grok", "--skills=", "--dry-run"][..],
        &["grok", "--skills="][..],
    ] {
        let output = f.run(args);
        assert!(!output.status.success());
        let error = String::from_utf8_lossy(&output.stderr);
        assert!(
            error.contains("cannot preserve repository skill linked"),
            "{error}"
        );
        assert!(error.contains("native paths overlap"), "{error}");
    }
    f.ok(&[
        "grok",
        "--skills=linked",
        "--ignore",
        "repo-skills",
        "--dry-run",
    ]);
}

#[test]
fn grok_rejects_only_active_native_vendor_hook_conflicts() {
    let f = Fixture::new();
    f.ok(&["init"]);
    for vendor in [
        ".claude/settings.local.json",
        ".cursor/hooks.json",
        ".codex/hooks.json",
    ] {
        for path in [f.dir.join(vendor), f.dir.join("repo").join(vendor)] {
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(
                path,
                r#"{"hooks":{"Stop":[{"hooks":[{"type":"command","command":"true"}]}]}}"#,
            )
            .unwrap();
        }
    }
    assert_rejected_before_staging(
        &f,
        &["grok", "--hooks="],
        "cannot replace personal Claude hooks",
    );
    fs::create_dir_all(f.dir.join(".grok")).unwrap();
    fs::write(
        f.dir.join(".grok/config.toml"),
        "[compat.claude]\nhooks = false\n",
    )
    .unwrap();
    assert_rejected_before_staging(
        &f,
        &["grok", "--hooks="],
        "cannot replace personal Cursor hooks",
    );

    f.script("grok", "#!/bin/sh\nprintf '%s:%s:%s' \"${GROK_CLAUDE_HOOKS_ENABLED-unset}\" \"${GROK_CURSOR_HOOKS_ENABLED-unset}\" \"${GROK_CODEX_HOOKS_ENABLED-unset}\"\n");
    for preview in [&["--dry-run"][..], &[]] {
        let args = [&["grok", "--hooks="][..], preview].concat();
        let output = f
            .command("repo", &args)
            .env("GROK_CURSOR_HOOKS_ENABLED", "disabled")
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        if preview.is_empty() {
            assert_eq!(output.stdout, b"unset:disabled:unset");
        }
        let conflict = f
            .command("repo", &args)
            .env("GROK_CLAUDE_HOOKS_ENABLED", "true")
            .output()
            .unwrap();
        assert!(!conflict.status.success());
        assert!(
            String::from_utf8_lossy(&conflict.stderr)
                .contains("cannot replace personal Claude hooks")
        );
    }
}

fn assert_rejected_before_staging(f: &Fixture, args: &[&str], message: &str) {
    let preview = f.run(&[args, &["--dry-run"]].concat());
    let launch = f.run(args);
    assert!(!preview.status.success());
    assert!(!launch.status.success());
    assert_eq!(preview.stderr, launch.stderr);
    let error = String::from_utf8_lossy(&preview.stderr);
    assert!(error.contains(message), "{error}");
    assert!(preview.stdout.is_empty());
    assert!(!f.dir.join(".local/state/kitrun/runs").exists());
}

#[test]
fn interrupted_codex_resume_saves_only_after_a_new_turn_on_the_exact_thread() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let native = f.dir.join(".codex");
    fs::create_dir_all(&native).unwrap();
    let id = "00000000-0000-4000-9000-000000000099";
    let other_id = "00000000-0000-4000-9000-000000000098";
    let turn = r#"{"type":"event_msg","payload":{"type":"task_complete"}}"#;
    for file in ["rollout.jsonl", "other.jsonl"] {
        fs::write(native.join(file), format!("{turn}\n")).unwrap();
    }
    let repo = f.dir.join("repo");
    let sql = format!(
        "create table threads(id, cwd, title, updated_at, rollout_path, archived, model_provider);
        insert into threads values('{id}', '{}', 'fixture title', 1, '{}', 0, 'fixture');
        insert into threads values('{other_id}', '{}', 'other', 1, '{}', 0, 'fixture');",
        repo.display(),
        native.join("rollout.jsonl").display(),
        repo.display(),
        native.join("other.jsonl").display(),
    );
    assert!(
        Command::new("sqlite3")
            .arg(native.join("state_5.sqlite"))
            .arg(sql)
            .status()
            .unwrap()
            .success()
    );
    f.skill(".config/kitrun/skills", "saved");
    f.skill(".config/kitrun/skills", "changed");
    let history_path = |id: &str| {
        let name: String = id.bytes().map(|byte| format!("{byte:02x}")).collect();
        f.dir
            .join(".local/state/kitrun/history/636f646578")
            .join(format!("{name}.json"))
    };
    let wanted = history_path(id);
    let other = history_path(other_id);
    f.script(
        "codex",
        &format!(
            "#!/bin/sh\nprintf '%s\\n' '{turn}' >> \"$HOME/.codex/other.jsonl\"\nkill -TERM $$\n"
        ),
    );
    assert_eq!(
        f.run(&["codex", "--resume", id, "-s", "saved"])
            .status
            .code(),
        Some(143)
    );
    assert!(!wanted.exists());
    assert!(!other.exists());

    for skill in ["saved", "changed"] {
        f.script(
            "codex",
            &format!(
                "#!/bin/sh\n[ \"$3\" = '{id}' ] || exit 10\nprintf '%s\\n' '{turn}' >> \"$HOME/.codex/rollout.jsonl\"\n                 i=0\nwhile ! grep -q '\"{skill}\"' '{}' 2>/dev/null; do\n                 i=$((i + 1)); [ \"$i\" -lt 100 ] || exit 11; sleep 0.05\ndone\nkill -TERM $$\n",
                wanted.display(),
            ),
        );
        let output = f.run(&["codex", "--resume", id, "-s", skill]);
        assert_eq!(
            output.status.code(),
            Some(143),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let record: Value = serde_json::from_reader(fs::File::open(&wanted).unwrap()).unwrap();
        assert_eq!(record["id"], id);
        assert_eq!(record["managed"], true);
        assert_eq!(record["selection"]["skills"], json!([skill]));
        assert!(record.get("title").is_none());
        assert!(!other.exists());
    }
}

#[test]
fn bundled_admin_rejects_profile_and_installer_collisions() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let profile = f
        .dir
        .join(".config/kitrun/profiles/skills/kitrun-admin.jsonc");
    fs::write(&profile, "[]").unwrap();
    let expect_conflict = |path: &Path, name: &str| {
        for preview in [false, true] {
            let mut args = vec!["codex", "-s", "profile:kitrun-admin"];
            if preview {
                args.push("--dry-run");
            }
            let output = f.run(&args);
            assert!(!output.status.success());
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(error.contains("embedded profile:kitrun-admin"), "{error}");
            assert!(error.contains(name), "{error}");
            assert!(error.contains(path.to_str().unwrap()), "{error}");
        }
    };

    expect_conflict(&profile, "configured profile");
    fs::remove_file(profile).unwrap();
    let name = "kitrun-install-hook";
    for root in [
        ".config/kitrun/skills/nested",
        ".agents/skills/nested",
        "repo/.agents/skills",
    ] {
        f.skill(root, name);
        let path = f.dir.join(root).join(name);
        expect_conflict(&path, name);
        fs::remove_dir_all(path).unwrap();
    }

    f.skill("repo/.agents/skills/nested", "unrelated-directory");
    let alias = f
        .dir
        .join("repo/.agents/skills/nested/unrelated-directory/SKILL.md");
    fs::write(
        &alias,
        "---\nname: 'kitrun-install-hook'\ndescription: Test\n---\n",
    )
    .unwrap();
    expect_conflict(&alias, name);

    fs::remove_file(alias).unwrap();
    f.skill(".config/kitrun/skills", name);
    f.skill("repo/.agents/skills", name);
    let plan: Value =
        serde_json::from_str(&f.ok(&["codex", "-s", "skill:kitrun-install-hook", "--dry-run"]))
            .unwrap();
    assert_eq!(plan["skills"][0]["origin"], "repository");
}

#[test]
fn strict_kitrun_settings_report_unknown_fields_in_preview_and_launch() {
    let f = Fixture::new();
    f.ok(&["init"]);
    for (key, value) in [
        (
            "skillDir",
            json!({"skillDir":"skills", "profilesDir":"profiles"}),
        ),
        (
            "hook",
            json!({"skillsDir":"skills", "profilesDir":"profiles", "harnesses":{"codex":{"hook":[]}}}),
        ),
        (
            "defaultModels",
            json!({"skillsDir":"skills", "profilesDir":"profiles", "targets":{"x":{"harnesses":{"codex":{"defaultModels":"one"}}}}}),
        ),
    ] {
        f.settings(value);
        for args in [&["codex"][..], &["codex", "--dry-run"]] {
            let output = f.run(args);
            assert!(!output.status.success());
            let error = String::from_utf8_lossy(&output.stderr);
            assert!(error.contains("settings.jsonc"), "{error}");
            assert!(error.contains(&format!("unknown field `{key}`")), "{error}");
        }
    }
}

#[test]
fn target_defaults_take_precedence_over_harness_model() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.settings(json!({
        "skillsDir":"skills", "profilesDir":"profiles",
        "harnesses":{"codex":{"defaultTarget":"first","model":"legacy"}},
        "targets":{
            "first":{"harnesses":{"codex":{"defaultModel":"a","models":{"a":"first-default","legacy":"old-model"}}}},
            "second":{"harnesses":{"codex":{"defaultModel":"b","models":{"b":"second-default","extra":"second-override"}}}}
        }
    }));
    for (flags, model) in [
        (&[][..], "first-default"),
        (&["--target", "second"], "second-default"),
        (
            &["--target", "second", "--model", "extra"],
            "second-override",
        ),
    ] {
        let mut args = vec!["codex", "--dry-run"];
        args.extend_from_slice(flags);
        let plan: Value = serde_json::from_str(&f.ok(&args)).unwrap();
        assert_eq!(plan["modelId"], model);
    }
}

#[test]
fn explicit_empty_skills_skip_personal_discovery_and_keep_repository_skills() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let personal = f.dir.join(".config/kitrun/skills");
    fs::set_permissions(&personal, fs::Permissions::from_mode(0o000)).unwrap();
    f.skill("repo/.agents/skills", "repo-only");
    let nonempty = f.run(&["codex", "-s", "missing", "--dry-run"]);
    let empty = f.run(&["codex", "--skills=", "--dry-run"]);
    fs::set_permissions(&personal, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(!nonempty.status.success());
    assert!(
        empty.status.success(),
        "{}",
        String::from_utf8_lossy(&empty.stderr)
    );
    let plan: Value = serde_json::from_slice(&empty.stdout).unwrap();
    assert_eq!(plan["skills"].as_array().unwrap().len(), 1);
    assert_eq!(plan["skills"][0]["name"], "repo-only");
}

#[test]
fn bundled_admin_stages_embedded_bytes_even_if_init_cache_was_modified() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let plan: Value =
        serde_json::from_str(&f.ok(&["codex", "-s", "profile:kitrun-admin", "--dry-run"])).unwrap();
    for skill in plan["skills"].as_array().unwrap() {
        let cache = Path::new(skill["path"].as_str().unwrap());
        fs::write(cache.join("SKILL.md"), "tampered cache").unwrap();
        fs::write(cache.join("unexpected.sh"), "extra cache resource").unwrap();
    }
    f.script(
        "codex",
        "#!/bin/sh\nmkdir -p \"$HOME/loaded\"\nfor skill in \"$CODEX_HOME\"/skills/*; do cp -RL \"$skill\" \"$HOME/loaded/\" || exit 1; done\n",
    );
    f.ok(&["codex", "-s", "profile:kitrun-admin"]);
    for (name, expected) in [
        (
            "kitrun-install-skill",
            include_str!("../assets/skills/kitrun-install-skill/SKILL.md"),
        ),
        (
            "kitrun-install-hook",
            include_str!("../assets/skills/kitrun-install-hook/SKILL.md"),
        ),
        (
            "kitrun-install-instruction",
            include_str!("../assets/skills/kitrun-install-instruction/SKILL.md"),
        ),
    ] {
        let skill = f.dir.join("loaded").join(name);
        assert_eq!(
            fs::read_to_string(skill.join("SKILL.md")).unwrap(),
            expected
        );
        assert!(!skill.join("unexpected.sh").exists());
    }
}

#[test]
fn disposable_files_are_cleaned_without_moving_codex_history() {
    let f = Fixture::new();
    f.ok(&["init"]);
    fs::create_dir(f.dir.join(".codex")).unwrap();
    fs::write(f.dir.join(".codex/config.toml"), "model = 'fixture'").unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    f.codex_snapshot(&format!(
        r#"if [ "$2" = resume ]; then
    test -f "$FIXTURE/old-rollout"
    exit $?
fi
mkdir -p "$CODEX_HOME/sessions" "$CODEX_HOME/archived_sessions"
rollout="$CODEX_HOME/sessions/rollout-fixture-{id}.jsonl"
echo '{{"type":"session_meta","payload":{{"id":"{id}"}}}}' > "$rollout"
echo archived > "$CODEX_HOME/archived_sessions/native.jsonl"
ln -s "$rollout" "$FIXTURE/old-rollout"
sqlite3 "$CODEX_SQLITE_HOME/state_5.sqlite" "
    create table threads(id, cwd, title, updated_at, rollout_path, archived, model_provider);
    insert into threads values('{id}', '$PWD', 'fixture', 1, '$rollout', 0, 'fixture');
"
"#,
    ));
    f.ok(&["codex"]);
    let run = PathBuf::from(fs::read_to_string(f.dir.join("last-run")).unwrap());
    assert!(run.join("sessions").is_dir());
    assert!(run.join("archived_sessions/native.jsonl").is_file());
    assert_eq!(fs::read_dir(&run).unwrap().count(), 2);
    assert!(f.dir.join(".codex/config.toml").is_file());
    f.ok(&["codex", "--resume", &id]);
    assert!(!Path::new(&fs::read_to_string(f.dir.join("last-run")).unwrap()).exists());

    f.settings(json!({
        "skillsDir": "skills", "profilesDir": "profiles",
        "credentialHelpers": {"failed": {"command": "/usr/bin/false"}},
        "targets": {"broken": {"provider": "fixture",
            "harnesses": {"codex": {"env": {"TEST_TOKEN": {"helper": "failed"}}}}
        }}
    }));
    assert!(!f.run(&["codex", "--target", "broken"]).status.success());
    assert_eq!(
        fs::read_dir(f.dir.join(".local/state/kitrun/runs"))
            .unwrap()
            .count(),
        1
    );

    f.script("codex", "#!/nonexistent-kitrun-test-interpreter\n");
    let result = f
        .command("repo", &["codex"])
        .env("PATH", f.dir.join("bin"))
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("Starting codex"));
    assert_eq!(
        fs::read_dir(f.dir.join(".local/state/kitrun/runs"))
            .unwrap()
            .count(),
        1
    );

    f.codex_snapshot("exit 12");
    assert_eq!(f.run(&["codex"]).status.code(), Some(12));
    assert!(!Path::new(&fs::read_to_string(f.dir.join("last-run")).unwrap()).exists());
}

#[test]
fn launcher_interruption_defers_cleanup_until_native_child_exits() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.script(
        "codex",
        r#"#!/bin/sh
printf '%s' "$CODEX_HOME" > "$HOME/.last-run"
mv "$HOME/.last-run" "$HOME/last-run"
while [ -d "$HOME" ] && [ ! -f "$HOME/finish-native" ]; do sleep 0.05; done
test -f "$CODEX_HOME/config.toml" && touch "$HOME/native-finished"
"#,
    );
    let mut wrapper = f
        .command("repo", &["codex"])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let wait_for = |path: &Path| {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            if path.is_file() {
                break;
            }
            assert!(std::time::Instant::now() < deadline, "{}", path.display());
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    };
    let marker = f.dir.join("last-run");
    wait_for(&marker);
    let run = PathBuf::from(fs::read_to_string(marker).unwrap());
    wrapper.kill().unwrap();
    wrapper.wait().unwrap();
    f.script("kimi", "#!/bin/sh\nexit 0\n");
    f.ok(&["kimi"]);
    assert!(run.join("config.toml").is_file());
    fs::write(f.dir.join("finish-native"), "").unwrap();
    wait_for(&f.dir.join("native-finished"));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while run.exists() {
        assert!(std::time::Instant::now() < deadline, "{}", run.display());
        f.ok(&["kimi"]);
    }
}

#[test]
fn preview_reports_native_arguments_without_rendering_values() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let output = f.ok(&[
        "codex",
        "--dry-run",
        "--",
        "--model",
        "native-only-value",
        "private prompt",
    ]);
    let plan: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(plan["nativeArgumentsPresent"], true);
    assert!(plan["nativeArgumentNotice"].is_string());
    assert!(!output.contains("native-only-value"));
    assert!(!output.contains("private prompt"));
    assert!(!f.dir.join("last-run").exists());
}

#[test]
fn bundled_admin_rejects_yaml_aliases_in_selected_and_native_skills() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let cases = [
        (".config/kitrun/skills/alias/codex", true),
        (".codex/skills/alias", false),
        (".codex/skills/.system/alias", false),
        ("repo/.agents/skills/alias/codex", false),
    ];
    for (root, selected) in cases {
        let path = f.dir.join(root);
        fs::create_dir_all(&path).unwrap();
        fs::write(
            path.join("SKILL.md"),
            "---\n{name: \"kitrun-install-hook\", description: alias}\n---\n",
        )
        .unwrap();
        let mut args = vec!["codex", "-s", "profile:kitrun-admin"];
        if selected {
            args.extend(["-s", "skill:alias"]);
        }
        args.push("--dry-run");
        let result = f.run(&args);
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(!result.status.success(), "{root}: {stderr}");
        assert!(stderr.contains("kitrun-install-hook"), "{stderr}");
        assert!(stderr.contains(path.to_str().unwrap()), "{stderr}");
        fs::remove_dir_all(path).unwrap();
    }
}

#[test]
fn codex_relocates_typed_paths_and_replaces_inline_hooks() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let base = f.dir.join(".config/kitrun");
    fs::write(base.join("alt.toml"), "model_instructions_file='instructions.md'\njs_repl_node_module_dirs=['modules']\n[agents.helper]\nconfig_file='agent.toml'\n[[hooks.Stop]]\n[[hooks.Stop.hooks]]\ntype='command'\ncommand='old'\n").unwrap();
    f.settings(json!({"skillsDir":"skills", "profilesDir":"profiles", "harnesses":{"codex":{"baseConfig":"alt.toml", "hooks":[]}}}));
    f.codex_snapshot("");
    f.ok(&["codex"]);
    let config: toml_edit::DocumentMut = fs::read_to_string(f.dir.join("snapshot/config.toml"))
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(
        config["model_instructions_file"].as_str().unwrap(),
        base.join("instructions.md").to_str().unwrap()
    );
    assert_eq!(
        config["js_repl_node_module_dirs"][0].as_str().unwrap(),
        base.join("modules").to_str().unwrap()
    );
    assert_eq!(
        config["agents"]["helper"]["config_file"].as_str().unwrap(),
        base.join("agent.toml").to_str().unwrap()
    );
    assert!(config.get("hooks").and_then(|h| h.get("Stop")).is_none());
}

#[test]
fn codex_shares_new_and_existing_history_and_auth_paths() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.codex_snapshot(
        "printf first >> \"$CODEX_HOME/history.jsonl\"\nprintf auth > \"$CODEX_HOME/auth.json\"",
    );
    f.ok(&["codex"]);
    f.codex_snapshot("printf second >> \"$CODEX_HOME/history.jsonl\"\ntest \"$(cat \"$CODEX_HOME/auth.json\")\" = auth");
    f.ok(&["codex"]);
    assert_eq!(
        fs::read_to_string(f.dir.join(".codex/history.jsonl")).unwrap(),
        "firstsecond"
    );
    assert_eq!(
        fs::read_to_string(f.dir.join(".codex/auth.json")).unwrap(),
        "auth"
    );
}

#[test]
fn codex_rejects_legacy_profile_in_preview_and_launch() {
    let f = Fixture::new();
    f.ok(&["init"]);
    fs::create_dir_all(f.dir.join(".codex")).unwrap();
    fs::write(f.dir.join(".codex/config.toml"), "profile='old'\n").unwrap();
    for args in [&["codex", "--dry-run"][..], &["codex"][..]] {
        let output = f.run(args);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("legacy profile"));
    }
}

fn wait_until(path: &Path, ready: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while !ready() {
        assert!(std::time::Instant::now() < deadline, "{}", path.display());
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn orphaned_resume_reconciles_only_a_new_turn_from_its_own_launch() {
    for (milestone, before_kill) in [(false, false), (true, false), (true, true)] {
        let f = Fixture::new();
        f.ok(&["init"]);
        f.skill(".config/kitrun/skills", "orphaned");
        let native = f.dir.join(".codex");
        fs::create_dir(&native).unwrap();
        let id = "00000000-0000-4000-9000-000000000097";
        let other = "00000000-0000-4000-9000-000000000098";
        let turn = r#"{"type":"event_msg","payload":{"type":"task_complete"}}"#;
        let rollout = native.join("rollout.jsonl");
        fs::write(&rollout, format!("{turn}\n")).unwrap();
        assert!(
            Command::new("sqlite3")
                .arg(native.join("state_5.sqlite"))
                .arg(format!(
                    "create table threads(id, cwd, title, updated_at, rollout_path, archived, model_provider);
                    insert into threads values('{id}', '{}', 'fixture', 1, '{}', 0, 'fixture');
                    insert into threads values('{other}', '{}', 'other', 2, '{}', 0, 'fixture');",
                    f.dir.join("repo").display(),
                    rollout.display(),
                    f.dir.join("repo").display(),
                    rollout.display(),
                ))
                .status()
                .unwrap()
                .success()
        );
        f.script(
            "codex",
            &format!(
                r#"#!/bin/sh
for fd in 3 4 5 6 7 8 9; do eval "exec $fd>&-"; done
printf '%s' "$CODEX_HOME" > "$HOME/.orphan-run"
mv "$HOME/.orphan-run" "$HOME/orphan-run"
while [ -d "$HOME" ] && [ ! -f "$HOME/write-turn" ]; do sleep 0.02; done
if [ '{milestone}' = true ]; then
    printf '%s\n' '{turn}' >> "$HOME/.codex/rollout.jsonl"
fi
touch "$HOME/turn-written"
while [ -d "$HOME" ] && [ ! -f "$HOME/exit-native" ]; do sleep 0.02; done
exit 7
"#
            ),
        );
        let mut wrapper = f
            .command("repo", &["codex", "--resume", id, "-s", "orphaned"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let marker = f.dir.join("orphan-run");
        wait_until(&marker, || marker.is_file());
        let run = PathBuf::from(fs::read_to_string(&marker).unwrap());
        if before_kill {
            assert_eq!(
                unsafe { libc::kill(wrapper.id() as libc::pid_t, libc::SIGSTOP) },
                0
            );
            fs::write(f.dir.join("write-turn"), "").unwrap();
            let written = f.dir.join("turn-written");
            wait_until(&written, || written.is_file());
        }
        wrapper.kill().unwrap();
        wrapper.wait().unwrap();
        let blocked = f.run(&["codex", "--resume", id, "--dry-run"]);
        assert!(!blocked.status.success());
        assert!(String::from_utf8_lossy(&blocked.stderr).contains("still active"));
        f.ok(&["codex", "--resume", other, "--dry-run"]);
        f.script("kimi", "#!/bin/sh\nexit 0\n");
        f.ok(&["kimi"]);
        assert!(run.join("config.toml").is_file());
        if !before_kill {
            fs::write(f.dir.join("write-turn"), "").unwrap();
        }
        fs::write(f.dir.join("exit-native"), "").unwrap();
        wait_until(&run, || {
            f.ok(&["kimi"]);
            !run.exists()
        });
        let preview = f.ok(&["codex", "--resume", id, "--dry-run"]);
        assert_eq!(preview.contains("orphaned"), milestone, "{preview}");
    }
}

#[test]
fn orphaned_new_codex_session_owns_its_observed_id_until_native_exit() {
    for observed in [false, true] {
        let f = Fixture::new();
        f.ok(&["init"]);
        f.skill(".config/kitrun/skills", "original");
        let native = f.dir.join(".codex");
        fs::create_dir(&native).unwrap();
        let id = "00000000-0000-4000-9000-000000000096";
        let other = "00000000-0000-4000-9000-000000000095";
        let rollout = native.join("other.jsonl");
        fs::write(&rollout, "existing rollout").unwrap();
        assert!(
            Command::new("sqlite3")
                .arg(native.join("state_5.sqlite"))
                .arg(format!(
                    "create table threads(id, cwd, title, updated_at, rollout_path, archived, model_provider);
                    insert into threads values('{other}', '{}', 'other', 1, '{}', 0, 'fixture');",
                    f.dir.join("repo").display(),
                    rollout.display(),
                ))
                .status()
                .unwrap()
                .success()
        );
        let id_key: String = id.bytes().map(|byte| format!("{byte:02x}")).collect();
        let record = f
            .dir
            .join(".local/state/kitrun/history/636f646578")
            .join(format!("{id_key}.json"));
        f.script(
            "codex",
            &format!(
                r#"#!/bin/sh
[ "$2" != resume ] || exit 0
for fd in 3 4 5 6 7 8 9; do eval "exec $fd>&-"; done
printf '%s' "$CODEX_HOME" > "$HOME/.orphan-run"
mv "$HOME/.orphan-run" "$HOME/orphan-run"
while [ -d "$HOME" ] && [ ! -f "$HOME/create-session" ]; do sleep 0.02; done
mkdir -p "$CODEX_HOME/sessions"
rollout="$CODEX_HOME/sessions/rollout-2026-12-29T00-00-00-{id}.jsonl"
touch "$rollout"
sqlite3 "$CODEX_SQLITE_HOME/state_5.sqlite" "insert into threads values('{id}', '$PWD', 'fixture', 1, '$rollout', 0, 'fixture');"
touch "$HOME/session-indexed"
while [ -d "$HOME" ] && [ ! -f "$HOME/write-header" ]; do sleep 0.02; done
printf '%s\n' '{{"type":"session_meta","payload":{{"id":"{id}"}}}}' > "$rollout"
touch "$HOME/session-created"
while [ -d "$HOME" ] && [ ! -f "$HOME/exit-native" ]; do sleep 0.02; done
exit 7
"#
            ),
        );
        let mut wrapper = f
            .command("repo", &["codex", "-s", "original"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let marker = f.dir.join("orphan-run");
        wait_until(&marker, || marker.is_file());
        let run = PathBuf::from(fs::read_to_string(&marker).unwrap());
        f.ok(&["codex", "--resume", other, "--dry-run"]);
        f.ok(&["codex", "--resume", other]);
        if observed {
            fs::write(f.dir.join("create-session"), "").unwrap();
            fs::write(f.dir.join("write-header"), "").unwrap();
            wait_until(&record, || record.is_file());
            let blocked = f.run(&["codex", "--resume", id, "--dry-run"]);
            assert!(!blocked.status.success());
            assert!(String::from_utf8_lossy(&blocked.stderr).contains("Cannot lock"));
        }
        wrapper.kill().unwrap();
        wrapper.wait().unwrap();
        if !observed {
            fs::write(f.dir.join("create-session"), "").unwrap();
            let indexed = f.dir.join("session-indexed");
            wait_until(&indexed, || indexed.is_file());
            let blocked = f.run(&["codex", "--resume", id, "--dry-run"]);
            assert!(!blocked.status.success());
            assert!(String::from_utf8_lossy(&blocked.stderr).contains("still active"));
            f.ok(&["codex", "--resume", other, "--dry-run"]);
            fs::write(f.dir.join("write-header"), "").unwrap();
        }
        let created = f.dir.join("session-created");
        wait_until(&created, || created.is_file());
        let blocked = f.run(&["codex", "--resume", id, "--dry-run"]);
        assert!(!blocked.status.success());
        assert!(String::from_utf8_lossy(&blocked.stderr).contains("still active"));
        f.script("kimi", "#!/bin/sh\nexit 0\n");
        f.ok(&["kimi"]);
        assert!(run.join("config.toml").is_file());
        fs::write(f.dir.join("exit-native"), "").unwrap();
        wait_until(&run, || {
            f.ok(&["kimi"]);
            !run.join("config.toml").exists()
        });
        let preview = f.ok(&["codex", "--resume", id, "--dry-run"]);
        assert!(preview.contains("original"), "{preview}");
        assert!(run.join("sessions").is_dir());
    }
}

#[test]
fn unidentified_kimi_launch_allows_existing_and_saved_sessions_to_resume() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let existing = "session_existing";
    let new = "session_new";
    let add_session = |id| {
        let dir = f.dir.join(".kimi-code/sessions/workspace").join(id);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("state.json"),
            json!({"id": id, "cwd": f.dir.join("repo")}).to_string(),
        )
        .unwrap();
    };
    add_session(existing);
    f.script(
        "kimi",
        r#"#!/bin/sh
[ "$1" != --session ] || exit 0
case "$1" in
    session_*)
        session="$KIMI_CODE_HOME/sessions/workspace/$1"
        mkdir -p "$session" || exit 1
        printf '{"id":"%s","cwd":"%s"}' "$1" "$PWD" > "$session/state.json"
        printf '{"session_id":"%s"}' "$1" > "${KIMI_CODE_HOME%/kimi-home}/kimi-session.json"
        exit 0
        ;;
esac
for fd in 3 4 5 6 7 8 9; do eval "exec $fd>&-"; done
printf '%s' "${KIMI_CODE_HOME%/kimi-home}" > "$HOME/.kimi-run"
mv "$HOME/.kimi-run" "$HOME/kimi-run"
while [ -d "$HOME" ] && [ ! -f "$HOME/exit-native" ]; do sleep 0.02; done
touch "$HOME/native-exited"
"#,
    );
    let mut wrapper = f
        .command("repo", &["kimi"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let marker = f.dir.join("kimi-run");
    wait_until(&marker, || marker.is_file());
    let run = PathBuf::from(fs::read_to_string(&marker).unwrap());
    f.ok(&["kimi", "--resume", existing, "--dry-run"]);
    f.ok(&["kimi", "--resume", existing]);

    let first = "session_first_saved";
    let second = "session_second_saved";
    for id in [first, second] {
        f.ok(&["kimi", "--", id]);
        f.ok(&["kimi", "--resume", id, "--dry-run"]);
        f.ok(&["kimi", "--resume", id]);
    }
    for args in [
        &["kimi", "--resume"][..],
        &["kimi", "--resume", "--dry-run"],
    ] {
        let mut picker = f
            .command("repo", args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        picker.stdin.take().unwrap().write_all(b"1\n").unwrap();
        let picked = picker.wait_with_output().unwrap();
        assert!(
            picked.status.success(),
            "{}",
            String::from_utf8_lossy(&picked.stderr)
        );
    }
    wrapper.kill().unwrap();
    wrapper.wait().unwrap();
    add_session(new);
    let blocked = f.run(&["kimi", "--resume", new, "--dry-run"]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("still active"));
    f.ok(&["kimi", "--resume", existing, "--dry-run"]);

    fs::write(
        run.join("kimi-session.json"),
        json!({"session_id": new}).to_string(),
    )
    .unwrap();
    let blocked = f.run(&["kimi", "--resume", new]);
    assert!(!blocked.status.success());
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("still active"));
    fs::write(run.join("kimi-session.json"), "{").unwrap();
    fs::write(f.dir.join("exit-native"), "").unwrap();
    let exited = f.dir.join("native-exited");
    wait_until(&exited, || exited.is_file());
    wait_until(&run, || {
        f.run(&["kimi", "--resume", new, "--dry-run"])
            .status
            .success()
    });
    f.ok(&["kimi", "--resume", existing, "--dry-run"]);
    f.ok(&["kimi", "--resume", existing]);
}

#[test]
fn codex_file_oauth_round_trips_and_merges_overlapping_runs() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let native = f.dir.join(".codex/.credentials.json");
    f.script(
        "codex",
        r#"#!/bin/sh
    store="$CODEX_HOME/.credentials.json"
    case "$2" in
        first)
            [ ! -e "$store" ] || exit 5
            umask 077
            printf '%s' '{"existing":1}' > "$store"
            ;;
        waiting)
            [ "$(cat "$store")" = '{"existing":1}' ] || exit 6
            touch "$HOME/waiting"
            i=0
            while [ ! -e "$HOME/release" ]; do
                i=$((i + 1))
                [ "$i" -lt 200 ] || exit 7
                sleep 0.025
            done
            printf '%s' '{"existing":1,"waiting":2,"contested":"late"}' > "$store"
            ;;
        overlapping)
            printf '%s' '{"overlap":3,"contested":"first"}' > "$store"
            ;;
        delete)
            rm "$store"
            ;;
    esac
    "#,
    );
    f.ok(&["codex", "--", "first"]);
    assert_eq!(fs::read_to_string(&native).unwrap(), r#"{"existing":1}"#);
    assert_eq!(
        fs::metadata(&native).unwrap().permissions().mode() & 0o777,
        0o600
    );

    let waiting = f
        .command("repo", &["codex", "--", "waiting"])
        .stderr(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if f.dir.join("waiting").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(f.dir.join("waiting").exists());
    f.ok(&["codex", "--", "overlapping"]);
    fs::write(f.dir.join("release"), "").unwrap();
    let output = waiting.wait_with_output().unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("concurrent changes"));
    assert_eq!(
        serde_json::from_slice::<Value>(&fs::read(&native).unwrap()).unwrap(),
        json!({"overlap":3,"waiting":2,"contested":"first"})
    );
    f.ok(&["codex", "--", "delete"]);
    assert!(!native.exists());
}

#[test]
fn codex_rebases_typed_config_paths_and_keeps_unrelated_hook_configuration() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.settings(json!({
        "skillsDir":"skills", "profilesDir":"profiles",
        "harnesses":{"codex":{"baseConfig":"alternate/config.toml"}}
    }));
    let base = f.dir.join(".config/kitrun/alternate");
    fs::create_dir_all(&base).unwrap();
    let config = base.join("config.toml");
    let input = r#"
model_instructions_file = "instructions.md"
[sandbox_workspace_write]
writable_roots = ["writable"]
[agents.worker]
config_file = "agent.toml"
[model_providers.custom.auth]
cwd = "provider"
[mcp_servers.custom]
cwd = "server"
[otel.exporter.otlp-http.tls]
ca-certificate = "certificate.pem"
[[skills.config]]
path = "skills/one/SKILL.md"
enabled = false
[hooks]
other = "preserved"
Stop = []
"#;
    fs::write(&config, input).unwrap();
    f.codex_snapshot("");
    f.ok(&["codex", "--hooks="]);
    let staged = fs::read_to_string(f.dir.join("snapshot/config.toml")).unwrap();
    for file in [
        "instructions.md",
        "writable",
        "agent.toml",
        "provider",
        "server",
        "certificate.pem",
        "skills/one/SKILL.md",
    ] {
        assert!(
            staged.contains(base.join(file).to_str().unwrap()),
            "{staged}"
        );
    }
    assert!(staged.contains(r#"other = "preserved""#));
    assert!(!staged.contains("Stop ="));
    fs::write(&config, format!("profile = 'retired'\n{input}")).unwrap();
    let output = f.run(&["codex", "--dry-run"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("legacy profile setting"));
}

#[test]
fn codex_recovers_file_oauth_changes_after_wrapper_exit() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.script(
        "codex",
        r#"#!/bin/sh
    [ "$2" = "holding" ] || exit 0
    printf '%s' '{"recovered":true}' > "$CODEX_HOME/.credentials.json"
    touch "$HOME/credential-written"
    i=0
    while [ ! -e "$HOME/release" ]; do
        i=$((i + 1))
        [ "$i" -lt 200 ] || exit 7
        sleep 0.025
    done
    "#,
    );
    let mut wrapper = f
        .command("repo", &["codex", "--", "holding"])
        .spawn()
        .unwrap();
    for _ in 0..200 {
        if f.dir.join("credential-written").exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert!(f.dir.join("credential-written").exists());
    wrapper.kill().unwrap();
    wrapper.wait().unwrap();

    let native = f.dir.join(".codex/.credentials.json");
    assert!(!native.exists());
    fs::write(f.dir.join("release"), "").unwrap();
    for _ in 0..200 {
        f.ok(&["codex"]);
        if native.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    assert_eq!(fs::read_to_string(native).unwrap(), r#"{"recovered":true}"#);
}

#[test]
fn nested_profiles_preserve_bare_skill_members_and_reject_cycles() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill(".config/kitrun/skills", "leaf");
    let profiles = f.dir.join(".config/kitrun/profiles/skills");
    fs::write(profiles.join("outer.jsonc"), r#"["profile:inner"]"#).unwrap();
    fs::write(profiles.join("inner.jsonc"), r#"["leaf"]"#).unwrap();
    fs::write(profiles.join("leaf.jsonc"), r#"["profile:outer"]"#).unwrap();
    let preview = f.ok(&["codex", "-s", "profile:outer", "--dry-run"]);
    assert!(preview.contains("leaf"));
    f.script("codex", "#!/bin/sh\nexit 0\n");
    f.ok(&["codex", "-s", "profile:outer"]);
    fs::write(profiles.join("inner.jsonc"), r#"["profile:outer"]"#).unwrap();
    for args in [
        &["codex", "-s", "profile:outer", "--dry-run"][..],
        &["codex", "-s", "profile:outer"][..],
    ] {
        let output = f.run(args);
        assert!(!output.status.success());
        assert!(String::from_utf8_lossy(&output.stderr).contains("outer -> inner -> outer"));
    }
}

#[test]
fn native_skill_identities_checked_after_variant_and_repository_precedence() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill(".config/kitrun/skills", "alpha");
    f.skill(".config/kitrun/skills", "beta");
    let root = f.dir.join(".config/kitrun/skills");
    let manifest = "---\nname: palette-guide\ndescription: test\n---\nTest";
    for name in ["alpha", "beta"] {
        fs::write(root.join(name).join("SKILL.md"), manifest).unwrap();
    }
    for args in [
        &["codex", "-s", "alpha,beta", "--dry-run"][..],
        &["codex", "-s", "alpha,beta"][..],
    ] {
        let output = f.run(args);
        assert!(!output.status.success());
        let err = String::from_utf8_lossy(&output.stderr);
        assert!(
            err.contains("palette-guide") && err.contains("alpha") && err.contains("beta"),
            "{err}"
        );
    }
    for name in ["alpha", "beta"] {
        let variant = root.join(name).join("codex");
        fs::create_dir_all(&variant).unwrap();
        fs::write(variant.join("SKILL.md"), manifest).unwrap();
        fs::write(
            root.join(name).join("SKILL.md"),
            format!("---\nname: {name}\n---\n"),
        )
        .unwrap();
    }
    assert!(
        !f.run(&["codex", "-s", "alpha,beta", "--dry-run"])
            .status
            .success()
    );
    f.skill("repo/.agents/skills", "alpha");
    let preview = f.ok(&["codex", "-s", "alpha,beta", "--dry-run"]);
    assert!(preview.contains("repository"));
    f.script("codex", "#!/bin/sh\nexit 0\n");
    f.ok(&["codex", "-s", "alpha,beta"]);
}

#[test]
fn repository_shadows_all_same_folder_personal_skills_before_collision_check() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill(".config/kitrun/skills/one", "shared");
    f.skill(".config/kitrun/skills/two", "shared");
    f.skill("repo/.agents/skills", "shared");
    f.ok(&[
        "codex",
        "-s",
        "skill:one/shared,skill:two/shared",
        "--dry-run",
    ]);
    assert!(
        !f.run(&[
            "codex",
            "-s",
            "skill:one/shared,skill:two/shared",
            "--ignore",
            "repo-skills",
            "--dry-run"
        ])
        .status
        .success()
    );
}

#[test]
fn installer_external_staging_is_invisible_and_publication_can_invalidate_selectors() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let profiles = f.dir.join(".config/kitrun/profiles");
    f.skill(".config/kitrun/skills/work", "style");
    let hook = profiles.join("hooks/work/style/codex");
    fs::create_dir_all(&hook).unwrap();
    fs::write(hook.join("hooks.json"), r#"{"hooks":{}}"#).unwrap();
    fs::create_dir_all(profiles.join("instructions/work")).unwrap();
    fs::write(profiles.join("instructions/work/style.md"), "original").unwrap();
    fs::write(profiles.join("skills/default.jsonc"), r#"["style"]"#).unwrap();
    f.settings(json!({"skillsDir":"skills","profilesDir":"profiles",
        "standingInstructions":["style"],
        "harnesses":{"codex":{"skills":["profile:default"],"hooks":["style"]}}}));
    let before: Value = serde_json::from_str(&f.ok(&["codex", "--dry-run"])).unwrap();
    let broad = [
        "codex",
        "-s",
        "skill:work/*",
        "-H",
        "hook:work/*",
        "-i",
        "instruction:work/*",
        "--dry-run",
    ];
    let before_glob: Value = serde_json::from_str(&f.ok(&broad)).unwrap();

    f.skill(".config/kitrun/offline", "new");
    let staged_hook = f.dir.join(".config/kitrun/offline/hook/codex");
    fs::create_dir_all(&staged_hook).unwrap();
    fs::write(staged_hook.join("hooks.json"), r#"{"hooks":{}}"#).unwrap();
    fs::write(f.dir.join(".config/kitrun/offline/new.md"), "staged").unwrap();
    let paused: Value = serde_json::from_str(&f.ok(&broad)).unwrap();
    assert_eq!(before_glob, paused);
    let paused_default: Value = serde_json::from_str(&f.ok(&["codex", "--dry-run"])).unwrap();
    assert_eq!(before, paused_default);

    for (staged, published) in [
        ("offline/new", "skills/work/new"),
        ("offline/hook", "profiles/hooks/work/new"),
        ("offline/new.md", "profiles/instructions/work/new.md"),
    ] {
        fs::rename(
            f.dir.join(".config/kitrun").join(staged),
            f.dir.join(".config/kitrun").join(published),
        )
        .unwrap();
    }
    let after: Value = serde_json::from_str(&f.ok(&broad)).unwrap();
    for key in ["skills", "hooks", "instructions"] {
        assert_eq!(
            after[key].as_array().unwrap().len(),
            before_glob[key].as_array().unwrap().len() + 1,
            "{key}"
        );
    }
    // Each separate publication can break an existing configured bare selector.
    for (root, destination) in [
        ("skills/work", "skills/other/style"),
        ("profiles/hooks/work", "profiles/hooks/other/style"),
        (
            "profiles/instructions/work",
            "profiles/instructions/other/style.md",
        ),
    ] {
        let base = f.dir.join(".config/kitrun");
        let src = if root.starts_with("profiles/instructions") {
            base.join(root).join("new.md")
        } else {
            base.join(root).join("new")
        };
        let dst = base.join(destination);
        fs::create_dir_all(dst.parent().unwrap()).unwrap();
        fs::rename(&src, &dst).unwrap();
        let failed = f.run(&["codex", "--dry-run"]);
        assert!(!failed.status.success());
        assert!(String::from_utf8_lossy(&failed.stderr).contains("ambiguous"));
        fs::rename(dst, src).unwrap();
    }
}

#[test]
fn installer_hook_default_changes_native_inheritance_to_selected_set() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let hook = f.dir.join(".config/kitrun/profiles/hooks/notify/codex");
    fs::create_dir_all(&hook).unwrap();
    fs::write(hook.join("hooks.json"), r#"{"hooks":{}}"#).unwrap();
    f.settings(json!({"skillsDir":"skills","profilesDir":"profiles"}));
    let before: Value = serde_json::from_str(&f.ok(&["codex", "--dry-run"])).unwrap();
    assert_eq!(before["sources"]["hooks"], "native");
    f.settings(json!({"skillsDir":"skills","profilesDir":"profiles",
        "harnesses":{"codex":{"hooks":["hook:notify"]}}}));
    let after: Value = serde_json::from_str(&f.ok(&["codex", "--dry-run"])).unwrap();
    assert_eq!(after["sources"]["hooks"], "settings");
    assert_eq!(after["hooks"][0]["name"], "notify");
}

#[test]
fn installer_new_nested_skill_can_make_bare_profile_name_ambiguous() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill(".config/kitrun/skills", "existing");
    fs::write(
        f.dir.join(".config/kitrun/profiles/skills/style.jsonc"),
        r#"["existing"]"#,
    )
    .unwrap();
    f.settings(json!({"skillsDir":"skills","profilesDir":"profiles",
        "harnesses":{"codex":{"skills":["style"]}}}));
    f.ok(&["codex", "--dry-run"]);
    f.skill(".config/kitrun/skills/work", "style");
    let failed = f.run(&["codex", "--dry-run"]);
    assert!(!failed.status.success());
    assert!(String::from_utf8_lossy(&failed.stderr).contains("ambiguous style"));
}

#[test]
fn ambiguous_idle_codex_association_allows_exact_adoption() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let cwd = f.dir.join("repo").canonicalize().unwrap();
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(&cwd)
            .status()
            .unwrap()
            .success()
    );
    let native = f.dir.join(".codex");
    fs::create_dir(&native).unwrap();
    let db = native.join("state_5.sqlite");
    let run = f
        .dir
        .join(".local/state/kitrun/runs")
        .join(uuid::Uuid::new_v4().to_string());
    let sessions = run.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let first = "00000000-0000-4000-9000-000000000095";
    let second = "00000000-0000-4000-9000-000000000096";
    let mut sql =
        String::from("create table threads(id, cwd, title, updated_at, archived, rollout_path);");
    for id in [first, second] {
        let rollout = sessions.join(format!("rollout-fixture-{id}.jsonl"));
        fs::write(
            &rollout,
            format!("{{\"type\":\"session_meta\",\"payload\":{{\"id\":\"{id}\"}}}}\n"),
        )
        .unwrap();
        sql.push_str(&format!(
            "insert into threads values('{id}', '{}', 'fixture', 1, 0, '{}');",
            cwd.display(),
            rollout.display()
        ));
    }
    assert!(
        Command::new("sqlite3")
            .arg(&db)
            .arg(sql)
            .status()
            .unwrap()
            .success()
    );
    let pending = run.join(".kitrun-history-v1");
    fs::write(&pending, json!({"store": db, "launch": {"New": {"harness": "codex", "id": null, "cwd": cwd, "scope": cwd, "selection": {"skills": []}}}}).to_string()).unwrap();
    let preview = f.run(&["codex", "--resume", first, "--dry-run"]);
    assert!(
        preview.status.success(),
        "{}",
        String::from_utf8_lossy(&preview.stderr)
    );
    assert!(String::from_utf8_lossy(&preview.stderr).contains("Multiple Codex rollout IDs"));
    assert!(pending.is_file());
    f.codex_snapshot("");
    let actual = f.run(&["codex", "--resume", first]);
    assert!(
        actual.status.success(),
        "{}",
        String::from_utf8_lossy(&actual.stderr)
    );
    assert!(String::from_utf8_lossy(&actual.stderr).contains("Multiple Codex rollout IDs"));
    assert!(!pending.exists());
    f.ok(&["codex", "--resume", second, "--dry-run"]);
}

#[test]
fn resume_preview_uses_pending_association_without_persisting_history() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill(".config/kitrun/skills", "remembered");
    let cwd = f.dir.join("repo").canonicalize().unwrap();
    assert!(
        Command::new("git")
            .args(["init", "-q"])
            .current_dir(&cwd)
            .status()
            .unwrap()
            .success()
    );
    let native = f.dir.join(".codex");
    fs::create_dir(&native).unwrap();
    let db = native.join("state_5.sqlite");
    let rollout = native.join("rollout.jsonl");
    fs::write(&rollout, "").unwrap();
    let id = "00000000-0000-4000-9000-000000000095";
    assert!(
        Command::new("sqlite3")
            .arg(&db)
            .arg(format!(
                "create table threads(id, cwd, title, updated_at, archived, rollout_path);
                 insert into threads values('{id}', '{}', 'fixture', 1, 0, '{}');",
                cwd.display(),
                rollout.display(),
            ))
            .status()
            .unwrap()
            .success()
    );
    let state = f.dir.join(".local/state/kitrun");
    let history = state.join("history");
    let preview = f.ok(&["codex", "--resume", id, "--dry-run"]);
    assert!(!preview.contains("remembered"));
    assert!(!history.exists());

    let run = state.join("runs").join(uuid::Uuid::new_v4().to_string());
    fs::create_dir_all(&run).unwrap();
    let pending = run.join(".kitrun-history-v1");
    let metadata = json!({
        "store": db,
        "launch": {"New": {
            "harness": "codex", "id": id, "cwd": cwd, "scope": cwd,
            "selection": {"skills": ["remembered"]}
        }}
    })
    .to_string();
    fs::write(&pending, &metadata).unwrap();

    f.ok(&["codex", "--dry-run"]);
    let exact = f.ok(&["codex", "--resume", id, "--dry-run"]);
    let mut picker = f
        .command("repo", &["codex", "--resume", "--dry-run"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    picker.stdin.take().unwrap().write_all(b"1\n").unwrap();
    let picked = picker.wait_with_output().unwrap();
    assert!(
        picked.status.success(),
        "{}",
        String::from_utf8_lossy(&picked.stderr)
    );
    assert_eq!(picked.stdout, exact.as_bytes());
    let plan: Value = serde_json::from_str(&exact).unwrap();
    assert_eq!(plan["sources"]["skills"], "saved-selection");
    assert!(exact.contains("remembered"));
    assert!(!history.exists());
    assert_eq!(fs::read_to_string(&pending).unwrap(), metadata);

    f.codex_snapshot("");
    f.ok(&["codex", "--resume", id]);
    assert!(!pending.exists());
    assert!(history.is_dir());
    assert_eq!(f.ok(&["codex", "--resume", id, "--dry-run"]), exact);
}

#[test]
fn repository_manifest_identity_shadows_personal_aliases() {
    let f = Fixture::new();
    f.ok(&["init"]);
    let personal = ".config/kitrun/skills";
    let repository = "repo/.agents/skills";
    for (root, folder) in [(personal, "one"), (personal, "two"), (repository, "winner")] {
        f.skill(root, folder);
        fs::write(
            f.dir.join(root).join(folder).join("SKILL.md"),
            "---\nname: palette-guide\n---\n",
        )
        .unwrap();
    }
    let preview: serde_json::Value =
        serde_json::from_str(&f.ok(&["codex", "-s", "one,two", "--dry-run"])).unwrap();
    let skills = preview["skills"].as_array().unwrap();
    assert_eq!(skills.len(), 1);
    assert_eq!(skills[0]["name"], "winner");
    assert_eq!(preview["shadowedSkills"].as_array().unwrap().len(), 2);
    f.skill(repository, "duplicate");
    fs::write(
        f.dir.join(repository).join("duplicate/SKILL.md"),
        "---\nname: palette-guide\n---\n",
    )
    .unwrap();
    let output = f.run(&["codex", "-s", "one", "--dry-run"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("palette-guide"));
    f.script("codex", "#!/bin/sh\nexit 0\n");
    f.ok(&["codex"]);
}

#[test]
fn skill_profiles_expand_deep_shared_subtrees_once() {
    let f = Fixture::new();
    f.ok(&["init"]);
    f.skill(".config/kitrun/skills", "leaf");
    let profiles = f.dir.join(".config/kitrun/profiles/skills");
    for index in 0..2400 {
        let next = index + 1;
        let members = if next == 2400 {
            r#"["leaf"]"#.to_owned()
        } else if index < 30 {
            format!(r#"["profile:p{next}", "profile:alias{index}"]"#)
        } else {
            format!(r#"["profile:p{next}"]"#)
        };
        fs::write(profiles.join(format!("p{index}.jsonc")), members).unwrap();
        if index < 30 {
            fs::write(
                profiles.join(format!("alias{index}.jsonc")),
                format!(r#"["profile:p{next}"]"#),
            )
            .unwrap();
        }
    }
    let preview: serde_json::Value =
        serde_json::from_str(&f.ok(&["codex", "-s", "profile:p0,profile:p30", "--dry-run"]))
            .unwrap();
    assert_eq!(preview["skills"].as_array().unwrap()[0]["name"], "leaf");
}

#[test]
fn claude_disables_excluded_repository_folder_and_manifest_names() {
    let f = Fixture::new();
    f.ok(&["init"]);
    for (root, folder) in [
        (".config/kitrun/skills", "personal-alias"),
        ("repo/.claude/skills", "project-alias"),
    ] {
        f.skill(root, folder);
        fs::write(
            f.dir.join(root).join(folder).join("SKILL.md"),
            "---\nname: shared-name\n---\n",
        )
        .unwrap();
    }
    f.script(
        "claude",
        r#"#!/bin/sh
while [ "$#" -gt 0 ]; do
    case "$1" in
        --plugin-dir)
            [ -f "$2/skills/personal-alias/SKILL.md" ] || exit 2
            plugin=yes
            shift ;;
        --settings) cat "$2"; shift ;;
    esac
    shift
done
[ "$plugin" = yes ]
"#,
    );
    let overlay: Value =
        serde_json::from_str(&f.ok(&["claude", "-s", "personal-alias", "--ignore", "repo-skills"]))
            .unwrap();
    assert_eq!(overlay["skillOverrides"]["project-alias"], "off");
    assert_eq!(overlay["skillOverrides"]["shared-name"], "off");
}

#[test]
fn codex_rekeys_symlinked_hook_sources_as_native_codex_identifies_them() {
    use std::os::unix::fs::symlink;

    let f = Fixture::new();
    f.ok(&["init"]);
    f.codex_snapshot("");
    let real_home = f.dir.join("native");
    let default_home = f.dir.join(".codex");
    let dotfiles = f.dir.join("dotfiles");
    fs::create_dir(&real_home).unwrap();
    fs::create_dir(&dotfiles).unwrap();
    symlink(&real_home, &default_home).unwrap();

    let real_home_key = real_home.canonicalize().unwrap();
    let dotfiles_key = dotfiles.canonicalize().unwrap();
    let mut config = String::new();
    let mut profile = String::new();
    for (name, state) in [
        ("config.toml", &mut config),
        ("work.config.toml", &mut profile),
    ] {
        state.push_str("[hooks.state]\n");
        for (path, hash) in [
            (default_home.join(name), "default"),
            (real_home_key.join(name), "explicit"),
            (dotfiles_key.join(name), "ignored"),
        ] {
            state.push_str(&format!(
                "\"{}:stop:0:0\" = {{ trusted_hash = \"{hash}\" }}\n",
                path.display()
            ));
        }
        fs::write(dotfiles.join(name), state).unwrap();
        symlink(dotfiles.join(name), real_home.join(name)).unwrap();
    }
    let hooks = dotfiles.join("hooks.json");
    fs::write(&hooks, r#"{"hooks":{}}"#).unwrap();
    symlink(&hooks, real_home.join("hooks.json")).unwrap();
    for (path, hash) in [
        (default_home.join("hooks.json"), "default"),
        (real_home_key.join("hooks.json"), "explicit"),
        (hooks.canonicalize().unwrap(), "ignored"),
    ] {
        profile.push_str(&format!(
            "\"{}:stop:0:0\" = {{ trusted_hash = \"{hash}\" }}\n",
            path.display()
        ));
    }
    fs::write(dotfiles.join("work.config.toml"), profile).unwrap();

    for explicit in [false, true] {
        let mut command = f.command("repo", &["codex", "--", "--profile", "work"]);
        if explicit {
            command.env("CODEX_HOME", &default_home);
        }
        let output = command.output().unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let run = PathBuf::from(fs::read_to_string(f.dir.join("last-run")).unwrap());
        let hash = if explicit { "explicit" } else { "default" };
        for (layer, names) in [
            ("config.toml", &["config.toml"][..]),
            ("work.config.toml", &["work.config.toml", "hooks.json"][..]),
        ] {
            let staged = fs::read_to_string(f.dir.join("snapshot").join(layer))
                .unwrap()
                .parse::<toml_edit::DocumentMut>()
                .unwrap();
            for name in names {
                let key = format!("{}:stop:0:0", run.join(name).display());
                assert_eq!(
                    staged["hooks"]["state"][&key]["trusted_hash"].as_str(),
                    Some(hash)
                );
            }
        }
    }
}

#[test]
fn explicit_update_installs_the_selected_version_at_the_active_path() {
    let f = Fixture::new();
    let bin = f.dir.join("bin/kitrun");
    fs::copy(env!("CARGO_BIN_EXE_kitrun"), &bin).unwrap();
    f.script("curl", "#!/bin/sh\ncat \"$HOME/index\"\n");
    let update = || {
        Command::new(&bin)
            .arg("update")
            .env_clear()
            .env("HOME", &f.dir)
            .env("PATH", format!("{}/bin:/usr/bin:/bin", f.dir.display()))
            .env("KITRUN_NO_UPDATE_CHECK", "1")
            .output()
            .unwrap()
    };
    let index = f.dir.join("index");
    fs::write(
        &index,
        format!(
            r#"{{"vers":"{}","yanked":false}}"#,
            env!("CARGO_PKG_VERSION")
        ),
    )
    .unwrap();
    assert!(update().status.success());
    fs::write(&index, r#"{"vers":"50.2.1","yanked":false}"#).unwrap();
    f.script("cargo", "#!/bin/sh\nexit 1\n");
    assert!(!update().status.success());
    assert!(
        Command::new(&bin)
            .arg("--version")
            .output()
            .unwrap()
            .status
            .success()
    );
    f.script("cargo", r#"#!/bin/sh
set -eu
[ "$1 $2 $3 $4 $5 $6 $7 $8" = "install --locked --registry crates-io --version =50.2.1 --force --root" ]
[ "${10}" = kitrun ]
mkdir -p "$9/bin"
printf '#!/bin/sh\necho kitrun 50.2.1\n' > "$9/bin/kitrun"
chmod +x "$9/bin/kitrun"
"#);
    let result = update();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert_eq!(
        Command::new(bin).arg("--version").output().unwrap().stdout,
        b"kitrun 50.2.1\n"
    );
}

#[test]
fn automated_launches_skip_the_lookup_even_with_a_terminal() {
    use std::os::fd::FromRawFd;

    let f = Fixture::new();
    f.ok(&["init"]);
    f.script("curl", "#!/bin/sh\ntouch \"$HOME/lookup\"\nexit 1\n");
    f.script("codex", "#!/bin/sh\ntest \"$KITRUN_AGENT_SESSION\" = 1\n");
    let mut master = -1;
    let mut slave = -1;
    // openpty initializes both descriptors on success. Each File takes ownership once.
    let result = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    assert_eq!(result, 0);
    let _master = unsafe { fs::File::from_raw_fd(master) };
    let terminal = unsafe { fs::File::from_raw_fd(slave) };
    for key in [
        "CI",
        "CODEX_THREAD_ID",
        "CLAUDECODE",
        "OPENCODE",
        "KIMI_SESSION_ID",
        "GROK_SESSION_ID",
        "KITRUN_AGENT_SESSION",
        "KITRUN_NO_UPDATE_CHECK",
    ] {
        let status = f
            .command("repo", &["codex"])
            .env(key, "1")
            .stdin(terminal.try_clone().unwrap())
            .stdout(terminal.try_clone().unwrap())
            .stderr(terminal.try_clone().unwrap())
            .status()
            .unwrap();
        assert!(status.success(), "{key}");
        assert!(!f.dir.join("lookup").exists(), "{key}");
        assert!(
            !f.dir.join(".local/state/kitrun/update-check").exists(),
            "{key}"
        );
    }
    assert!(f.run(&["codex"]).status.success());
    assert!(!f.dir.join("lookup").exists());
}

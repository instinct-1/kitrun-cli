use serde_json::{Value, json};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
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
        f.script("codex","#!/bin/sh\nprintf '%s\\n' \"$CODEX_HOME\" > \"$HOME/last-run\"\nprintf '%s\\n' \"$@\" > \"$HOME/argv\"\n[ \"$TEST_TOKEN\" = 'fixture value' ]\n");
        f
    }
    fn script(&self, name: &str, text: &str) {
        let p = self.dir.join("bin").join(name);
        fs::write(&p, text).unwrap();
        fs::set_permissions(p, fs::Permissions::from_mode(0o700)).unwrap();
    }
    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_kitrun"))
            .args(args)
            .env_clear()
            .env("HOME", &self.dir)
            .env("FIXTURE", &self.dir)
            .env(
                "PATH",
                format!("{}:/usr/bin:/bin", self.dir.join("bin").display()),
            )
            .current_dir(self.dir.join("repo"))
            .output()
            .unwrap()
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
    let run = fs::read_to_string(f.dir.join("last-run")).unwrap();
    let run = Path::new(run.trim());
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
        "profile='custom'\nmodel='base'\n[profiles.custom]\nmodel='custom-model'\n",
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
    assert_eq!(v["modelId"], "custom-model");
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
    f.script(
        "codex",
        "#!/bin/sh\nprintf '%s' \"$CODEX_HOME\" > \"$HOME/last-run\"\n",
    );
    f.ok(&args);
    let dir = PathBuf::from(fs::read_to_string(f.dir.join("last-run")).unwrap());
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

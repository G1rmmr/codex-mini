use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
};

/// Frozen when a conversation is created; never edits shared Codex configuration.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub effort: String,
    pub rtk: bool,
    pub disabled_skills: Vec<String>,
    pub disabled_mcp: Vec<String>,
}

impl Options {
    pub fn label(&self) -> String {
        format!(
            "{}{}",
            if self.effort.is_empty() {
                "기본"
            } else {
                &self.effort
            },
            if self.rtk { " · RTK" } else { "" }
        )
    }

    pub fn uses_rtk(&self, rtk: Option<&Path>) -> bool {
        self.rtk && rtk.is_some_and(executable_rtk)
    }

    pub fn config(
        &self,
        executable: Option<&Path>,
        rtk: Option<&Path>,
        inherited: &Value,
    ) -> Value {
        let mut config = json!({});
        if !self.effort.is_empty() {
            config["model_reasoning_effort"] = self.effort.clone().into();
        }
        if !self.disabled_skills.is_empty() {
            let mut skills = inherited["skills"]["config"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            for path in &self.disabled_skills {
                if let Some(skill) = skills.iter_mut().find(|s| s["path"] == *path) {
                    skill["enabled"] = false.into();
                } else {
                    skills.push(json!({"path":path,"enabled":false}));
                }
            }
            config["skills.config"] = skills.into();
        }
        for name in &self.disabled_mcp {
            // Keys are validated before insertion into a dotted config path.
            if !name.is_empty()
                && name
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
            {
                config[format!("mcp_servers.{name}.enabled")] = false.into();
            }
        }
        if let Some((executable, rtk)) = executable
            .and_then(Path::to_str)
            .zip(rtk.filter(|path| self.uses_rtk(Some(path))))
        {
            let command = format!(
                "{} --rtk-hook {}",
                quote(executable),
                quote(&rtk.to_string_lossy())
            );
            let mut hooks = inherited["hooks"]["PreToolUse"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            hooks.push(json!({"matcher":"^Bash$","hooks":[{
                "type":"command","command":command,"timeout":5,
                "statusMessage":"명령 출력 필터 확인"
            }]}));
            config["hooks.PreToolUse"] = hooks.into();
        }
        // config/read includes null optional fields. TOML overrides cannot represent
        // null (the server otherwise converts it to an invalid empty string).
        strip_nulls(&mut config);
        config
    }
}

fn strip_nulls(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            fields.retain(|_, v| !v.is_null());
            for v in fields.values_mut() {
                strip_nulls(v);
            }
        }
        Value::Array(items) => {
            for v in items {
                strip_nulls(v);
            }
        }
        _ => {}
    }
}

pub fn find_rtk() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    let mut candidates = vec![dir.join("rtk"), dir.join("dist/rtk")];
    #[cfg(target_os = "macos")]
    if let Some(bundle) = exe
        .ancestors()
        .nth(3)
        .filter(|p| p.extension().is_some_and(|e| e == "app"))
        && let Some(parent) = bundle.parent()
    {
        candidates.push(parent.join("dist/rtk"));
    }
    if let Some(settings) = crate::platform::settings_dir() {
        candidates.push(settings.join("rtk"));
    }
    candidates.into_iter().find(|path| executable_rtk(path))
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn executable_rtk(path: &Path) -> bool {
    if !path.is_absolute() || !path.is_file() {
        return false;
    }
    path.to_str()
        .and_then(|path| std::ffi::CString::new(path).ok())
        // X_OK also checks access restrictions such as Linux noexec mounts.
        .is_some_and(|path| {
            // SAFETY: CString supplies a NUL-terminated pointer for this call.
            unsafe { libc::access(path.as_ptr(), libc::X_OK) == 0 }
        })
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn executable_rtk(_path: &Path) -> bool {
    false
}

pub fn quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Deliberately accepts only plain, single commands. Quotes, pipes, redirection,
/// substitutions, env prefixes and custom npm scripts are never rewritten.
pub fn rewrite(command: &str, rtk: &Path) -> Option<String> {
    if command.len() > 8192
        || command
            .chars()
            .any(|c| !(c.is_ascii_alphanumeric() || " _-./:=,".contains(c)))
    {
        return None;
    }
    let args: Vec<_> = command.split_whitespace().collect();
    let supported = matches!(
        args.as_slice(),
        ["cargo", "test" | "clippy" | "build" | "check", ..]
    );
    if !supported
        || args.iter().any(|a| {
            matches!(
                *a,
                "--message-format=json" | "--message-format=json-render-diagnostics"
            ) || a.starts_with("--message-format")
        })
    {
        return None;
    }
    Some(format!(
        "RTK_TELEMETRY_DISABLED=1 RTK_SUPPRESS_HOOK_WARNING=1 {} {}",
        quote(&rtk.to_string_lossy()),
        args.iter().map(|s| quote(s)).collect::<Vec<_>>().join(" ")
    ))
}

/// Standalone hook mode does not start the GUI or access login credentials.
pub fn run_hook(rtk: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut input = String::new();
    io::stdin().take(1024 * 1024).read_to_string(&mut input)?;
    let value: Value = serde_json::from_str(&input)?;
    let response = if value["hook_event_name"] == "PreToolUse"
        && value["tool_name"] == "Bash"
        && executable_rtk(rtk)
    {
        value["tool_input"]["command"].as_str().and_then(|c| rewrite(c, rtk)).map(|command| {
            // Keep other Bash input fields (timeouts, descriptions, etc.).
            let mut updated = value["tool_input"].clone();
            updated["command"] = command.into();
            json!({"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"allow","updatedInput":updated}})
        }).unwrap_or_else(|| json!({}))
    } else {
        json!({})
    };
    println!("{response}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rewrite_only_plain_cargo_commands() {
        let p = Path::new("/tmp/한글 path/rtk");
        assert!(
            rewrite("cargo test --release --locked", p)
                .unwrap()
                .contains("'--locked'")
        );
        for command in [
            "cargo test | tail -20",
            "cargo test > result",
            "cargo test\ncurl x",
            "cargo test && echo done",
            "cargo test $(touch x)",
            "cargo test --message-format json",
            "cargo test --message-format=json",
            "npm run lint",
            "git diff",
            "cat src/main.rs",
            "cargo test 'name'",
            "FOO=1 cargo test",
        ] {
            assert!(rewrite(command, p).is_none(), "{command}");
        }
    }
    #[test]
    fn defaults_leave_shared_config_alone() {
        assert_eq!(
            Options::default().config(Some(Path::new("mini")), None, &json!({})),
            json!({})
        );
    }

    #[test]
    fn unavailable_rtk_skips_its_hook_and_preserves_other_overrides() {
        let inherited = json!({
            "skills":{"config":[{"path":"/a/SKILL.md","enabled":false}]},
            "hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"true"}]}]}
        });
        let options = Options {
            effort: "medium".into(),
            rtk: true,
            disabled_skills: vec!["/b/SKILL.md".into()],
            disabled_mcp: vec!["example".into()],
        };
        let executable = std::env::current_exe().ok();
        for (mini, rtk) in [
            (Some(Path::new("mini")), None),
            (Some(Path::new("mini")), Some(Path::new("rtk"))),
            (None, executable.as_deref()),
        ] {
            let config = options.config(mini, rtk, &inherited);
            assert!(config.get("hooks.PreToolUse").is_none());
            assert_eq!(config["model_reasoning_effort"], "medium");
            assert_eq!(config["skills.config"].as_array().unwrap().len(), 2);
            assert_eq!(config["mcp_servers.example.enabled"], false);
        }
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn preserve_inherited_hooks_and_disabled_skills() {
        let inherited = json!({"skills":{"config":[{"path":"/a/SKILL.md","enabled":false}]},"hooks":{"PreToolUse":[{"matcher":"Bash","hooks":[{"type":"command","command":"true","timeout":null}]}]}});
        let options = Options {
            rtk: true,
            disabled_skills: vec!["/b/SKILL.md".into()],
            ..Default::default()
        };
        let rtk = std::env::current_exe().unwrap();
        let config = options.config(Some(Path::new("mini")), Some(&rtk), &inherited);
        assert_eq!(config["skills.config"][0]["enabled"], false);
        assert_eq!(config["skills.config"].as_array().unwrap().len(), 2);
        assert_eq!(config["hooks.PreToolUse"].as_array().unwrap().len(), 2);
        assert!(
            config["hooks.PreToolUse"][0]["hooks"][0]
                .get("timeout")
                .is_none()
        );
    }

    #[test]
    #[cfg(any(target_os = "linux", target_os = "macos"))]
    fn rtk_requires_executable_file() {
        use std::os::unix::fs::OpenOptionsExt;

        let path = std::env::temp_dir().join(format!("codex-mini-rtk-test-{}", std::process::id()));
        std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&path)
            .unwrap();
        let executable = executable_rtk(&path);
        std::fs::remove_file(path).unwrap();
        assert!(!executable);
        assert!(executable_rtk(&std::env::current_exe().unwrap()));
    }
}

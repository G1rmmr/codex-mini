use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::VecDeque,
    io::{self, Read},
    path::{Path, PathBuf},
};

pub const MAX_BODY: usize = 64 * 1024;
const MAX_TRANSCRIPT: usize = 2 * 1024 * 1024;
const MAX_MESSAGES: usize = 160;
const MAX_SETTINGS_BYTES: usize = 4 * 1024 * 1024;

pub fn clipped(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_owned();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}\n… [화면 표시 생략]", &text[..end])
}

#[derive(Clone, Debug)]
pub struct Message {
    pub id: String,
    pub title: String,
    pub body: String,
    pub tool: bool,
}

#[derive(Default)]
pub struct Transcript {
    pub messages: VecDeque<Message>,
    pub trimmed: bool,
    pub revision: u64,
}

impl Transcript {
    pub fn put(&mut self, id: &str, title: &str, body: &str, tool: bool, append: bool) {
        self.revision = self.revision.wrapping_add(1);
        if let Some(message) = self.messages.iter_mut().find(|m| m.id == id) {
            if append {
                if message.body.len() < MAX_BODY {
                    let left = MAX_BODY - message.body.len();
                    message.body.push_str(&clipped(body, left));
                }
            } else {
                message.body = clipped(body, MAX_BODY);
            }
            message.title = title.to_owned();
        } else {
            self.messages.push_back(Message {
                id: id.to_owned(),
                title: title.to_owned(),
                body: clipped(body, MAX_BODY),
                tool,
            });
        }
        while self.messages.len() > MAX_MESSAGES
            || self.messages.iter().map(|m| m.body.len()).sum::<usize>() > MAX_TRANSCRIPT
        {
            self.messages.pop_front();
            self.trimmed = true;
        }
    }

    pub fn item(&mut self, item: &Value) {
        let id = string(item, "id");
        let kind = string(item, "type");
        let status = string(item, "status");
        match kind {
            "agentMessage" => self.put(id, "CODEX", string(item, "text"), false, false),
            "userMessage" => {
                let body = item["content"]
                    .as_array()
                    .map(|xs| {
                        xs.iter()
                            .filter_map(|v| v["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("\n")
                    })
                    .unwrap_or_default();
                // Replace the immediate local echo with the server item in place.
                // Repeated identical messages remain distinct through their client IDs.
                if let Some(client_id) = item["clientId"].as_str()
                    && let Some(message) = self.messages.iter_mut().find(|m| m.id == client_id)
                {
                    message.id = id.to_owned();
                }
                self.put(id, "나", &body, false, false);
            }
            "commandExecution" => self.put(
                id,
                &format!(
                    "명령 · {}",
                    if item["exitCode"].as_i64().is_some_and(|code| code != 0) {
                        "failed"
                    } else {
                        status
                    }
                ),
                &format!(
                    "{}\n\n{}",
                    string(item, "command"),
                    string(item, "aggregatedOutput")
                ),
                true,
                false,
            ),
            "fileChange" => {
                let mut body = String::new();
                if let Some(changes) = item["changes"].as_array() {
                    for change in changes {
                        if body.len() > MAX_BODY {
                            break;
                        }
                        body.push_str(&format!(
                            "{}\n{}\n\n",
                            string(change, "path"),
                            clipped(string(change, "diff"), MAX_BODY)
                        ));
                    }
                }
                self.put(id, &format!("파일 변경 · {status}"), &body, true, false);
            }
            "mcpToolCall" => self.put(
                id,
                &format!("도구 · {status}"),
                &clipped(
                    &format!(
                        "{} / {}\n{}",
                        string(item, "server"),
                        string(item, "tool"),
                        item["result"]
                    ),
                    MAX_BODY,
                ),
                true,
                false,
            ),
            "webSearch" => self.put(id, "웹 검색", string(item, "query"), true, false),
            "plan" => self.put(id, "계획", string(item, "text"), false, false),
            "reasoning" => {}
            _ => {}
        }
    }
}

pub fn string<'a>(v: &'a Value, key: &str) -> &'a str {
    v[key].as_str().unwrap_or("")
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Recent {
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub effort: String,
    pub id: String,
    pub title: String,
    pub cwd: String,
    #[serde(default)]
    pub project_id: Option<u64>,
    #[serde(default)]
    pub efficiency: crate::efficiency::Options,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: u64,
    pub name: String,
    pub cwd: String,
    #[serde(default)]
    pub instructions: String,
    #[serde(default)]
    pub efficiency: crate::efficiency::Options,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub language: crate::i18n::Language,
    pub theme: crate::preferences::Theme,
    pub zoom_percent: u16,
    pub gpu_acceleration: bool,
    pub sidebar_visible: bool,
    pub sidebar_width: u16,
    pub notifications: bool,
    pub max_concurrent_tasks: usize,
    pub cwd: String,
    pub model: String,
    pub effort: String,
    pub recent: Vec<Recent>,
    pub projects: Vec<Project>,
    pub active_project: Option<u64>,
    pub next_project_id: u64,
    pub codex_binary: String,
    #[serde(skip)]
    pub(crate) load_error: Option<SettingsLoadError>,
}

#[derive(Clone)]
pub(crate) enum SettingsLoadError {
    Read(String),
    Invalid(String),
    TooLarge,
}

impl SettingsLoadError {
    fn message(&self, language: crate::i18n::Language) -> String {
        use crate::i18n::Language;
        match (language, self) {
            (Language::Korean, Self::Read(error)) => {
                format!("기존 설정을 읽지 못했습니다. 원본을 보존했습니다. ({error})")
            }
            (Language::English, Self::Read(error)) => format!(
                "Could not read the existing settings. The original file was preserved. ({error})"
            ),
            (Language::Korean, Self::Invalid(error)) => {
                format!("기존 설정 형식이 올바르지 않습니다. 원본을 보존했습니다. ({error})")
            }
            (Language::English, Self::Invalid(error)) => format!(
                "The existing settings format is invalid. The original file was preserved. ({error})"
            ),
            (Language::Korean, Self::TooLarge) => {
                "기존 설정이 4 MiB를 초과합니다. 원본을 보존했습니다.".into()
            }
            (Language::English, Self::TooLarge) => {
                "The existing settings exceed 4 MiB. The original file was preserved.".into()
            }
        }
    }
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            language: Default::default(),
            theme: Default::default(),
            zoom_percent: 100,
            gpu_acceleration: false,
            sidebar_visible: true,
            sidebar_width: 244,
            notifications: true,
            max_concurrent_tasks: 1,
            cwd: std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .display()
                .to_string(),
            model: String::new(),
            effort: String::new(),
            recent: Vec::new(),
            projects: Vec::new(),
            active_project: None,
            next_project_id: 1,
            codex_binary: String::new(),
            load_error: None,
        }
    }
}

impl Settings {
    pub fn active(&self) -> Option<&Project> {
        self.projects
            .iter()
            .find(|p| Some(p.id) == self.active_project)
    }
    pub fn add_project(
        &mut self,
        name: &str,
        cwd: &str,
        instructions: &str,
    ) -> Result<u64, String> {
        if self.projects.len() >= 32 {
            return Err("프로젝트는 최대 32개까지 저장할 수 있습니다.".into());
        }
        if name.trim().is_empty() || name.len() > 120 {
            return Err("프로젝트 이름은 1~120바이트로 입력하세요.".into());
        }
        if cwd.len() > 4096 || instructions.len() > 16 * 1024 {
            return Err("경로는 4 KiB, 지침은 16 KiB 이하로 입력하세요.".into());
        }
        let id = self
            .next_project_id
            .max(self.projects.iter().map(|p| p.id).max().unwrap_or(0) + 1);
        self.next_project_id = id + 1;
        self.projects.push(Project {
            id,
            name: name.trim().into(),
            cwd: cwd.into(),
            instructions: instructions.into(),
            efficiency: Default::default(),
        });
        Ok(id)
    }
    pub fn prepare_projects(&mut self) {
        // Upgrade old settings without losing their recent thread IDs.
        let mut folders: Vec<String> = self
            .recent
            .iter()
            .filter(|r| r.project_id.is_none())
            .map(|r| r.cwd.clone())
            .collect();
        if !self.projects.is_empty() || self.next_project_id <= 1 {
            folders.push(self.cwd.clone());
        }
        for cwd in folders {
            if !self.projects.iter().any(|p| p.cwd == cwd) {
                let name = std::path::Path::new(&cwd)
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("프로젝트");
                let _ = self.add_project(name, &cwd, "");
            }
        }
        for recent in &mut self.recent {
            if recent.project_id.is_none() {
                recent.project_id = self
                    .projects
                    .iter()
                    .find(|p| p.cwd == recent.cwd)
                    .map(|p| p.id);
            }
        }
        if !self.active().is_some_and(|p| p.cwd == self.cwd) {
            self.active_project = self
                .projects
                .iter()
                .find(|p| p.cwd == self.cwd)
                .map(|p| p.id);
        }
    }

    pub fn path() -> Option<PathBuf> {
        crate::platform::settings_dir().map(|p| p.join("settings.json"))
    }
    pub fn load() -> Self {
        Self::path().map_or_else(Self::default, |path| Self::load_from(&path))
    }
    fn load_from(path: &Path) -> Self {
        let mut settings = read_settings(path).unwrap_or_else(|error| Self {
            load_error: Some(error),
            ..Self::default()
        });
        settings.zoom_percent = settings.zoom_percent.clamp(75, 200);
        settings.sidebar_width = settings.sidebar_width.clamp(200, 340);
        settings
    }
    #[cfg(not(test))]
    pub fn save(&self) -> Result<(), String> {
        let path = Self::path().ok_or("설정 저장 경로가 없습니다.")?;
        self.save_to(&path)
    }
    fn save_to(&self, path: &Path) -> Result<(), String> {
        use crate::i18n::Language;
        if let Some(error) = &self.load_error {
            return Err(error.message(self.language));
        }
        let bytes = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        if bytes.len() > MAX_SETTINGS_BYTES {
            return Err(match self.language {
                Language::Korean => "설정이 4 MiB를 초과합니다.".into(),
                Language::English => "Settings exceed 4 MiB.".into(),
            });
        }
        if path
            .metadata()
            .is_ok_and(|metadata| metadata.permissions().readonly())
        {
            return Err(match self.language {
                Language::Korean => "기존 설정 파일이 읽기 전용입니다.".into(),
                Language::English => "The existing settings file is read-only.".into(),
            });
        }
        write_settings(path, &bytes).map_err(|e| e.to_string())
    }
    pub fn remember(&mut self, id: &str, title: &str) {
        self.recent.retain(|r| r.id != id);
        self.recent.insert(
            0,
            Recent {
                model: self.model.clone(),
                effort: self.effort.clone(),
                id: id.to_owned(),
                title: clipped(title, 100),
                cwd: self.cwd.clone(),
                project_id: self.active_project,
                efficiency: self
                    .active()
                    .map(|p| p.efficiency.clone())
                    .unwrap_or_default(),
            },
        );
        let active = self.active_project;
        let mut count = 0;
        self.recent.retain(|r| {
            if r.project_id == active {
                count += 1;
                count <= 20
            } else {
                true
            }
        });
    }
}

fn read_settings(path: &Path) -> Result<Settings, SettingsLoadError> {
    // A missing file is a fresh installation. A dangling symlink is an unreadable file.
    match path.symlink_metadata() {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Settings::default()),
        Err(error) => return Err(SettingsLoadError::Read(error.to_string())),
        Ok(_) => {}
    }
    let metadata = path
        .metadata()
        .map_err(|error| SettingsLoadError::Read(error.to_string()))?;
    if !metadata.is_file() {
        return Err(SettingsLoadError::Read(
            "settings.json is not a regular file".into(),
        ));
    }
    if metadata.len() > MAX_SETTINGS_BYTES as u64 {
        return Err(SettingsLoadError::TooLarge);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| {
            file.take((MAX_SETTINGS_BYTES + 1) as u64)
                .read_to_end(&mut bytes)
        })
        .map_err(|error| SettingsLoadError::Read(error.to_string()))?;
    if bytes.len() > MAX_SETTINGS_BYTES {
        return Err(SettingsLoadError::TooLarge);
    }
    serde_json::from_slice(&bytes).map_err(|error| SettingsLoadError::Invalid(error.to_string()))
}

fn write_settings(path: &Path, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let directory = path
        .parent()
        .ok_or_else(|| std::io::Error::other("missing settings directory"))?;
    std::fs::create_dir_all(directory)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(directory, std::fs::Permissions::from_mode(0o700))?;
    }
    let nonce = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let temporary = path.with_extension(format!("{}-{nonce}.tmp", std::process::id()));
    let result = (|| {
        let mut options = std::fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&temporary)?;
        file.write_all(bytes)?;
        drop(file);
        std::fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    result
}

pub fn turn_params(thread: &str, prompt: &str, model: &str, effort: &str) -> Value {
    let mut p =
        json!({"threadId":thread,"input":[{"type":"text","text":prompt,"text_elements":[]}]});
    if !model.is_empty() {
        p["model"] = model.into();
    }
    if !effort.is_empty() {
        p["effort"] = effort.into();
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_test_directory() -> PathBuf {
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "mini-private-settings-{}-{nonce}",
            std::process::id()
        ))
    }

    #[test]
    fn settings_replace_is_private_and_does_not_leave_temporary_files() {
        let directory = settings_test_directory();
        let path = directory.join("settings.json");
        write_settings(&path, b"first").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755)).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).unwrap();
        }
        write_settings(&path, b"replacement").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"replacement");
        assert_eq!(std::fs::read_dir(&directory).unwrap().count(), 1);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                std::fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
            assert_eq!(
                std::fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
                0o700
            );
        }
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&directory).unwrap();
    }

    #[test]
    fn settings_save_preserves_invalid_and_oversized_originals() {
        let directory = settings_test_directory();
        let path = directory.join("settings.json");
        let mut settings = Settings::load_from(&path);
        assert!(settings.load_error.is_none());
        settings.save_to(&path).unwrap();
        assert!(Settings::load_from(&path).load_error.is_none());

        write_settings(&path, b"{ malformed").unwrap();
        settings = Settings::load_from(&path);
        assert!(matches!(
            settings.load_error,
            Some(SettingsLoadError::Invalid(_))
        ));
        assert!(settings.save_to(&path).unwrap_err().contains("원본을 보존"));
        assert_eq!(std::fs::read(&path).unwrap(), b"{ malformed");

        let original = vec![b' '; MAX_SETTINGS_BYTES + 1];
        write_settings(&path, &original).unwrap();
        settings = Settings::load_from(&path);
        settings.language = crate::i18n::Language::English;
        assert!(matches!(
            settings.load_error,
            Some(SettingsLoadError::TooLarge)
        ));
        assert!(
            settings
                .save_to(&path)
                .unwrap_err()
                .contains("The original file was preserved")
        );
        assert!(std::fs::read(&path).unwrap() == original);

        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&directory).unwrap();
    }

    #[test]
    fn settings_save_preserves_read_only_existing_file() {
        let directory = settings_test_directory();
        let path = directory.join("settings.json");
        write_settings(&path, br#"{"cwd":"old"}"#).unwrap();
        let permissions = path.metadata().unwrap().permissions();
        let mut read_only = permissions.clone();
        read_only.set_readonly(true);
        std::fs::set_permissions(&path, read_only).unwrap();

        let mut settings = Settings::load_from(&path);
        assert_eq!(settings.cwd, "old");
        settings.cwd = "new".into();
        assert!(settings.save_to(&path).unwrap_err().contains("읽기 전용"));
        assert_eq!(std::fs::read(&path).unwrap(), br#"{"cwd":"old"}"#);

        std::fs::set_permissions(&path, permissions).unwrap();
        std::fs::remove_file(&path).unwrap();
        std::fs::remove_dir(&directory).unwrap();
    }

    #[test]
    fn a_nonzero_exit_code_is_displayed_as_a_failed_command() {
        let mut transcript = Transcript::default();
        transcript.item(&json!({"id":"command","type":"commandExecution","status":"completed","exitCode":1,"command":"cargo test","aggregatedOutput":"test failed"}));
        assert!(transcript.messages[0].title.contains("failed"));
        assert!(transcript.messages[0].tool);
    }

    #[test]
    fn projects_migrate_and_keep_separate_recent_histories() {
        let mut settings: Settings = serde_json::from_value(
            json!({"cwd":"/tmp/a","recent":[{"id":"old","title":"기존 대화","cwd":"/tmp/a"}]}),
        )
        .unwrap();
        settings.prepare_projects();
        let a = settings.active_project.unwrap();
        assert_eq!(settings.recent[0].project_id, Some(a));
        let b = settings
            .add_project("두 번째", "/tmp/b", "한글 지침")
            .unwrap();
        for id in [a, b] {
            settings.active_project = Some(id);
            for n in 0..25 {
                settings.remember(&format!("{id}-{n}"), "대화");
            }
        }
        assert_eq!(
            settings
                .recent
                .iter()
                .filter(|r| r.project_id == Some(a))
                .count(),
            20
        );
        assert_eq!(
            settings
                .recent
                .iter()
                .filter(|r| r.project_id == Some(b))
                .count(),
            20
        );
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.active().unwrap().instructions, "한글 지침");
        assert_eq!(restored.recent.len(), 40);
    }
    #[test]
    fn chat_model_and_effort_roundtrip_without_breaking_old_histories() {
        let mut settings = Settings::default();
        settings.prepare_projects();
        settings.model = "chosen-model".into();
        settings.effort = "high".into();
        settings.remember("chat", "title");
        let restored: Settings =
            serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.recent[0].model, "chosen-model");
        assert_eq!(restored.recent[0].effort, "high");
        let old: Recent =
            serde_json::from_value(json!({"id":"old","title":"old","cwd":"/tmp"})).unwrap();
        assert!(old.model.is_empty() && old.effort.is_empty());
    }

    #[test]
    fn streams_reconcile_with_final_item_without_duplicate_text() {
        let mut t = Transcript::default();
        t.put("a", "CODEX", "안", false, true);
        t.put("a", "CODEX", "녕하세요", false, true);
        t.item(&json!({"type":"agentMessage","id":"a","text":"안녕하세요!"}));
        assert_eq!(t.messages.len(), 1);
        assert_eq!(t.messages[0].body, "안녕하세요!");
    }
    #[test]
    fn transcript_is_bounded_and_preserves_utf8() {
        let mut t = Transcript::default();
        for n in 0..250 {
            t.put(&n.to_string(), "CODEX", &"한".repeat(30000), false, false);
        }
        assert!(t.trimmed);
        assert!(t.messages.len() <= MAX_MESSAGES);
        assert!(t.messages.iter().map(|m| m.body.len()).sum::<usize>() <= MAX_TRANSCRIPT);
        assert!(clipped("한글", 4).starts_with('한'));
    }
    #[test]
    fn prompts_are_json_data_and_defaults_are_inherited() {
        let prompt = "한글\n\"quoted\" $(touch /tmp/no)";
        let p = turn_params("thread", prompt, "", "");
        assert_eq!(p["input"][0]["text"], prompt);
        assert!(p.get("model").is_none());
        assert!(p.get("effort").is_none());
    }
}

use super::inspect::{AgentSessionInspect, CwdInterface};
use crate::view::MessageView;
use agnt_runtime::config::CompactionSettings;
use agnt_runtime::session::prefix::dir_prefix;
use agnt_runtime::session::{RigStoreConfig, StoreType};
use agnt_runtime::types::Message;
use nu_plugin::{EvaluatedCall, SimplePluginCommand};
use nu_protocol::{LabeledError, Span, Value};
use tempfile::TempDir;

type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>;

/// Minimal mock for CwdInterface that returns a fixed directory path.
struct MockCwd {
    dir: String,
}

impl CwdInterface for MockCwd {
    fn get_current_dir(&self) -> std::result::Result<String, LabeledError> {
        Ok(self.dir.clone())
    }
}

/// Helper: build a minimal EvaluatedCall with a single positional string argument.
fn make_call(session_id: &str) -> EvaluatedCall {
    let span = Span::test_data();
    EvaluatedCall {
        head: span,
        positional: vec![Value::string(session_id, span)],
        named: vec![],
    }
}

#[tokio::test]
async fn test_agent_session_inspect_displays_full_session_details() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = TempDir::new()?;
    let rig = rig_at(&temp_dir);
    let prefix = dir_prefix(temp_dir.path());
    let full_id = format!("{prefix}-test-session");
    let messages: Vec<Message> = (0..10)
        .map(|i| Message::user(format!("Message {}", i)))
        .collect();
    seed(&rig, &full_id, messages).await?;

    // -- Exec
    let command = AgentSessionInspect;
    let engine = MockCwd {
        dir: temp_dir.path().to_string_lossy().to_string(),
    };
    let call = make_call("test-session");
    let result = command
        .run_inner(&engine, &call, &rig, &CompactionSettings::default())
        .await
        .map_err(|e| format!("{e:?}"))?;

    // -- Check
    let Value::Record { val, .. } = &result else {
        panic!("Expected record result");
    };
    let count = val
        .get("message_count")
        .and_then(|v| v.as_int().ok())
        .ok_or("should have message_count field")?;
    assert_eq!(count, 10, "Should have 10 messages");

    let id = val
        .get("id")
        .and_then(|v| v.as_str().ok())
        .ok_or("should have id field")?;
    assert_eq!(id, full_id);
    Ok(())
}

#[tokio::test]
async fn test_agent_session_inspect_returns_error_for_nonexistent_session() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = TempDir::new()?;
    let rig = rig_at(&temp_dir);

    // -- Exec
    let command = AgentSessionInspect;
    let engine = MockCwd {
        dir: temp_dir.path().to_string_lossy().to_string(),
    };
    let call = make_call("nonexistent");
    let result = command
        .run_inner(&engine, &call, &rig, &CompactionSettings::default())
        .await;

    // -- Check
    assert!(
        result.is_err(),
        "inspecting a session that does not exist must report it"
    );
    Ok(())
}

#[test]
fn test_agent_session_inspect_command_signature() {
    let command = AgentSessionInspect;

    // Verify command name
    assert_eq!(SimplePluginCommand::name(&command), "agent session inspect");

    // Verify signature
    let sig = SimplePluginCommand::signature(&command);
    assert_eq!(sig.name, "agent session inspect");

    // Should have one required positional parameter: session_id
    assert_eq!(sig.required_positional.len(), 1);
    assert_eq!(sig.required_positional[0].name, "id");
}

#[tokio::test]
async fn run_prepends_cwd_prefix_to_session_id() -> Result<()> {
    // Verify that run_inner() prepends the cwd-derived prefix to the user-supplied session ID,
    // so the store is opened as "<prefix>-my-session" rather than the raw "my-session".

    // -- Setup & Fixtures
    let temp_dir = TempDir::new()?;
    let rig = rig_at(&temp_dir);
    let prefix = dir_prefix(temp_dir.path());
    let full_id = format!("{prefix}-my-session");
    seed(&rig, &full_id, vec![Message::user("hello")]).await?;

    // -- Exec
    let command = AgentSessionInspect;
    let engine = MockCwd {
        dir: temp_dir.path().to_string_lossy().to_string(),
    };
    let call = make_call("my-session");
    let result = command
        .run_inner(&engine, &call, &rig, &CompactionSettings::default())
        .await
        .map_err(|e| format!("{e:?}"))?;

    // -- Check
    let id = match &result {
        Value::Record { val, .. } => val
            .get("id")
            .and_then(|v| v.as_str().ok())
            .map(|s| s.to_owned()),
        _ => None,
    };
    assert_eq!(
        id.as_deref(),
        Some(full_id.as_str()),
        "returned id should equal the prefixed session id"
    );
    Ok(())
}

#[tokio::test]
async fn inspect_ignores_sessions_of_another_cwd() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = TempDir::new()?;
    let rig = rig_at(&temp_dir);

    // A session of another cwd must not be reachable from this cwd.
    let foreign_id = format!(
        "{}-old-session",
        dir_prefix(std::path::Path::new("/other/dir"))
    );
    seed(&rig, &foreign_id, vec![Message::user("hello")]).await?;

    // -- Exec
    let command = AgentSessionInspect;
    let engine = MockCwd {
        dir: temp_dir.path().to_string_lossy().to_string(),
    };
    let call = make_call("old-session");
    let result = command
        .run_inner(&engine, &call, &rig, &CompactionSettings::default())
        .await;

    // -- Check
    assert!(
        result.is_err(),
        "a session of another cwd must not resolve in this cwd"
    );
    Ok(())
}

#[tokio::test]
async fn test_agent_session_inspect_shows_the_default_compaction_policy() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = TempDir::new()?;
    let rig = rig_at(&temp_dir);
    let prefix = dir_prefix(temp_dir.path());
    let full_id = format!("{prefix}-test-session");
    seed(&rig, &full_id, vec![Message::user("hello")]).await?;
    let command = AgentSessionInspect;
    let engine = MockCwd {
        dir: temp_dir.path().to_string_lossy().to_string(),
    };
    let call = make_call("test-session");
    let default = CompactionSettings::default();

    // -- Exec
    let result = command
        .run_inner(&engine, &call, &rig, &CompactionSettings::default())
        .await
        .map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(
        config_int(&result, "reserve_tokens"),
        Some(default.reserve_tokens as i64)
    );
    assert_eq!(
        config_int(&result, "keep_recent_tokens"),
        Some(default.keep_recent_tokens as i64)
    );
    assert_eq!(
        config_bool(&result, "enabled"),
        Some(default.enabled),
        "an unset block keeps rig's enabled"
    );
    Ok(())
}

#[tokio::test]
async fn test_agent_session_inspect_shows_the_configured_compaction_settings() -> Result<()> {
    // -- Setup & Fixtures
    let temp_dir = TempDir::new()?;
    let rig = rig_at(&temp_dir);
    let prefix = dir_prefix(temp_dir.path());
    let full_id = format!("{prefix}-test-session");
    seed(&rig, &full_id, vec![Message::user("hello")]).await?;
    let command = AgentSessionInspect;
    let engine = MockCwd {
        dir: temp_dir.path().to_string_lossy().to_string(),
    };
    let call = make_call("test-session");
    let config = CompactionSettings {
        enabled: false,
        reserve_tokens: 40_000,
        keep_recent_tokens: 5_000,
    };

    // -- Exec
    let result = command
        .run_inner(&engine, &call, &rig, &config)
        .await
        .map_err(|e| format!("{e:?}"))?;

    // -- Check
    assert_eq!(config_int(&result, "keep_recent_tokens"), Some(5_000));
    assert_eq!(config_int(&result, "reserve_tokens"), Some(40_000));
    assert_eq!(config_bool(&result, "enabled"), Some(false));
    Ok(())
}

#[test]
fn message_role_and_text_names_each_role() {
    // -- Setup & Fixtures
    let system = Message::system("be brief");
    let user = Message::user("hello");
    let assistant = Message::assistant("hi there");

    // -- Exec & Check
    assert_eq!(
        system.role_and_text(),
        ("system".to_string(), "be brief".to_string()),
        "a system message lists its role word and its own text"
    );
    assert_eq!(
        user.role_and_text(),
        ("user".to_string(), "hello".to_string()),
        "a user message lists its role word and its own text"
    );
    assert_eq!(
        assistant.role_and_text(),
        ("assistant".to_string(), "hi there".to_string()),
        "an assistant message lists its role word and its own text"
    );
}

// -- Test Support

/// One boolean field of an inspected session's `config` record.
fn config_bool(result: &Value, field: &str) -> Option<bool> {
    let Value::Record { val, .. } = result else {
        return None;
    };
    let Value::Record { val, .. } = val.get("config")? else {
        return None;
    };
    val.get(field)?.as_bool().ok()
}

/// One integer field of an inspected session's `config` record.
fn config_int(result: &Value, field: &str) -> Option<i64> {
    let Value::Record { val, .. } = result else {
        return None;
    };
    let Value::Record { val, .. } = val.get("config")? else {
        return None;
    };
    val.get(field)?.as_int().ok()
}

/// A file-backed rig store rooted at `temp_dir`.
fn rig_at(temp_dir: &TempDir) -> RigStoreConfig {
    RigStoreConfig::new(StoreType::Sqlite).with_cache_dir(temp_dir.path())
}

/// Seed the rig-memory store of `session_id` with `messages`.
async fn seed(rig: &RigStoreConfig, session_id: &str, messages: Vec<Message>) -> Result<()> {
    let store = rig.open(session_id).await.map_err(|e| format!("{e:?}"))?;
    let mut conversation =
        agnt_runtime::rig_memory::load(&*store, session_id).map_err(|e| format!("{e:?}"))?;
    conversation.extend(messages);
    agnt_runtime::rig_memory::save(&*store, session_id, &mut conversation)
        .map_err(|e| format!("{e:?}"))?;
    Ok(())
}

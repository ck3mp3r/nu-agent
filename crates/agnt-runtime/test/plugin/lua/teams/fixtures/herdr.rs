//! The herdr stub: a herdr binary that records the argv of every call and answers
//! what the test canned for the verb.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::super::super::support::Result;
use super::env::EnvGuard;

// region:    --- Herdr

/// A herdr binary that records the argv of every call and answers what the test
/// canned for the verb, with the environment pointed at it for the guard's life.
///
/// A call is named by its first two words, `<noun> <verb>`: `pane split` answers
/// the next pane id, `pane-1`, `pane-2` ... in call order, and every other verb
/// answers what the test set, silently and successfully, until the test makes it
/// fail.
#[cfg(unix)]
pub(crate) struct Herdr {
    state: PathBuf,
    log: PathBuf,
    _bin: EnvGuard,
}

#[cfg(unix)]
impl Herdr {
    /// Write the stub under `temp` and point `HERDR_BIN_PATH` at it.
    pub(crate) fn new(temp: &tempfile::TempDir) -> Result<Self> {
        use std::os::unix::fs::PermissionsExt;

        let root = temp.path().join("herdr");
        let state = root.join("state");
        std::fs::create_dir_all(&state)?;
        let log = root.join("calls.log");
        let bin = root.join("herdr-stub");
        let source = format!(
            r#"#!/bin/sh
state='{state}'
log='{log}'
line=''
for arg in "$@"; do line="$line<$arg>"; done
printf '%s\n' "$line" >> "$log"
verb="$1 $2"
if [ -f "$state/$verb.err" ]; then cat "$state/$verb.err" >&2; fi
if [ -f "$state/$verb.exit" ]; then exit "$(cat "$state/$verb.exit")"; fi
if [ "$verb" = "pane split" ]; then
    n=$(cat "$state/split.count" 2>/dev/null || echo 0)
    n=$((n + 1))
    printf '%s' "$n" > "$state/split.count"
    printf '{{"result":{{"pane":{{"pane_id":"pane-%s"}}}}}}' "$n"
else
    if [ -f "$state/$verb.out" ]; then cat "$state/$verb.out"; fi
fi
exit 0
"#,
            state = state.display(),
            log = log.display()
        );
        std::fs::write(&bin, source)?;
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755))?;
        Ok(Self {
            state,
            log,
            _bin: EnvGuard::set("HERDR_BIN_PATH", &bin),
        })
    }

    /// What `tab create` answers: the workspace `tab_id`, its `workspace_id` and
    /// the `root_pane` the workspace opens.
    pub(crate) fn answer_create(
        &self,
        tab_id: &str,
        workspace_id: &str,
        root_pane: &str,
    ) -> Result<()> {
        let created = json!({
            "result": {
                "tab": { "tab_id": tab_id, "workspace_id": workspace_id },
                "root_pane": { "pane_id": root_pane },
            }
        });
        self.answer("tab create", &created.to_string())
    }

    /// What `pane layout` answers.
    pub(crate) fn answer_layout(&self, layout: &Value) -> Result<()> {
        self.answer("pane layout", &layout.to_string())
    }

    /// What the verb `<noun> <verb>` prints on stdout.
    pub(crate) fn answer(&self, verb: &str, stdout: &str) -> Result<()> {
        std::fs::write(self.state.join(format!("{verb}.out")), stdout)?;
        Ok(())
    }

    /// Make the verb `<noun> <verb>` exit `exit_code`, saying `said` on stderr when
    /// it is some text.
    pub(crate) fn fail(&self, verb: &str, exit_code: i32, said: Option<&str>) -> Result<()> {
        std::fs::write(
            self.state.join(format!("{verb}.exit")),
            exit_code.to_string(),
        )?;
        if let Some(said) = said {
            std::fs::write(self.state.join(format!("{verb}.err")), said)?;
        }
        Ok(())
    }

    /// The argv log the stub records every call's argv into.
    pub(crate) fn log(&self) -> &Path {
        &self.log
    }
}

// endregion: --- Herdr

// region:    --- Test Support

/// The three member launches a spawn hands `mount`, in member order.
pub(crate) fn launches() -> Value {
    json!([
        {
            "member": "alpha-developer",
            "args": ["^agent", "a2a", "--agent", "developer", "--name", "alpha-developer"],
        },
        {
            "member": "alpha-researcher",
            "args": ["^agent", "a2a", "--agent", "researcher", "--name", "alpha-researcher"],
        },
        {
            "member": "alpha-reviewer",
            "args": ["^agent", "a2a", "--agent", "reviewer", "--name", "alpha-reviewer"],
        },
    ])
}

/// The three panes a mount answers, in member order.
pub(crate) fn panes() -> Value {
    json!([
        { "pane_id": "pane-root", "member": "alpha-developer" },
        { "pane_id": "pane-1", "member": "alpha-researcher" },
        { "pane_id": "pane-2", "member": "alpha-reviewer" },
    ])
}

/// One `pane layout` answer: an area 120 wide over `widths`, one pane each.
pub(crate) fn layout(widths: &[(&str, i64)]) -> Value {
    let panes: Vec<Value> = widths
        .iter()
        .map(|(pane_id, width)| {
            json!({ "pane_id": pane_id, "rect": { "x": 0, "y": 0, "width": width } })
        })
        .collect();
    json!({ "result": { "layout": { "area": { "width": 120 }, "panes": panes, "splits": [] } } })
}

// endregion: --- Test Support

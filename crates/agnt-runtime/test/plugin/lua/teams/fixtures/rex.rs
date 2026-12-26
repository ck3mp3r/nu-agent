//! The rex stub: a rex binary on the path that records the argv of every call and
//! answers what the test canned for the verb.

use std::path::{Path, PathBuf};

use super::super::super::support::Result;
use super::env::EnvGuard;

// region:    --- Rex

/// A rex binary that records the argv of every call and answers what the test
/// canned for the verb, with the environment's path pointed at it for the
/// guard's life.
///
/// A call is keyed by its verb: `block inspect` with `-s` is the block inspection,
/// and without it the session lookup the port reads the marker for; `split`
/// answers the next block id, `blk-split-1`, `blk-split-2` ... in call order; every
/// other verb answers what the test set, silently and successfully, until the
/// test makes it fail.
#[cfg(unix)]
pub(crate) struct Rex {
    state: PathBuf,
    log: PathBuf,
    _path: EnvGuard,
}

#[cfg(unix)]
impl Rex {
    /// Write the stub under `temp` and put its directory first on the path.
    pub(crate) fn new(temp: &tempfile::TempDir) -> Result<Self> {
        use std::os::unix::fs::PermissionsExt;

        let root = temp.path().join("rex");
        let state = root.join("state");
        std::fs::create_dir_all(&state)?;
        let log = root.join("calls.log");
        let bin = root.join("rex");
        let source = format!(
            r#"#!/bin/sh
state='{state}'
log='{log}'
line=''
for arg in "$@"; do line="$line<$arg>"; done
printf '%s\n' "$line" >> "$log"
key="$1 $2"
if [ "$1 $2" = "block inspect" ]; then
    if [ "$3" = "-s" ]; then key="block inspect"; else key="block inspect session"; fi
fi
if [ "$1" = "split" ]; then key="split"; fi
if [ -f "$state/$key.err" ]; then cat "$state/$key.err" >&2; fi
if [ -f "$state/$key.exit" ]; then exit "$(cat "$state/$key.exit")"; fi
if [ "$key" = "split" ]; then
    n=$(cat "$state/split.count" 2>/dev/null || echo 0)
    n=$((n + 1))
    printf '%s' "$n" > "$state/split.count"
    printf '{{"block_ids":["blk-split-%s"]}}' "$n"
else
    if [ -f "$state/$key.out" ]; then cat "$state/$key.out"; fi
fi
exit 0
"#,
            state = state.display(),
            log = log.display()
        );
        std::fs::write(&bin, source)?;
        std::fs::set_permissions(&bin, std::fs::Permissions::from_mode(0o755))?;
        let path = match std::env::var_os("PATH") {
            Some(previous) => format!("{}:{}", root.display(), previous.to_string_lossy()),
            None => root.display().to_string(),
        };
        Ok(Self {
            state,
            log,
            _path: EnvGuard::set("PATH", path),
        })
    }

    /// What the verb `key` prints on stdout.
    pub(crate) fn answer(&self, key: &str, stdout: &str) -> Result<()> {
        std::fs::write(self.state.join(format!("{key}.out")), stdout)?;
        Ok(())
    }

    /// Make the verb `key` exit `exit_code`, saying `said` on stderr when it is
    /// some text.
    pub(crate) fn fail(&self, key: &str, exit_code: i32, said: Option<&str>) -> Result<()> {
        std::fs::write(
            self.state.join(format!("{key}.exit")),
            exit_code.to_string(),
        )?;
        if let Some(said) = said {
            std::fs::write(self.state.join(format!("{key}.err")), said)?;
        }
        Ok(())
    }

    /// Let the verb `key` run again after a `fail`: its failure is taken away.
    pub(crate) fn pass(&self, key: &str) -> Result<()> {
        for suffix in ["exit", "err"] {
            let path = self.state.join(format!("{key}.{suffix}"));
            match std::fs::remove_file(&path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    /// The argv log the stub records every call's argv into.
    pub(crate) fn log(&self) -> &Path {
        &self.log
    }
}

// endregion: --- Rex

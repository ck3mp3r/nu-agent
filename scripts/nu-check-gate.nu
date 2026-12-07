# The nushell syntax gate (prek `nu-check` hook): every changed `.nu` file the
# hook's `files` regex selects must parse with zero error diagnostics (ide-check
# itself always exits 0, so the gate inspects the diagnostics). The regex (the
# `files =` line under this hook in prek.toml — the dispatch-time truth) selects
# the `plugins/` and `scripts/` trees; the crates/agnt-runtime fixture plugins
# are Rust test data, some deliberately broken (broken-alongside/broken), and
# stay outside the gate via the regex.
def main [...files: path] {
  mut bad = []
  for file in $files {
    if not ($file | path exists) {
      print $"FAIL ($file): missing from the working tree \(renamed or deleted since staging)"
      $bad = ($bad | append $file)
      continue
    }
    let errors = (nu --ide-check 100 $file
      | lines
      | each {|line| $line | from json }
      | where {|d| ($d | get type) == "diagnostic" and ($d | get severity) == "Error"}
      | length)
    if $errors > 0 {
      print $"FAIL ($file): ($errors) error diagnostics"
      $bad = ($bad | append $file)
    }
  }
  print $"checked (($files | length)) files, failing (($bad | length))"
  exit (if ($bad | length) > 0 {1} else {0})
}

# Development Rules for nu-agent

## Commands

```bash
cargo build
cargo test
cargo clippy --workspace --tests -- -D warnings   # warnings are errors
cargo fmt -- --check
prek run --all-files --stage pre-push             # the hand-off and push gate
```

## Tool Discipline

**Symbol truth comes from the AST tools. `grep` is for discovering files, nothing else.**

| Question | Tool |
|---|---|
| Which files are involved? | `glob` |
| Where is `X` declared? What impls does it have? | `ast` mode `nodes` (`struct_item`, `enum_item`, `impl_item`, `function_item`) |
| Who calls `obj.method(…)`? | `ast` mode `query` over `call_expression` + `field_expression` |
| Where does the identifier `X` appear? | `ast` mode `refs` |
| What is this file's shape? | `ast` mode `tree` |
| What does this line say? | `read` |

- The `ast` tool takes **one file**. Discover the file set with `glob`, never with a recursive `grep`.
- A recursive `grep` for a symbol answers "which files mention this text" and nothing more: it misses type positions, macro-generated names and re-export paths, and cannot tell a definition from a comment.
- Query gotchas: a `#eq?` predicate must sit **last** inside the node pattern; the grammar rejects `value:` on `field_expression` as an impossible pattern; a predicate on a bare `(identifier)` is silently ignored and returns every identifier in the file.

## Testing Philosophy

### Test-Driven Development (TDD)

**Always follow the RED → GREEN → REFACTOR cycle:**

1. **RED** - Write a failing test first
2. **GREEN** - Write minimal code to make the test pass
3. **REFACTOR** - Clean up and improve the code

Never write production code without a failing test first.

### Test Organization

**No inline tests** - Tests must be in separate files in a top-level `test/` directory per crate:

```
crates/<crate>/
  src/
    lib.rs
    plugin.rs
    commands/
      info.rs
  test/
    lib.rs
    plugin.rs
    commands/
      info.rs
```

- All test files live in `test/` at the crate root, mirroring the `src/` module hierarchy
- Test files in `src/` are forbidden — no `*_test.rs` or `test.rs` file may sit next to production code
- Use the module-aware naming convention:
  - Single-file module: `src/foo.rs` with `test/foo.rs`
  - Multi-file module: `src/foo/mod.rs` with `test/foo/test.rs`
  - Forbidden: mixed `src/foo.rs` + `test/foo/test.rs`
- The `mod` declaration name is independent of the filename — `mod foo_test` can point to `test/foo.rs`
- Test support files (`helpers.rs`, `support.rs`, `shared.rs`, `driver.rs`, `utils.rs`) also live in `test/`
- Keep test files focused and organized by module
- **Test file size limit:** No test file shall exceed 500 lines. When a test file reaches this limit, split it into topical subfiles in a subdirectory of the same name (e.g. `test/session.rs` → `test/session/lifecycle.rs`, `test/session/cancel.rs`, etc.). Shared support code stays in a `test/session/support.rs` file. The `#[path]` wiring in the source module declares each split file as a separate `#[cfg(test)]` module
- A plugin's own `test/` harness lives inside the plugin directory (e.g. `plugins/nu/mermaid/test/`) and counts as test code, not a shipped script
- Declare each test module from its production module with `#[cfg(test)]` and a `#[path]` attribute. `#[path]` resolves relative to the declaring file, so the path must escape `src/`:
  ```rust
  // region:    --- Tests
  #[cfg(test)]
  #[path = "../test/foo.rs"]
  mod foo_test;
  // endregion: --- Tests
  ```
- From a subdirectory module (`src/foo/mod.rs`), add one more `../`:
  ```rust
  // region:    --- Tests
  #[cfg(test)]
  #[path = "../../test/foo/test.rs"]
  mod test;
  // endregion: --- Tests
  ```
- Do not write `#[path = "test/foo.rs"]` from a file in `src/` — that resolves to `src/test/foo.rs`, not the crate-root `test/` directory
- When unit tests in a source file become large, split them into topical files under `test/` and declare each one

### Test Categorization

Tests are split into **unit** and **integration** categories. Integration tests spin up real servers, bind TCP ports, do network I/O, or are inherently slow. Unit tests are pure logic with no network and no real servers.

**Unit test speed limit:** Every unit test MUST complete in under 1 second. If a test constructs a real HTTP client (`reqwest::Client`), performs TLS initialization (`rustls`/`ensure_crypto_provider`), opens a database, loads a system keychain, or resolves config from disk, it is an integration test — gate it behind `#[cfg(all(test, feature = "integration"))]` regardless of where the test file lives.

**Unit tests MUST NOT call integration-level constructors.** Functions like `build_acp_runtime()` that construct real provider clients, build HTTP clients, or probe keychains are integration-level. A unit test that calls such a function directly or transitively (e.g., through `new_session()` → `open_session()` → `build_acp_runtime()`) is an integration test in disguise. Inject a mock builder instead.

Integration test modules are gated behind the `integration` cargo feature:

```rust
#[cfg(all(test, feature = "integration"))]
#[path = "../../test/server/test.rs"]
mod test;
```

The feature is defined in `crates/agnt-a2a/Cargo.toml`, `crates/agnt-acp/Cargo.toml`, `crates/agnt-cli/Cargo.toml`, `crates/agnt-runtime/Cargo.toml`, `crates/agnt-tui/Cargo.toml`, and `crates/agnt-plugin/Cargo.toml`. Enabling it on `agnt-plugin` or `agnt-tui` propagates to `agnt-runtime`.

`cargo nextest` is the test runner. Profiles live in `.config/nextest.toml`:

| Profile | Purpose |
|---------|---------|
| `default` | Unit tests only — fast feedback, high parallelism |
| `integration` | All tests — lower parallelism, one retry for flaky server tests |
| `ci` | Full suite for CI — no retries, JUnit XML output |

Commands:

```bash
cargo nextest run                                  # unit tests only (fast)
cargo nextest run --features integration           # unit + integration
cargo nextest run --features integration --profile integration  # integration with retries
cargo nextest run --features integration --profile ci           # CI run, JUnit output
```

In the Nix dev shell these are wrapped as `tests` (unit only), `tests-all` (unit + integration), and `tests-integration` (integration only, with retries), plus `tests-lua` and `tests-all-lua` for the Lua backend.

The pre-push hook runs the full suite: `cargo clippy --workspace --tests -- -D warnings` lints all test code including integration modules, then `cargo nextest run --features integration --profile ci` runs everything and writes `target/nextest/ci/junit.xml`, and finally `cargo test --doc --workspace` runs all doctests. `--all-features` is not a valid battery invocation: exactly one scripting backend (`plugin-nu` or `plugin-lua`) compiles into a build, so the lua variant repeats clippy and nextest with `--no-default-features --features "plugin-lua"` and `--no-default-features --features "plugin-lua,integration"` — four hooks in total. The five crates that depend on `agnt-runtime` carry the backend in their own `default` features (`default = ["agnt-runtime/plugin-nu"]`), so `cargo build -p agnt-cli` and every other single-package command resolve a backend; the workspace dep edges pass `default-features = false`, so `--no-default-features` drops every request and the lua build stays on one backend. A single-package build with `--no-default-features` therefore selects no backend and fails the guard — name one, or build the workspace with `--features plugin-lua`.

The `#[cfg(all(test, feature = "integration"))]` gating in code is authoritative — there is no hand-maintained list of integration test modules. Find the files that carry the gate with:

```bash
grep -rl 'feature = "integration"' crates/*/src crates/*/test
```

All other test modules are unit tests. `agnt-tui` and `agnt-tty` have no integration test modules.

**Manifest lint allocation for integration-gated dev-dependencies.** A dev-dependency reached only from a module gated by `#[cfg(all(test, feature = "integration"))]` looks unused to a default-profile unit build, so Cargo's `cargo::unused_dependencies` lint reports it. Cargo cannot scope that lint to a feature, so such a crate sets the level to `allow` in its own `[lints.cargo]` table and names every suppressed dependency in a comment above the setting. Every crate that does not carry integration-gated dev-dependencies keeps the default `warn` level. Do not remove the dependency to silence the warning — the integration tests need it.

### No test-only code in production

**Production code** is any `.rs` file not in `test/`. The following are banned in production files:

- `#[cfg(test)]` on any `fn` (only `mod` declarations for test modules are allowed)
- Test-only accessor methods that expose private fields solely for tests
- `pub(crate)` fields or methods added so tests can peek at internal state

**Test through the public boundary.** If the API doesn't expose enough to verify a behavior, the API is missing a method — not the test missing a backdoor. A test that needs internal state means either the test is testing implementation details (rewrite to assert outcomes through the public API) or the design is wrong (internal state shouldn't matter, only its observable effects).

**Pre-existing violations are still violations.** Do not fix them inline on an unrelated task — create a separate task and complete it. Recording a finding without scheduling its fix is not a disposition. Reviewers MUST NOT cite "pre-existing" as a reason to leave a flagged violation unfixed.

### Banned Test Anti-Patterns

These test patterns are **banned**. They verify what the compiler already enforces for free. They give false confidence by inflating the test count without testing any behavior.

- ❌ NO: **Compile-time trait-bound assertion tests** — `fn assert_send<T: Send>() {}` / `assert_send::<MyType>()`. If the type were not `Send`, the crate would not compile. The test adds zero information.
- ❌ NO: **`assert_sync` / `assert_sink` / `assert_<Trait>` probe tests** — same tautology. The compiler enforces trait conformance at every call site that uses the bound.
- ❌ NO: **Tests that only assert a type implements a trait** without calling a method and checking the result. Constructing a value and passing it to a generic function with a trait bound is testing the compiler, not the code.
- ❌ NO: **Tests with empty or trivial bodies** — every test must execute at least one function call and assert at least one observable result. A test that only checks a constant or a type-level property is not a test.
- ❌ NO: **Tests that re-verify compiler guarantees** — `Send`, `Sync`, `Unpin`, trait bounds, `Clone`, `Default` — these are all compiler-enforced. A test that asserts them adds zero value.

**What to write instead:**
- ✅ YES: Call the function under test with real arguments and assert on the return value or observable side effect
- ✅ YES: Use DI mocks (trait implementations in the test file) to inject controlled inputs and capture outputs
- ✅ YES: Every test must be behavioral — if the implementation is wrong, the test fails; if the implementation is right, the test passes; if the test passes regardless of the implementation, it is a bad test

### Manual Verification

When a task requires manual verification (e.g., terminal behavior, TUI rendering),
run the binary in a real terminal and verify by hand. Do NOT:

- Write nushell scripts with `job spawn`, `job send`, `job kill` to automate terminal interaction
- Write shell scripts that spawn the binary in a PTY and poll for exit
- Invent test automation that is not in the task spec

Manual verification means you run the command, observe the result, and report it.
If a behavior cannot be verified manually, flag it — do not script around it.

### Task Scope Discipline

Do exactly what the task spec says. If the task says "fix code", fix the code.
If the task says "write tests", write tests. If the task says "manual verification",
verify manually. Do not invent additional work, scripts, or tooling that is not
in the task's INCLUDED scope. If you discover work that needs doing but is not
in the scope, flag it for the orchestrator — do not do it inline.

A task spec never grants edits to the baseline ledgers
(`crates/agnt-testkit/test/architecture/`) or to the architecture checkers and
the walk they measure (`crates/agnt-testkit/src/architecture/`), unless the spec
names the task as a sanctioned drain or a re-measure. "Make the suite green" is
not such a grant: recording a new baseline row to silence a checker is the
growth the review gate exists to catch. If a task needs a baseline change and
the spec does not grant it, stop and report it.

### Dependency Injection & Mocking

**Every external dependency MUST be injected via a trait.** Mocking is mandatory, not optional.

- ❌ NO: A constructor that hardcodes I/O (e.g. `open_session()` calling `build_acp_runtime()` directly)
- ✅ YES: Define a trait (`RuntimeBuilder`, `SessionUpdateSink`, `PermissionRequestSink`) and store it on the struct. Production uses the real impl; tests use a mock in the test file.
- ❌ NO: A unit test that constructs a real HTTP client, opens a database, or probes a keychain. Without DI the test either becomes an integration test (slow, fragile) or production gets `#[cfg(test)]` backdoors (banned). Fix the DI, do not gate the test.
- ✅ YES: Mock external dependencies (LLM APIs, filesystem, network, keychain, databases) and Nushell's `EngineInterface`.

**The DI boundary is where the trait object lives.** `Arc<dyn RuntimeBuilder>` on `AcpSessionManager` is the same exception as `dyn ClosureEvaluator` on `AgentRuntime` — crate boundary, not internal code.

### Code Coverage

Code coverage is measured with `cargo-llvm-cov` (LLVM source-based instrumentation, stable Rust).

```bash
cargo install cargo-llvm-cov --locked
rustup component add llvm-tools-preview
cargo llvm-cov --workspace --html --output-dir coverage/
```

- Coverage is a second quality dimension next to clippy: clippy finds suspicious code, coverage finds code no test executes.
- Test files live in `test/` (singular), which the default exclusion patterns do not cover — pass `--ignore-filename-regex '(/test/|/test$)'` to keep them out of the report.
- `--fail-under-lines <N>` exits non-zero when total line coverage drops below `N` percent. No threshold is enforced yet.
- Full workflow, output formats, per-crate runs, and CI integration: `docs/coverage.md`.

## Code Quality

- Write tests before implementation
- Keep functions small and focused
- **Source file size limit:** No production source file shall exceed 500 lines. When a source file reaches this limit, split it into topical submodules in a subdirectory of the same name (e.g. `src/session.rs` → `src/session/lifecycle.rs`, `src/session/cancel.rs`, etc.). Shared support code stays in a `src/session/support.rs` file. The `mod` declarations and reexports live in the parent `src/session/mod.rs`. The limit applies going forward — it is not retroactively enforced on existing modules. The limit covers shipped plugin production scripts too: every `*.lua` and `*.nu` file inside a plugin's `lua/` and `nu/` trees (e.g. `plugins/lua/mermaid/`, `plugins/nu/mermaid/`). A plugin's own `test/` harness (e.g. `plugins/nu/mermaid/test/render.nu`) is exempt, as the crate rule exempts `test/` files
- Use meaningful names for tests (describe what they verify)
- Each test should verify one behavior
- Refactor only when tests are green
- No hidden global mutable state — use explicit state via structs
- **Crate splits and seams:** see `docs/design-choices.md` §1 for the forbidden-edge rule and the no-temporary-seams rule.
- **Lift sweep before adoption.** Before a module moves into another crate, run the sweep: (a) single-expression free functions (`fn x(..) -> T { expr }`), (b) string comparisons on identifiers (`== "vendor"`, `contains("…")`, `starts_with("…")`). Resolve what it surfaces in the lift commit: inline or delete helper wrappers, isolate identifier sniffing into one named adapter with a doc note. Never promote either into the new crate. Keep a wrapper when it separates a pure, testable unit from a side effect.

### Constructor Patterns

Follow the rust10x fluid API conventions:

- `Default` for sync empty constructors — do not use `new() -> Self` with empty arguments
- `new(...)` for the primary constructor with obvious common arguments
- `from_...(...)` for secondary constructors
- `with_...(self, ...) -> Self` for fluent chainable setters (consuming pattern, not `&mut self`)
- `append_...(self, ...)` for adding single items, `append_...s(self, ...)` for `IntoIterator`
- `set_...(&mut self, ...)` for property setters taking `&mut self`
- Use `impl Into<...>` for constructor and setter parameters where appropriate
- Separate `Builder` struct with `.build()` only when construction is complex, requires validation, or is fallible (returning `Result`)

### Method & API Design

**Read `docs/design-choices.md` before adding a crate, layer, event, or rendering path.** Key laws (with enforcement status stated there):

- **Behavior lives on the data owner** — methods on `X`, not free functions hugging its fields. Free function only as a pure standalone transform owning no state.
- **Producer ships data; drawer derives display** — no rendered payload carried outward. Drawer owns its vocabulary and implements a local trait for the foreign data type (`impl ToolView for ToolCall`). Static dispatch, match on use, never store the resolution.
- **No string sniffing** — decisions come from enum variants, not text parsing. Text fields are content for display only.
- **Substrate carries data only** — no rendered lines, display blocks, or style hints in kernel/adapter records.
- **Composition root is builder-gated** — completeness at build time (every required part a constructor parameter), or `Default`. No half-built configs.
- **Fewer functions** — one well-named method per behavior; a second entry point is a trait seam, not another function.

Code conventions not covered by design-choices:

**Names describe behavior — never shape.**
- ❌ NO: names encoding parameters, options, or call-variant: `run_hydrated_interactive_loop_with_external_prompts`.
- ❌ NO: builder seams named by origin: `with_spawn_render_loop`, `with_a2a_task_rx`.
- ✅ YES: verb + receiver on the owning type: `run(runtime, config)`; builder seams by ROLE (`with_event_sink`, `with_control_intake`) — surface words (tui/a2a/render) never appear in core naming.

### Code Structure (rust10x regions)

Organize source files in this order:

1. Primary public types
2. Supporting public types
3. Public functions
4. Public inherent implementations (grouped by purpose: Constructors, Chainable setters, Accessors)
5. Trait implementations (in separate `impl` blocks)
6. Private support functions/types (`// region: --- Support`)
7. Unit tests (`// region: --- Tests`)

Use code regions for meaningful sections:

```rust
// region:    --- Types
// endregion: --- Types

// region:    --- Froms
// endregion: --- Froms

// region:    --- Support
// endregion: --- Support

// region:    --- Tests
// endregion: --- Tests
```

Group `From` implementations together in a `Froms` region. Place private helpers in a `Support` region. Do not create regions merely to label every `impl` block.

### Error Handling

- Use `thiserror` for error enums (purpose-built, ergonomic `#[error("...")]` syntax)
- Define `pub type Result<T> = core::result::Result<T, Error>` in `error.rs`, re-export from `lib.rs`/`main.rs`
- `Custom` variant with `#[from(String, &String, &str)]` for easy `.ok_or("message")?`
- External error types below `// -- Externals` comment
- Application-specific variants above
- `Custom` variant always on top

### Modern Rust (Edition 2024)

- Use if-let chains: `if let Some(x) = foo && x > 0 { ... }` — do NOT nest `if` inside `if`
- Avoid `ref` bindings — use match ergonomics
- Inline format args: `println!("{name}")` not `println!("{}", name)` for simple variables
- `async || {}` closures supported (use `AsyncFn`, `AsyncFnMut`, `AsyncFnOnce` traits)
- Avoid manual pattern match when possible: `line.trim_start_matches([' ', '\t'])` not `|c: char| c == ' ' || c == '\t'`

### No Parallel Developer Agents

**NEVER run two developer agents concurrently on the same repository.**

Compiled projects share a build cache, lock files, and the working tree.
Parallel agents will corrupt each other's builds and produce interleaved file edits.

- Delegate one developer task at a time
- Wait for it to complete before delegating the next
- Researcher and reviewer agents may run in parallel with each other, but never alongside a developer

### No Terminating Processes You Did Not Start

**No agent — orchestrator, developer, researcher, or reviewer — SHALL terminate any process it did not start itself. This includes other agents' processes, the agent harness/mesh, and any long-running process not owned by the agent's own task.**

A blocked task is reported to the owner of the process. It is never resolved by killing that process.

### Review Before Commit

**Always run a review before `git commit`. No exceptions.**

```bash
cargo clippy --workspace --tests -- -D warnings
cargo test --workspace
```

Those are the fast per-task gates. Before every review handoff and before every
push, the battery MUST pass too: `prek run --all-files --stage pre-push`, the
hook whose steps are described under Commands. The battery is the gate because
feature-gated test code compiles only under it: a `#[cfg(all(test, feature =
"integration"))]` module that stops compiling passes every fast gate above and
fails only here.

A reviewer subagent must sign off before committing. Clippy warnings are
build failures. `#[allow(...)]` is never acceptable — fix the code instead.

### `unwrap()` / `expect()` Policy

- ❌ NO: `unwrap()` or `expect("...")` in production code
- ❌ NO: `unwrap()` or `expect("...")` in test or example code
- ✅ YES: `unwrap_or`, `unwrap_or_else`, `if let`, `?`, `.ok_or("should have ...")?`
- ✅ YES: locking a `std` mutex or `RwLock` through an owner method or a file-private helper
  containing `.lock().unwrap_or_else(|e| e.into_inner())`; production code recovers from
  poison and SHALL NOT `.unwrap()` or `.expect()` a lock result
- For tests, use `.ok_or("should be ...")?` with `type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>`

### Module Files

Use `mod.rs` primarily for module declarations and intentional reexports. Put those declarations and reexports in a `Modules` region after any module-level documentation:

```rust
//! Module-level documentation.

// region:    --- Modules

mod event_base;
mod support;

pub use event_base::*;

// endregion: --- Modules
```

Implementation details should normally live in dedicated source files rather than in `mod.rs`.

### `#[allow(...)]` Is Never a Fix

Suppressing a clippy warning is not fixing it. If clippy flags something,
fix the underlying code. The only exception is `#[allow(dead_code)]` on
test helpers that are intentionally unused — and even then, prefer deleting
the dead code.

## SOLID Principles

**No dynamic dispatch! Use static dispatch with generics.**

- ❌ NO: `Box<dyn Trait>`, `&dyn Trait`, trait objects in internal code
- ✅ YES: Generics with trait bounds `T: Trait`
- ✅ EXCEPTION: nu-plugin API boundary, rig's `ModelHandle`/`ConversationMemory`, and crate-level DI boundaries (`dyn ClosureEvaluator`, `dyn RuntimeBuilder`, `Box<dyn WorkUnit>` in the agnt-storage engine mailbox) can use dynamic dispatch (required by the framework, for testability, or because the generic alternative is an enum coupling every storage work kind)
- Follow SOLID principles throughout:
  - **S**ingle Responsibility: One reason to change
  - **O**pen/Closed: Open for extension, closed for modification
  - **L**iskov Substitution: Subtypes must be substitutable
  - **I**nterface Segregation: Many specific interfaces over one general
  - **D**ependency Inversion: Depend on abstractions, not concretions

### Event/Channel Design (rust10x 3-level architecture)

When designing event/channel systems, follow the 3-level pattern:

- **Level 1** (Event Base): Channel backend normalization — `MpscTx<M>`/`MpscRx<M>`, etc. Backend-agnostic facade with application-owned errors.
- **Level 2** (Use-Case Aliases): Type aliases over Level 1 for specific use cases — `type TuiTx = MpscTx<TuiEvent>`. Topology choice lives in one place.
- **Level 3** (Domain Types): Domain-specific endpoint types with domain operations — `AiJobTx::exec_request()` instead of raw `.send()`. Owns error translation from Level 1.

Domain types should not leak Level 1 error types. Translate at the boundary.

### Trait Design

Every required trait method must be callable by at least one production code
path. If a method only exists to satisfy the compiler, the trait is designed
wrong — make it optional (provide a default implementation) or redesign the
interface.

```rust
// ❌ WRONG — choose() is required but never called in production
pub trait AskApprovalHook {
    fn choose(&mut self, ...) -> AskChoice;           // required, never called
    fn choose_with_sink(&mut self, ...) -> AskChoice { // optional, always called
        self.choose(...)
    }
}

// ✅ CORRECT — single method, covers all call sites
pub trait AskApprovalHook {
    fn choose<S: Sink>(&mut self, ..., sink: Option<&mut S>) -> AskChoice;
}

**Trait methods carry the behavior.** If a trait's logic lives in companion free functions or wrapper impls, the trait is misdesigned — move the method onto the trait (default impl where the logic is shared).

### No Delegation Chains

A delegation chain is a type that implements a trait by forwarding every method to
an inner field — `self.inner.method()` for each trait method. This is a SOLID
violation: the wrapper type has no responsibility of its own, it just adds a layer.

Delegation chains indicate the trait is implemented on the wrong type. If type B
owns the data and type A wraps B just to implement a trait, either:
1. Implement the trait on B directly (B owns the data, B owns the behavior)
2. Or eliminate the trait — if the caller can call B directly, the trait and the
   wrapper are unnecessary indirection

- ❌ NO: `TuiInteractiveUi` implements `DisplayStateUi` by calling `self.renderer.set_*()`
       which calls `self.state.set_*()` — 3 layers, zero behavior added
- ✅ YES: The render loop calls `AppState::reduce_ui_state_event()` directly — no wrapper

If you find yourself writing `fn method(&mut self) { self.inner.method() }`, stop.
Either implement the trait on the inner type or eliminate the indirection.

```

## Streaming HTTP

When working with LLM streaming responses:

- ✅ Use `read_timeout()` — fires only when no bytes received; resets on each chunk
- ❌ Never use `timeout()` — kills the entire request after a fixed deadline,
  breaking long but active streaming responses

## Configuration System

See `docs/content/docs/user/configuration.md` for the full field reference and provider examples.

### Loading from config.toml

`PluginConfig` is loaded via `toml_config::load()` (`crates/agnt-runtime/src/config/toml_config.rs`) from `config.toml`. All new features go through this single path.

The `PluginConfig` struct holds top-level blocks: `models`, `providers`, `compaction`, `mcp`, `permissions`, `agents`, `preamble`, `a2a_enabled`, `session_store`.

### Precedence chain (highest → lowest)

1. CLI flags — applied in `resolve_with_new_config()` (`crates/agnt-plugin/src/command/agent/runtime_build.rs`)
2. Persona front matter — `model:` field selects a role or literal model
3. Role-level config — `ModelRoleConfig` record for the selected role (e.g. `models.heavy`), applied in `PluginConfig::resolve_model()`
4. Model-level config — `providers.<name>.models.<name>` fields, applied in `PluginConfig::resolve_model()`
5. Environment variables — `Config::from_env()` in `config/mod.rs`
6. Built-in defaults — `unwrap_or(N)` at usage sites in executor/runtime

### The `None` rule

Every `Option` field on the runtime `Config` struct must have at least one real input path (env var, config.toml key, or CLI flag). **Hardcoding `None` in a parsing function is a bug.** This applies to `ModelRoleConfig` fields too — every optional field must be settable via the role config record, a model-level override, an env var, or a CLI flag. Intentional exceptions — fields resolved separately at runtime and not user-configurable:
- `preamble` — resolved via `resolve_preamble()` from provider/model preamble config
- `provider_kind` — resolved from the `provider` key inside the provider config block

### Adding a new config field

```
1. Add field to `ModelRoleConfig` struct + parse in `toml_config::load()` models sub-record parsing
2. Apply in `resolve_model()` role-level block (`if config.field.is_none()`)
3. Add env var `AGENT_<FIELD_UPPER>` to `Config::from_env()`
4. Add CLI flag in `crates/agnt-plugin/src/command/agent/mod.rs` + apply in `apply_cli_flags()`
5. Add tests in the corresponding `test/` directory file — NO inline tests
6. Update `docs/content/docs/user/configuration.md`
```

### Test Structure (rust10x conventions)

Every test function follows this layout:

```rust
#[test]
fn test_module_function_variant() -> Result<()> {
    // -- Setup & Fixtures
    // ... code that preps/sets the context for the test

    // -- Exec
    // ... code that executes the function to be tested

    // -- Check
    // ... assertions and verification
    Ok(())
}
```

- `type Result<T> = core::result::Result<T, Box<dyn std::error::Error>>` at the top of every test module
- Test naming: `test_[module_path_name]_[function_name]_[variant]`
- Section comments in every test: `// -- Setup & Fixtures`, `// -- Exec`, `// -- Check`
- Use `// -- Exec & Check` when exec and checks are in a `for` loop
- No `unwrap()` — use `.ok_or("should be ...")?`
- Test support functions at the end under `// -- Test Support` (inline) or `// region: --- Test Support` (dedicated file)
- For temp data files, use paths like `tests-data/.tmp/test_function_name/`

## Design Choices & Target Architecture

- `docs/design-choices.md` — per-change patterns (forbidden edges, kernel as data plane, producer-ships-data, text parsed once, builder-gated composition root, loop owner, store-owned transcript ETL). Each rule marked *enforced* or *direction*.
- `docs/target-architecture.md` — the numbered checks (`ARCH-1` … `ARCH-12`) that fail the build when a structural property stops holding. A slice is accepted against those assertions, never against "tests pass".

## Reviewing a change

A review is the judgement the author cannot supply about their own work. It is not a second test run.

- ✅ **Diff against the spec**, including every change the report does not mention — the unreported change is the highest-yield finding.
- ✅ **Load-bearing claims checked by inspection**: a lockfile delta, a moved import, a count that must be exact. Use a targeted command only where reading cannot answer — `git diff -- <path>`, `cargo metadata --no-deps`, `cargo tree -p <crate> --edges normal`.
- ✅ **The laws**: no `#[allow(...)]`, no `unwrap()`/`expect()`, no new dependency edge, no test-only code in production, symbol truth from the AST tools.
- ✅ **The baseline ledgers only shrink**: diff the ledger files against the branch point, keyed by row with line number stripped. A row the branch point did not record is growth and needs a recorded ruling. The monotonicity gate catches net growth only — a same-file swap that nets to zero is the reviewer's to catch. Mechanism: `docs/target-architecture.md` §4.
- ✅ **Test adequacy**: does a test fail *without* this change? If the behaviour is unpinned, say so — that is a finding.
- ✅ **Modularity**: a change that grows a production source file already over the 500-line limit is a violation. Flag it and schedule a split into a topical submodule — do not accept the growth inline.
- ❌ Re-running the full suite the developer already ran on the same tree. It answers a question the diff already answers, and it makes the reviewer certify behaviour, which a green suite cannot do.
- ❌ Restating the developer's report as the verdict. A review that agrees with the report has verified nothing.
- ❌ **Leaving a flagged finding unfixed because it is pre-existing.** "Pre-existing" states where a violation came from, not whether it gets fixed. A reviewer may record origin in the verdict, but every flagged violation leaves the review as its own created fix task — a verdict that records a violation without scheduling its fix has failed.

## Docs Guardrails (Tool/Authz/TUI changes)

When changing tool handler modules, permission UX, or TUI transcript rendering:

- Follow `docs/contribution-guardrails.md` checklist (inline permission card, viewport invariants, sticky controls)
- Keep `docs/content/docs/user/usage.md` aligned with user-visible behavior changes

**Repo files never reference internal notes.**
- ❌ NO: note IDs, ADR-note citations, or session-note links in `AGENTS.md`, `docs/`, code comments, or commit messages.
- ✅ YES: the law stands on its own text; provenance lives in the session ledger, and notes may reference repo files — never the reverse.
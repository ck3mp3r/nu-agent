{
  inputs,
  system,
  pkgs,
  cargoToml,
  cargoLock,
  overlays,
  self,
}: let
  # Short commit SHA injected into the build environment. Nix builds from a
  # store source without `.git`, so `build.rs` cannot run `git rev-parse`.
  # Nix pins `shortRev`/`dirtyShortRev` to 7 chars, so cut the full revision
  # instead. `dirtyRev` carries a `-dirty` suffix past the 8-char cut.
  gitSha = builtins.substring 0 8 (self.dirtyRev or self.rev or "unknown");

  # Final-derivation arguments. Volatile values belong here only: anything in
  # `args` would key the deps derivation and defeat the cache.
  finalArgs = {
    env.AGENT_GIT_SHA = gitSha;
    doCheck = false;
  };

  # The package set the derivations actually link against. rustnix builds every
  # Linux target with a static musl cross set, so a library taken from the host
  # set would pull the runner's glibc into the `-static` link. On darwin this
  # resolves to the native set.
  targetPkgs =
    (inputs.rustnix.lib.rust.mkCrossPkgs {
      inherit system overlays;
      nixpkgs = inputs.nixpkgs;
      target = system;
    }).pkgs;

  # Arguments every derivation receives verbatim. Everything that decides how
  # dependencies compile belongs here: the `*-sys` flags, the pkg-config path,
  # and the inputs the dependency build scripts read. Cargo fingerprints the
  # env that build scripts declare, so a value that differs between the deps
  # and final builds reruns those scripts and recompiles the dependencies.
  # Compile-affecting env goes in `args.env`; volatile env goes in
  # `finalArgs.env`.
  args = {
    buildInputs = [targetPkgs.aws-lc targetPkgs.libgit2];
    nativeBuildInputs = [targetPkgs.pkg-config targetPkgs.gitMinimal targetPkgs.cacert];
    env = {
      PKG_CONFIG_PATH = "${targetPkgs.libgit2.dev}/lib/pkgconfig:${targetPkgs.aws-lc.dev}/lib/pkgconfig";
      AWS_LC_SYS_USE_SYSTEM = "1";
      LIBSQLITE3_SYS_USE_PKG_CONFIG = "0";
    };
  };

  # Check derivations opt-in. Each entry supplies the extra args for one
  # `craneLib.cargo*` derivation, which reuses the exported deps artifacts.
  checkSpec = {
    nextest = {
      nativeCheckInputs = [pkgs.nushell pkgs.gitMinimal pkgs.cacert];
      # The suite writes a theme preference under the config dir; the sandbox
      # leaves `$HOME` unwritable.
      env = {HOME = "/build";};
    };
    clippy = {};
    fmt = {};
  };

  # A check spec for a build whose `args.cargoExtraArgs` select a backend.
  # `cargo fmt` accepts neither feature nor lock flags, so its check clears
  # them; the other checks keep the build's flags.
  checkSpecWithoutCargoArgs = checkSpec // {fmt = checkSpec.fmt // {cargoExtraArgs = "";};};

  # Build the entire workspace once per scripting backend. No `-p` flag means
  # cargo builds every workspace member, so both binaries land in $out/bin and
  # every shared crate is compiled once. `bundle = true` also emits the release
  # archive from that same output.
  nushell = inputs.rustnix.lib.rust.buildTargetOutputs {
    inherit
      cargoToml
      cargoLock
      overlays
      system
      ;
    inherit args finalArgs;
    nixpkgs = inputs.nixpkgs;
    src = ../.;
    pname = "nu-agent-nushell";
    checks = checkSpec;
    bundle = true;
  };

  # The Lua backend's build. The cargo flags reach the deps derivation, the
  # package and every check derivation alike, so the Lua deps cache keys on the
  # backend and the Lua checks test the Lua variant.
  lua = inputs.rustnix.lib.rust.buildTargetOutputs {
    inherit
      cargoToml
      cargoLock
      overlays
      system
      ;
    inherit finalArgs;
    nixpkgs = inputs.nixpkgs;
    src = ../.;
    pname = "nu-agent-lua";
    args = args // {cargoExtraArgs = "--locked --no-default-features --features plugin-lua";};
    checks = checkSpecWithoutCargoArgs;
    bundle = false;
  };

  nushellPackages = nushell.packages;
  luaPackages = lua.packages;

  nu-agent-lua = luaPackages.default;

  # Named packages symlink into the combined derivation. They reference the
  # same store path, so Nix does not rebuild any Rust code.
  plugin = pkgs.runCommand "nu-agent-plugin" {} ''
    mkdir -p $out/bin
    ln -s ${nushellPackages.default}/bin/nu_plugin_agent $out/bin/nu_plugin_agent
  '';
  agent = pkgs.runCommand "nu-agent-cli" {} ''
    mkdir -p $out/bin
    ln -s ${nushellPackages.default}/bin/agent $out/bin/agent
  '';

  # Both variants ship both binaries, so the combined package keeps one
  # subdirectory per variant instead of a shared `bin/`. The CI build-and-cache
  # job builds this attr, so one publish covers both variants' closures.
  nu-agent-all = pkgs.runCommand "nu-agent-all" {} ''
    mkdir -p $out
    ln -s ${nushellPackages.default} $out/nushell
    ln -s ${luaPackages.default} $out/lua
  '';
in {
  packages =
    nushellPackages
    // {
      # The release workflow builds `.#archive`.
      archive = nushellPackages.bundle;
      inherit nu-agent-all nu-agent-lua plugin agent;
    };

  # Check derivations, one set per backend. They reuse the exported deps
  # artifacts, so they recompile only the workspace crates. Flattened because
  # `nix flake check` rejects a check that is not a derivation.
  checks =
    pkgs.lib.mapAttrs' (name: drv: pkgs.lib.nameValuePair "nushell-${name}" drv) nushell.checks
    // pkgs.lib.mapAttrs' (name: drv: pkgs.lib.nameValuePair "lua-${name}" drv) lua.checks;

  # Export apps
  apps = {
    default = {
      type = "app";
      program = "${nushellPackages.default}/bin/agent";
    };
  };
}

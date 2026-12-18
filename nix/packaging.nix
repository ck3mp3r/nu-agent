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

  # Final-derivation arguments. Volatile values belong here only: anything
  # passed as `depsExtraArgs` would key the deps derivation and defeat the cache.
  #
  # libsqlite3-sys: nixpkgs' cargo hook exports LIBSQLITE3_SYS_USE_PKG_CONFIG=1
  # from preConfigureHooks, which outranks sqlx's `bundled` feature. preBuild
  # runs after configurePhase, so the override sticks there.
  buildArgs = {
    env.AGENT_GIT_SHA = gitSha;
    # buildRustCrate per-crate derivations do not run the pkg-config setup
    # hook, so nothing exports PKG_CONFIG_PATH even when libgit2 is a
    # nativeBuildInput. Export it directly: libgit2-sys build.rs probes the
    # system library via pkg-config before falling back to vendoring.
    env.PKG_CONFIG_PATH = "${pkgs.libgit2.dev}/lib/pkgconfig:${pkgs.aws-lc.dev}/lib/pkgconfig";
    # aws-lc-sys: nixpkgs' cargo hook exports AWS_LC_SYS_USE_SYSTEM=1 from
    # preConfigureHooks and aborts when no system AWS-LC is visible. That
    # crate override lives in nixpkgs' default-crate-overrides, which
    # buildRustPackage does not apply here, so supply the library ourselves.
    buildInputs = [pkgs.aws-lc];
    nativeBuildInputs = [pkgs.pkg-config pkgs.libgit2 pkgs.gitMinimal pkgs.cacert];
    doCheck = false;
    preBuild = ''export LIBSQLITE3_SYS_USE_PKG_CONFIG=0'';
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

  # Build the entire workspace once. No `-p` flag means cargo builds every
  # workspace member, so both binaries land in $out/bin and every shared crate
  # is compiled once. `bundle = true` also emits the release archive from that
  # same output.
  build = inputs.rustnix.lib.rust.buildTargetOutputs {
    inherit
      cargoToml
      cargoLock
      overlays
      system
      ;
    nixpkgs = inputs.nixpkgs;
    src = ../.;
    pname = "nu-agent";
    checks = checkSpec;
    bundle = true;
    extraArgs = buildArgs;
  };

  buildPackages = build.packages;

  # Named packages symlink into the combined derivation. They reference the
  # same store path, so Nix does not rebuild any Rust code.
  plugin = pkgs.runCommand "nu-agent-plugin" {} ''
    mkdir -p $out/bin
    ln -s ${buildPackages.nu-agent}/bin/nu_plugin_agent $out/bin/nu_plugin_agent
  '';
  agent = pkgs.runCommand "nu-agent-cli" {} ''
    mkdir -p $out/bin
    ln -s ${buildPackages.nu-agent}/bin/agent $out/bin/agent
  '';
in {
  packages =
    buildPackages
    // {
      # The release workflow builds `.#archive`.
      archive = buildPackages.bundle;
      inherit plugin agent;
    };

  # Check derivations. They reuse the exported deps artifacts, so they
  # recompile only the workspace crates.
  checks = build.checks;

  # Export apps
  apps = {
    default = {
      type = "app";
      program = "${buildPackages.nu-agent}/bin/agent";
    };
  };
}

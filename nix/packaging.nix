{
  inputs,
  system,
  pkgs,
  cargoToml,
  cargoLock,
  overlays,
  self,
}: let
  supportedTargets = ["aarch64-darwin" "aarch64-linux" "x86_64-darwin" "x86_64-linux"];

  # Short commit SHA injected into the build environment. Nix builds from a
  # store source without `.git`, so `build.rs` cannot run `git rev-parse`.
  # Nix pins `shortRev`/`dirtyShortRev` to 7 chars, so cut the full revision
  # instead. `dirtyRev` carries a `-dirty` suffix past the 8-char cut.
  gitSha = builtins.substring 0 8 (self.dirtyRev or self.rev or "unknown");

  # Shared by both buildTargetOutputs calls. Identical extraArgs make both
  # resolve to the same build.nix derivation (extraArgs merges last there), so
  # cargo runs once and the archive tars that same output.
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
    doCheck = false;
    preBuild = ''export LIBSQLITE3_SYS_USE_PKG_CONFIG=0'';
  };

  # Install data for pre-built releases (will be generated during release)
  installData = {
    aarch64-darwin =
      if builtins.pathExists ../data/aarch64-darwin.json
      then builtins.fromJSON (builtins.readFile ../data/aarch64-darwin.json)
      else {};
    aarch64-linux =
      if builtins.pathExists ../data/aarch64-linux.json
      then builtins.fromJSON (builtins.readFile ../data/aarch64-linux.json)
      else {};
    x86_64-darwin =
      if builtins.pathExists ../data/x86_64-darwin.json
      then builtins.fromJSON (builtins.readFile ../data/x86_64-darwin.json)
      else {};
    x86_64-linux =
      if builtins.pathExists ../data/x86_64-linux.json
      then builtins.fromJSON (builtins.readFile ../data/x86_64-linux.json)
      else {};
  };

  # Build the entire workspace in one derivation. No `-p` flag means cargo
  # builds every workspace member, so both binaries land in $out/bin and
  # every shared crate is compiled once.
  #
  # The check phase is off: this derivation exists to fill the binary cache,
  # so nixpkgs' check hook must not compile and run the test suite inside the
  # build. Tests gate branch pushes in the `test` job instead.
  combinedPackages = inputs.rustnix.lib.rust.buildTargetOutputs {
    inherit
      cargoToml
      cargoLock
      overlays
      pkgs
      system
      installData
      supportedTargets
      ;
    nixpkgs = inputs.nixpkgs;
    src = ../.;
    workspaceMember = null;
    packageName = "nu-agent";
    archiveAndHash = false;
    nativeBuildInputs = [pkgs.pkg-config pkgs.libgit2 pkgs.gitMinimal pkgs.cacert];
    extraArgs = buildArgs;
  };

  # Archive the combined derivation: .tgz with both binaries plus hashes.
  archivePackages = inputs.rustnix.lib.rust.buildTargetOutputs {
    inherit
      cargoToml
      cargoLock
      overlays
      pkgs
      system
      installData
      supportedTargets
      ;
    nixpkgs = inputs.nixpkgs;
    src = ../.;
    workspaceMember = null;
    packageName = "archive";
    archiveAndHash = true;
    nativeBuildInputs = [pkgs.pkg-config pkgs.libgit2 pkgs.gitMinimal pkgs.cacert];
    extraArgs = buildArgs;
  };

  # Named packages symlink into the combined derivation. They reference the
  # same store path, so Nix does not rebuild any Rust code.
  plugin = pkgs.runCommand "nu-agent-plugin" {} ''
    mkdir -p $out/bin
    ln -s ${combinedPackages.nu-agent}/bin/nu_plugin_agent $out/bin/nu_plugin_agent
  '';
  agent = pkgs.runCommand "nu-agent-cli" {} ''
    mkdir -p $out/bin
    ln -s ${combinedPackages.nu-agent}/bin/agent $out/bin/agent
  '';
in {
  # Export all package outputs. `default` is pinned to the combined binary
  # derivation so `nix build .#default` yields both binaries in $out/bin.
  packages =
    combinedPackages
    // archivePackages
    // {
      inherit plugin agent;
      default = combinedPackages.nu-agent;
    };

  # Export apps
  apps = {
    default = {
      type = "app";
      program = "${combinedPackages.nu-agent}/bin/agent";
    };
  };
}

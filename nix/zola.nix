# Zola-only shell for the docs site
{
  pkgs,
  zola,
}:
  pkgs.mkShellNoCC {
    name = "nu-agent-zola";

    buildInputs = [
      zola
    ];

    shellHook = ''
      echo "nu-agent zola shell"
      echo "Zola: $(zola --version)"
    '';
  }

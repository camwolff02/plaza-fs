{ pkgs, lib, ... }:
{
  languages = {
    rust = { enable = true; channel = "stable"; };
    javascript = { enable = true; package = pkgs.nodejs_22; pnpm.enable = true; };
    nix.enable = true;
  };

  packages = [ pkgs.cargo-tauri pkgs.pkg-config pkgs.uv ]
    ++ lib.optionals pkgs.stdenv.isLinux [
      pkgs.glib pkgs.gtk3 pkgs.webkitgtk_4_1 pkgs.librsvg pkgs.libsoup_3 pkgs.openssl
    ];

  scripts = {
    plaza-setup.exec = "pnpm --dir apps/plaza-ui install --frozen-lockfile";
    plaza-check.exec = "scripts/check && pnpm --dir apps/plaza-ui check && pnpm --dir apps/plaza-ui build";
    plaza-ui.exec = "pnpm --dir apps/plaza-ui tauri dev";
    plaza-package.exec = "pnpm --dir apps/plaza-ui tauri build";
  };

  enterShell = ''
    echo "Plaza devenv ready. Run plaza-setup once, plaza-check to validate, or plaza-ui to develop."
  '';
}

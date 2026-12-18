{ pkgs, lib, ... }:
let
  linuxRuntimeLibraries = [
    pkgs.glib
    pkgs.gtk3
    pkgs.webkitgtk_4_1
    pkgs.librsvg
    pkgs.libsoup_3
    pkgs.openssl
    pkgs.xz
  ];
in
{
  languages = {
    rust.enable = true;
    javascript = { enable = true; package = pkgs.nodejs_22; pnpm.enable = true; };
    nix.enable = true;
  };

  packages = [ pkgs.cargo-tauri pkgs.pkg-config pkgs.uv ]
    ++ lib.optionals pkgs.stdenv.isLinux linuxRuntimeLibraries;

  env.LD_LIBRARY_PATH = lib.optionalString pkgs.stdenv.isLinux (
    lib.makeLibraryPath linuxRuntimeLibraries
  );

  scripts = {
    plaza-setup.exec = "pnpm --dir apps/plaza-ui install --frozen-lockfile";
    plaza-dev.exec = ''\
      set -eu
      pnpm --dir apps/plaza-ui build
      cargo build --locked --features dev-channel --bin plaza-dev
      echo "plaza-dev tool built; publish with scripts/dev-publish.sh --version <v> --frontend apps/plaza-ui/build"
    '';
    plaza-dev-build.exec = ''\
      set -eu
      pnpm --dir apps/plaza-ui build
      if [ "$(uname -s)" = "Darwin" ]; then
        pnpm --dir apps/plaza-ui tauri build --features dev-channel --bundles app
      else
        pnpm --dir apps/plaza-ui tauri build --features dev-channel --bundles deb,rpm
      fi
    '';
    plaza-dev-run.exec = ''\
      set -eu
      pnpm --dir apps/plaza-ui tauri dev --features dev-channel
    '';
    plaza-check.exec = "scripts/check && pnpm --dir apps/plaza-ui check && pnpm --dir apps/plaza-ui build";
    plaza-ui.exec = "pnpm --dir apps/plaza-ui tauri dev";
    plaza-package.exec = ''
      if [ "$(uname -s)" = "Darwin" ]; then
        pnpm --dir apps/plaza-ui tauri build --bundles app,dmg
      else
        pnpm --dir apps/plaza-ui tauri build --bundles deb,rpm
      fi
    '';
  };

  enterShell = ''
    echo "Plaza devenv ready. Run plaza-setup once, plaza-check to validate, or plaza-ui to develop."
  '';
}

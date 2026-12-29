# SPDX-License-Identifier: AGPL-3.0-only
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
    rust = { enable = true; toolchainFile = ./rust-toolchain.toml; };
    javascript = { enable = true; package = pkgs.nodejs_22; npm.enable = true; };
    nix.enable = true;
  };

  packages = [ pkgs.cargo-tauri pkgs.pkg-config pkgs.uv pkgs.actionlint pkgs.curl pkgs.unzip ]
    ++ lib.optionals pkgs.stdenv.isLinux linuxRuntimeLibraries;

  env.LD_LIBRARY_PATH = lib.optionalString pkgs.stdenv.isLinux (
    lib.makeLibraryPath linuxRuntimeLibraries
  );

  scripts = {
    plaza-setup.exec = "scripts/setup";
    plaza-check.exec = "scripts/check \"$@\"";
    plaza-desktop.exec = "npm --prefix apps/plaza-desktop run tauri dev";
  };

  enterShell = ''
    echo "Plaza devenv ready. Run plaza-setup once, then plaza-check (or plaza-check --full)."
  '';
}

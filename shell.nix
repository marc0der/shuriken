# Development shell for Shuriken on NixOS.
# Rust comes from rustup (pinned by rust-toolchain.toml), not from Nix.
{ pkgs ? import <nixpkgs> { } }:

let
  # Loaded at runtime with dlopen by winit, Slint and gilrs, so they must be
  # on LD_LIBRARY_PATH as well as available at link time.
  runtimeLibs = with pkgs; [
    libGL
    libxkbcommon
    wayland
    libx11
    libxcursor
    libxi
    libxrandr
    fontconfig
    freetype
    udev
  ];
in
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [
    pkg-config
  ];

  buildInputs = with pkgs; [
    mpv-unwrapped # libmpv and its headers
  ] ++ runtimeLibs;

  packages = with pkgs; [
    rustup # reads rust-toolchain.toml
    gamescope # nested Gaming Mode tests
    libva-utils # vainfo: check the hardware decoder
  ];

  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
}

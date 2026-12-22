# Development shell for Shuriken on NixOS.
# Rust comes from rustup (pinned by rust-toolchain.toml), not from Nix.
{ pkgs ? import (fetchTarball {
    url = "https://github.com/NixOS/nixpkgs/archive/23bf3288d87fd6d46b0f2ef6e7050b770839f5d6.tar.gz";
    sha256 = "0cggrqwjrvj94v1wdg914z9qcs055ikcm8wygdiv11gxyrvbh59p";
  }) { }
}:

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
    gamescope # nested Gaming Mode tests, and gamescopectl for Layer B screenshots
    libva-utils # vainfo: check the hardware decoder
    xdotool # Layer B key presses
    xrdb # Layer B sets Xft.dpi to each profile's scale
    ffmpeg # Layer B encodes its playable clip with ffmpeg and checks its length with ffprobe; cargo xtask demo-library encodes the demo library with it
    mesa # lavapipe: Layer B's software Vulkan driver
    flatpak-builder # cargo xtask flatpak builds the bundle with it
    flatpak # cargo xtask flatpak packs the bundle with flatpak build-bundle
    appstream # appstreamcli: flatpak-builder composes the metainfo with it, and crashes without it
    flatpak-builder-tools # flatpak-cargo-generator: cargo xtask flatpak-sources writes the crate list
    actionlint # CI's Check job lints the workflows with it (specs/010-versioned-releases.md)
    shellcheck # actionlint checks the workflows' run scripts with it
  ];

  LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath runtimeLibs;
  SHURIKEN_LAVAPIPE_ICD = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.x86_64.json";
}

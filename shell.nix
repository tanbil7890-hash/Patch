# Toolchain + Bevy's Linux build libraries, for building on NixOS hosts
# (the homelab). Used by scripts/remote-build.sh; not needed elsewhere.
{ pkgs ? import <nixpkgs> {} }:
pkgs.mkShell {
  nativeBuildInputs = with pkgs; [ rustc cargo gcc pkg-config ];
  buildInputs = with pkgs; [ alsa-lib udev wayland libxkbcommon vulkan-loader xorg.libX11 xorg.libXcursor xorg.libXi xorg.libXrandr ];
}

# heill -- a welcome screen for Wayland desktops, in Rust, GTK4 and GNU Guile Scheme
#
# SPDX-License-Identifier: MIT

{
  lib,
  rustPlatform,
  pkg-config,
  gtk4,
  gtk4-layer-shell,
  guile,
  wayland,
}:

rustPlatform.buildRustPackage (finalAttrs: {
  pname = "heill";
  version = "0.2.3";

  src = lib.cleanSourceWith {
    src = ./.;
    filter =
      path: type:
      let
        base = baseNameOf (toString path);
      in
      !(builtins.elem (toString path) [ (toString ./target) ])
      && !(builtins.elem base [ "result" "dist" ".direnv" ])
      && lib.cleanSourceFilter path type;
  };

  cargoLock.lockFile = ./Cargo.lock;

  nativeBuildInputs = [ pkg-config ];
  buildInputs = [
    gtk4
    gtk4-layer-shell
    guile
    wayland
  ];

  doCheck = true;

  # The window tests do not map a surface, so they need no compositor; Guile is
  # a link dependency, and the (heill config) test reads the module from this
  # checkout.
  checkPhase = ''
    runHook preCheck

    export HOME=$TMPDIR
    export XDG_RUNTIME_DIR=$TMPDIR
    export GUILE_AUTO_COMPILE=0

    cargo test --locked

    runHook postCheck
  '';

  installPhase = ''
    runHook preInstall

    # cargoBuildHook builds under target/$CARGO_BUILD_TARGET on current
    # nixpkgs, but the target triple is not exported to installPhase.  Find the
    # release binary wherever cargo put it; a plain target/release build
    # matches the same pattern.
    install -Dm755 "$(find target -type f -path '*/release/heill' -print -quit)" $out/bin/heill
    install -d $out/share/guile/site/3.0
    cp -R scheme/heill $out/share/guile/site/3.0/heill
    install -Dm644 README.org $out/share/doc/heill/README.org
    install -Dm644 NEWS.org $out/share/doc/heill/NEWS.org
    install -Dm644 docs/heill-banner.svg $out/share/doc/heill/docs/heill-banner.svg
    install -Dm644 docs/screenshot.png $out/share/doc/heill/docs/screenshot.png
    install -Dm644 docs/demo.gif $out/share/doc/heill/docs/demo.gif
    install -Dm644 docs/index.org $out/share/doc/heill/docs/index.org
    install -Dm644 docs/configuration.org $out/share/doc/heill/docs/configuration.org
    install -Dm644 docs/integration.org $out/share/doc/heill/docs/integration.org
    install -Dm644 LICENSE $out/share/licenses/heill/LICENSE

    runHook postInstall
  '';

  meta = with lib; {
    description = "A welcome screen for Wayland desktops, in Rust, GTK4 and Guile Scheme";
    homepage = "https://github.com/jjba23/heill";
    license = licenses.mit;
    platforms = platforms.linux;
    mainProgram = "heill";
  };
})

{
  description = "Stroka - pure-Rust desktop Cyrillic phonetic transliteration pad";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      supportedSystems = [
        "x86_64-linux"
        "aarch64-linux"
      ];

      runtimeLibsFor =
        pkgs: with pkgs; [
          dbus
          fontconfig
          freetype
          libglvnd
          libxkbcommon
          vulkan-loader
          wayland
          xorg.libX11
          xorg.libXcursor
          xorg.libXi
          xorg.libXrandr
          xorg.libxcb
        ];

      forAllSystems =
        f:
        nixpkgs.lib.genAttrs supportedSystems (
          system:
          f {
            inherit system;
            pkgs = import nixpkgs { inherit system; };
          }
        );
    in
    {
      packages = forAllSystems (
        { pkgs, ... }:
        let
          inherit (pkgs) lib;
          cargoToml = builtins.fromTOML (builtins.readFile ./Cargo.toml);
          runtimeLibs = runtimeLibsFor pkgs;

          src = lib.cleanSourceWith {
            src = lib.cleanSource ./.;
            filter =
              path: type:
              let
                baseName = baseNameOf (toString path);
              in
              !(
                (
                  type == "directory"
                  && (
                    baseName == "target"
                    || baseName == "dist-linux"
                    || baseName == "dist-windows"
                    || baseName == "logs"
                  )
                )
                || lib.hasSuffix ".log" baseName
              );
          };

          stroka = pkgs.rustPlatform.buildRustPackage {
            pname = cargoToml.package.name;
            version = cargoToml.package.version;
            inherit src;

            cargoLock = {
              lockFile = ./Cargo.lock;
            };

            nativeBuildInputs = with pkgs; [
              copyDesktopItems
              patchelf
              pkg-config
            ];

            buildInputs = runtimeLibs;

            # Integration tests in tests/e2e_scenarios.rs require a live display server for OS clipboard.
            cargoTestFlags = [ "--lib" ];

            desktopItems = [
              (pkgs.makeDesktopItem {
                name = "stroka";
                exec = "stroka";
                icon = "stroka";
                desktopName = "Stroka";
                comment = "Pure-Rust Russian phonetic transliteration pad";
                categories = [ "Utility" ];
                startupWMClass = "stroka";
              })
            ];

            postInstall = ''
              install -Dm644 assets/32x32.png "$out/share/icons/hicolor/32x32/apps/stroka.png"
              install -Dm644 assets/128x128.png "$out/share/icons/hicolor/128x128/apps/stroka.png"
              install -Dm644 assets/stroka-logo.svg "$out/share/icons/hicolor/scalable/apps/stroka.svg"
            '';

            # winit / wayland-sys / wgpu load Wayland, X11, xkbcommon, and GPU libs via dlopen at runtime.
            postFixup = ''
              existing_rpath="$(patchelf --print-rpath "$out/bin/stroka")"
              extra_rpath="${lib.makeLibraryPath runtimeLibs}"
              if [ -n "$existing_rpath" ]; then
                patchelf --set-rpath "$existing_rpath:$extra_rpath" "$out/bin/stroka"
              else
                patchelf --set-rpath "$extra_rpath" "$out/bin/stroka"
              fi
            '';

            meta = with lib; {
              description = cargoToml.package.description;
              homepage = "https://github.com/stargate91/Stroka-translit";
              license = licenses.mit;
              mainProgram = "stroka";
              platforms = platforms.linux;
            };
          };
        in
        {
          default = stroka;
          inherit stroka;
        }
      );

      apps = forAllSystems (
        { system, ... }:
        {
          default = {
            type = "app";
            program = "${self.packages.${system}.default}/bin/stroka";
          };
        }
      );

      devShells = forAllSystems (
        { pkgs, ... }:
        let
          inherit (pkgs) lib;
          runtimeLibs = runtimeLibsFor pkgs;
        in
        {
          default = pkgs.mkShell {
            packages =
              with pkgs;
              [
                cargo
                clippy
                patchelf
                pkg-config
                rust-analyzer
                rustc
                rustfmt
                xvfb-run
              ]
              ++ runtimeLibs;

            RUST_SRC_PATH = "${pkgs.rustPlatform.rustLibSrc}";

            shellHook = ''
              export LD_LIBRARY_PATH="${lib.makeLibraryPath runtimeLibs}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
            '';
          };
        }
      );
    };
}


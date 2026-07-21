{
  description = "Relm4 file picker using gtk::FileDialog (xdg-desktop-portal)";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs =
    { self, nixpkgs }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
      ];
      forAllSystems = nixpkgs.lib.genAttrs systems;

      # GLib looks for compiled schemas under each of these directories.
      # (Not plain $out/share — that is not enough for GSETTINGS.)
      schemaPath =
        pkgs:
        let
          # Each package installs to share/gsettings-schemas/<name>/
          dirs =
            pkgs.lib.concatMap
              (pkg: [
                "${pkg}/share/gsettings-schemas/${pkg.name}"
              ])
              [
                pkgs.gtk4
                pkgs.gsettings-desktop-schemas
              ];
        in
        pkgs.lib.concatStringsSep ":" dirs;

      dataDirs =
        pkgs:
        pkgs.lib.concatStringsSep ":" [
          "${pkgs.gsettings-desktop-schemas}/share"
          "${pkgs.gtk4}/share"
          "${pkgs.adwaita-icon-theme}/share"
          "${pkgs.hicolor-icon-theme}/share"
        ];
    in
    {
      packages = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
        in
        {
          default = self.packages.${system}.relm4-file-picker;
          relm4-file-picker = pkgs.rustPlatform.buildRustPackage {
            pname = "relm4-file-picker";
            version = "0.1.0";
            src = ./.;

            cargoLock.lockFile = ./Cargo.lock;

            nativeBuildInputs = with pkgs; [
              pkg-config
              wrapGAppsHook4
            ];

            buildInputs = with pkgs; [
              gtk4
              gsettings-desktop-schemas
              adwaita-icon-theme
              hicolor-icon-theme
            ];

            # Bake paths into the binary via build.rs for unwrapped runs too.
            GSETTINGS_SCHEMAS_PATH = schemaPath pkgs;
            XDG_DATA_DIRS = dataDirs pkgs;

            meta = with pkgs.lib; {
              description = "Relm4 file picker via gtk::FileDialog / xdg-desktop-portal";
              license = licenses.mit;
              mainProgram = "relm4-file-picker";
              platforms = platforms.linux;
            };
          };
        }
      );

      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.relm4-file-picker}/bin/relm4-file-picker";
        };
      });

      devShells = forAllSystems (
        system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          gsettingsSchemasPath = schemaPath pkgs;
          xdgDataDirs = dataDirs pkgs;
        in
        {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rustc
              cargo
              rustfmt
              clippy
              rust-analyzer
              pkg-config
            ];

            nativeBuildInputs = with pkgs; [ wrapGAppsHook4 ];
            buildInputs = with pkgs; [
              gtk4
              gsettings-desktop-schemas
              adwaita-icon-theme
              hicolor-icon-theme
            ];

            # mkShell `env` is exported into the shell (works with nushell/direnv).
            env = {
              RUST_BACKTRACE = "1";
              # build-time collector name used by wrapGApps / build.rs
              GSETTINGS_SCHEMAS_PATH = gsettingsSchemasPath;
              # what GLib actually reads at runtime (see wrap-gapps-hook.sh)
              XDG_DATA_DIRS = "${gsettingsSchemasPath}:${xdgDataDirs}";
            };

            # build.rs reads these while compiling; shellHook keeps runtime cargo run happy.
            shellHook = ''
              # wrapGAppsHook collects schema *data dirs* in GSETTINGS_SCHEMAS_PATH
              # at build time, then prefixes them onto XDG_DATA_DIRS for wrapped
              # binaries. For bare `cargo run` we must set XDG_DATA_DIRS ourselves.
              export GSETTINGS_SCHEMAS_PATH="${gsettingsSchemasPath}"
              export XDG_DATA_DIRS="${gsettingsSchemasPath}:${xdgDataDirs}''${XDG_DATA_DIRS:+:$XDG_DATA_DIRS}"
              echo "relm4-file-picker dev shell"
              echo "  cargo run   # needs XDG_DATA_DIRS schema data dirs (not static glibc)"
              echo "  schema data dirs are on XDG_DATA_DIRS (required for GLib on Nix)"
            '';
          };
        }
      );

      formatter = forAllSystems (system: nixpkgs.legacyPackages.${system}.nixfmt-rfc-style);
    };
}

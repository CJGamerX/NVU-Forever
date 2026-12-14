{
  # NVForever for Nix and NixOS (#6629): `nix run github:LootJunkieAzza/NVForever` starts the
  # launcher, `nix run .#nvforever -- --data ~/FalloutNV` the game, and `nix develop` opens a
  # shell with the pinned Rust (rust-toolchain.toml, #7907) and the Linux libraries the
  # engine links and loads. The package is laid out as the Linux release archive is
  # (.github/workflows/build.yml, "Package"): the four programs beside `schemas/` and `lang/`,
  # which they find beside themselves, and nvforever.sh, which passes the schema folders.
  # No game data is in it: the game folder is given at run time (--data, or the launcher).
  description = "NVForever: an open-source reimplementation of the Fallout: New Vegas engine";

  inputs = {
    # A channel tarball and a git URL rather than `github:` inputs, which resolve through
    # GitHub's API (and its rate limit); flake.lock pins both.
    nixpkgs.url = "https://channels.nixos.org/nixos-unstable/nixexprs.tar.xz";
    rust-overlay = {
      url = "git+https://github.com/oxalica/rust-overlay?shallow=1";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, rust-overlay }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forSystems = f: nixpkgs.lib.genAttrs systems (system: f (import nixpkgs {
        inherit system;
        overlays = [ rust-overlay.overlays.default ];
      }));

      version = (builtins.fromTOML (builtins.readFile ./engine/Cargo.toml)).workspace.package.version;

      # The one Rust version the project builds with.
      toolchainFor = pkgs: pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;

      # Linked at build time: ALSA, udev and xkbcommon (as .github/scripts/linux-libs.sh
      # installs on CI), Wayland, and OpenSSL for the launcher's and the reports' HTTPS.
      buildLibs = pkgs: with pkgs; [ alsa-lib udev wayland libxkbcommon openssl ];
      # Opened at run time by winit and wgpu (and the launcher's eframe window): the Vulkan
      # loader, X11 and Wayland, xkbcommon, and GL for the launcher.
      runtimeLibs = pkgs: with pkgs; [
        vulkan-loader
        libGL
        wayland
        libxkbcommon
        alsa-lib
        udev
        xorg.libX11
        xorg.libXcursor
        xorg.libXi
        xorg.libXrandr
      ];

      # The checkout without build output (the crates include files from docs/ and schemas/
      # at build time, so the rest stays in).
      srcFor = pkgs: pkgs.lib.cleanSourceWith {
        src = pkgs.lib.cleanSource ./.;
        filter = path: type:
          let rel = pkgs.lib.removePrefix (toString ./. + "/") (toString path);
          in !(rel == "target" || rel == "engine/target" || rel == "flake.nix" || rel == "flake.lock");
      };

      packageFor = pkgs:
        let
          toolchain = toolchainFor pkgs;
          rustPlatform = pkgs.makeRustPlatform { cargo = toolchain; rustc = toolchain; };
          src = srcFor pkgs;
          common = {
            inherit version src;
            nativeBuildInputs = with pkgs; [ pkg-config ];
            buildInputs = buildLibs pkgs;
            # The workspaces' tests need the source tree and, in part, game data; CI runs them.
            doCheck = false;
          };
          # fnvtool and the launcher (the root workspace).
          tools = rustPlatform.buildRustPackage (common // {
            pname = "nvforever-tools";
            cargoLock.lockFile = ./Cargo.lock;
            cargoBuildFlags = [ "-p" "fnvtool" "-p" "nvf-launcher" ];
          });
          # The game and the viewer (the engine workspace, which reads ../crates).
          engine = rustPlatform.buildRustPackage (common // {
            pname = "nvforever-engine";
            cargoLock.lockFile = ./engine/Cargo.lock;
            cargoRoot = "engine";
            buildAndTestSubdir = "engine";
            cargoBuildFlags = [ "-p" "nvforever" "-p" "nvf-viewer" ];
          });
          libPath = pkgs.lib.makeLibraryPath (runtimeLibs pkgs);
        in
        pkgs.stdenvNoCC.mkDerivation {
          pname = "nvforever";
          inherit version src;
          nativeBuildInputs = [ pkgs.makeWrapper ];
          dontBuild = true;
          installPhase = ''
            runHook preInstall
            dir=$out/libexec/nvforever
            mkdir -p $dir $out/bin
            cp ${tools}/bin/fnvtool ${tools}/bin/nvforever-launcher $dir/
            cp ${engine}/bin/nvforever ${engine}/bin/nvf-viewer $dir/
            cp -r schemas lang $dir/
            cp README.md LICENSE LEGAL.md $dir/
            install -m755 tools/release/nvforever.sh tools/release/nvf-viewer.sh $dir/
            # The launcher starts nvforever beside it, which inherits the library path.
            makeWrapper $dir/nvforever-launcher $out/bin/nvforever-launcher --prefix LD_LIBRARY_PATH : ${libPath}
            makeWrapper $dir/nvforever.sh $out/bin/nvforever --prefix LD_LIBRARY_PATH : ${libPath}
            makeWrapper $dir/nvf-viewer.sh $out/bin/nvf-viewer --prefix LD_LIBRARY_PATH : ${libPath}
            makeWrapper $dir/fnvtool $out/bin/fnvtool
            runHook postInstall
          '';
          meta = {
            description = "Open-source reimplementation of the Fallout: New Vegas engine (needs the game's own data)";
            homepage = "https://github.com/LootJunkieAzza/NVForever";
            license = pkgs.lib.licenses.gpl3Plus;
            mainProgram = "nvforever-launcher";
            platforms = systems;
          };
        };
    in
    {
      packages = forSystems (pkgs: rec {
        nvforever = packageFor pkgs;
        default = nvforever;
      });

      apps = forSystems (pkgs:
        let
          pkg = self.packages.${pkgs.stdenv.hostPlatform.system}.nvforever;
          app = name: { type = "app"; program = "${pkg}/bin/${name}"; };
        in
        {
          default = app "nvforever-launcher";
          launcher = app "nvforever-launcher";
          nvforever = app "nvforever";
          nvf-viewer = app "nvf-viewer";
          fnvtool = app "fnvtool";
        });

      devShells = forSystems (pkgs: {
        default = pkgs.mkShell {
          packages = [ (toolchainFor pkgs) pkgs.pkg-config pkgs.python3 ] ++ buildLibs pkgs;
          LD_LIBRARY_PATH = pkgs.lib.makeLibraryPath (runtimeLibs pkgs);
        };
      });
    };
}

{
  description = "nfetch - fastfetch-like system info with a spinning 3D STL logo";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
  };

  outputs = { self, nixpkgs, flake-utils }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs { inherit system; };
      in
      {
        packages.default = pkgs.rustPlatform.buildRustPackage {
          pname = "nfetch";
          version = "0.1.0";

          src = ./.;

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          nativeBuildInputs = [ pkgs.makeWrapper ];

          postInstall = ''
            wrapProgram $out/bin/nfetch \
              --prefix PATH : ${pkgs.lib.makeBinPath [ pkgs.fastfetch ]}
          '';

          meta = with pkgs.lib; {
            description = "Fastfetch-like system info with a spinning 3D STL logo in the terminal";
            mainProgram = "nfetch";
            platforms = platforms.linux;
          };
        };

        apps.default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/nfetch";
        };

        devShells.default = pkgs.mkShell {
          packages = with pkgs; [
            cargo
            rustc
            rustfmt
            clippy
            fastfetch
          ];
        };
      });
}

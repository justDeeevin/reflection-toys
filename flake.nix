{
  inputs.tack-resolve = {
    url = "github:manic-systems/tack?dir=.tack/default.nix";
    flake = false;
  };

  outputs =
    { tack-resolve, ... }:
    let
      inputs = import tack-resolve { resolverDir = ./.tack; };
      inherit (inputs) nixpkgs rust-overlay;

      system = "x86_64-linux";
      pkgs = import nixpkgs {
        inherit system;
        overlays = [ (import rust-overlay) ];
      };
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        buildInputs = [
          (pkgs.rust-bin.selectLatestNightlyWith (
            toolchain:
            (toolchain.default.override {
              extensions = [
                "miri"
                "rust-src"
              ];
            })
          ))
        ];
      };
    };
}

{
    # The calendar app: service, CLI, app window; its home-manager module (with
    # or without the shell's); the keymap probe in qs.
    # The docs site's page of this app (spectra-org.github.io, 147).
    flake.lib.docs.fragments.calendar = ../../docs;
    flake.homeManagerModules = rec {
        default = {imports = [../home];};
        spectra-calendar = default;
    };
    perSystem = {
        config,
        inputs',
        lib,
        pkgs,
        ...
    }: let
        kit = inputs'.kit.packages.spectra-qml-kit;
        tree = pkgs.callPackage ../linked.nix {spectra-qml-kit = kit;} (lib.fileset.toSource {
            root = ../..;
            fileset = lib.fileset.unions [../../shell ../../tools/calendar-keys-test ../../links.txt];
        });
    in {
        packages.spectra-calendar = pkgs.callPackage ../package.nix {
            inherit (config.packages) spectra-workspace;
            spectra-qml-kit = kit;
        };
        checks.calendar-keys-test =
            pkgs.runCommand "calendar-keys-test" {
                nativeBuildInputs = with pkgs; [bash coreutils gnugrep gnused quickshell];
                LANG = "C.UTF-8";
                FONTCONFIG_FILE = pkgs.makeFontsConf {fontDirectories = [];};
            } ''
                export HOME=$TMPDIR
                bash ${tree}/tools/calendar-keys-test/run.sh
                touch $out
            '';
    };
}

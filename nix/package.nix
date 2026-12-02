# spectra-calendar: the calendar service, its CLI and the calendar window.
{
    lib,
    stdenvNoCC,
    makeWrapper,
    makeDesktopItem,
    copyDesktopItems,
    quickshell,
    xdg-utils,
    callPackage,
    spectra-workspace ? callPackage ./workspace.nix {},
    spectra-qml-kit ? callPackage ((import ./sources.nix).kit + "/qml/nix/package.nix") {},
}:
stdenvNoCC.mkDerivation {
    pname = "spectra-calendar";
    version = (lib.importTOML ../crates/calendar-service/Cargo.toml).package.version;

    src = lib.fileset.toSource {
        root = ./..;
        fileset = lib.fileset.unions [
            # Without the home-manager module: no build reads it.
            (lib.fileset.difference ./.. ./home)
        ];
    };

    nativeBuildInputs = [makeWrapper copyDesktopItems];
    dontWrapQtApps = true;

    desktopItems = [
        (makeDesktopItem {
            name = "spectra-calendar";
            desktopName = "Spectra Calendar";
            genericName = "Calendar";
            comment = "Your CalDAV / Nextcloud calendars";
            exec = "spectra-calendar app";
            icon = "spectra-calendar";
            categories = ["Office" "Calendar"];
            startupWMClass = "spectra-calendar"; # the app's app id
        })
    ];

    dontConfigure = true;
    dontBuild = true;
    installPhase = ''
        runHook preInstall
        install -Dm755 ${spectra-workspace}/bin/spectra-calendar $out/bin/spectra-calendar
        mkdir -p $out/share/spectra-calendar
        # The app and the kit it links to (core, blocks, motion, Look, …, fonts) as files.
        ${spectra-qml-kit.linkIn} shell
        cp -rL shell $out/share/spectra-calendar/shell
        chmod -R u+w $out/share/spectra-calendar/shell
        install -Dm644 nix/spectra-calendar.svg $out/share/icons/hicolor/scalable/apps/spectra-calendar.svg
        wrapProgram $out/bin/spectra-calendar \
          --set-default SPECTRA_QS ${quickshell}/bin/qs \
          --set-default SPECTRA_CALENDAR $out/bin/spectra-calendar \
          --set-default SPECTRA_CALENDAR_SHELL_DIR $out/share/spectra-calendar/shell \
          --prefix PATH : ${lib.makeBinPath [xdg-utils]}
        runHook postInstall
    '';

    passthru = {inherit spectra-workspace;};

    meta = {
        description = "Spectra Calendar: CalDAV calendars, a calendar window and the service for the Spectra shell";
        license = lib.licenses.gpl3Only;
        mainProgram = "spectra-calendar";
    };
}

# programs.spectra.calendar: the calendar app, with or without the shell.
import ((import ../sources.nix).kit + "/nix/modules/lib/app.nix") {
    name = "calendar";
    file = "calendar.toml";
    package = ../package.nix;
    options = ../options/generated/calendar.nix;
    what = ''
        the calendar app: spectra-calendar (service and CLI); its window
        opens on Add account until one is added in the app'';
    unit = cfg: {
        description = "Spectra calendar service (CalDAV sync)";
        exec = "${cfg.package}/bin/spectra-calendar serve";
    };
}

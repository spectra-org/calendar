# Changelog
## 0.4.1 - 2026-12-06

### Changes
- calendar: the agenda's end fades in the dock too (WA2): lists fade into the card's base, never into a transparent card; a top fade once scrolled (b57cace)
- calendar: the widget's agenda rows are v0.3.3's pills again (AR1, shell 162): CalendarPillRow, "N earlier", no now line; the WA2 end stays; the window's agenda unchanged (c5cbb9d)

## 0.4.0 - 2026-12-05

### Breaking
- calendar!: the Year view is dropped (161); view = "year" still opens Week (4b47633)

### Changes
- calendar: layout helpers for the views (days that fit, free time, month rows), with a qs probe and a flake check (d4c237b)
- calendar: the redesign (161): widget CW1 header, WW2 week, WM1 month, WA2 agenda end; window CA1 cards, AM1 month, AA1 agenda, AD1 day; tinted blocks, flat rows (85cdb3d)

## 0.3.3 - 2026-12-03

### Changes
- ci: a pushed v<x.y.z> tag becomes a GitHub Release with its changelog section (shell 152) (c04016b)

## 0.3.2 - 2026-12-02

### Changes
- First public release, split out of the Spectra monorepo (144, 145).

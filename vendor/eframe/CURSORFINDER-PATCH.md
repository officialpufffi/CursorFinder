# CursorFinder eframe patch

This is eframe 0.31.1 from upstream commit `1669e52a7ccfc3489c1b0999b9ed48894a0b3887`, modified locally for CursorFinder. Original licenses and source notices are preserved.

`src/native/run.rs` processes hidden window redraws directly, throttles their repaint requests to 100 ms, and waits instead of polling when idle. This prevents a hidden Windows tray window from spinning a full CPU core while awaiting a redraw event Windows will not deliver. The immediate viewport callback runs with the native event-loop context set.

Related upstream reports: https://github.com/emilk/egui/issues/5229 and https://github.com/emilk/egui/issues/7776. This is a local compatibility backport, not an unmodified upstream release. Remove it when migrating to an upstream version with the corresponding fixes.

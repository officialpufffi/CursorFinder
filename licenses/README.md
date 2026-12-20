# License inventory

`scripts/generate-licenses.ps1` generates the HTML overview and manifest from the locked dependency graph for the selected Windows target. It does not compile the application. The build script fetches the locked packages and regenerates the overview before compiling.

Notices are collected from packaged license, copyright and NOTICE files. Bundled font notices are included. Packages that omit their license files use the checked-in copies listed in `overrides.json`; their upstream commits are checked against Cargo's package provenance metadata. Do not silently substitute license texts when updating a dependency: review and update these entries first.

The inventory includes build dependencies as well as runtime dependencies. It preserves the declared upstream license expressions and available notices, rather than relicensing dependencies as GPL.

The HTML is embedded in the EXE. The installer additionally installs the project license and HTML overview. Source archives include the generator, manifest and upstream notice copies.

The overview also acknowledges Inno Setup separately as the installer builder. Its license is preserved from the installed Inno Setup 7.1.1 package in `upstream/inno-setup-7.1.1/LICENSE.txt`; this component is not part of the portable executable.

The checked-in eframe 0.31.1 source in `vendor/eframe` includes a local event-loop fix for hidden Windows tray windows. Its original licenses are retained. The changes and upstream references are documented in `vendor/eframe/CURSORFINDER-PATCH.md`.

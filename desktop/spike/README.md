# Desktop compatibility target

`desktop/app` is the only production desktop implementation. This directory is
kept as a compatibility boundary for older CI and downstream scripts that still
invoke the historical `omniform-spike` CMake target. Its CMake target compiles
the production sources from `../app`; it contains no duplicate controller or QML
implementation and must not receive new product features.

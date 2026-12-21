# OMNIFORM desktop shell

`desktop/app/` is the production Qt 6 shell. It owns the application entry
point, the QML workspace layout, the desktop-facing navigation contracts, and
the production `JobController` implementation. The existing `desktop/spike/`
directory remains a separately buildable compatibility target for callers that
still configure its `CMakeLists.txt` directly.

The production shell exposes these stable views:

- Dashboard: current job/provider state and workspace actions.
- Editor: interactive image crop/redaction session controls with undo/redo,
  media timeline scrubbing/waveform preview, and metadata editing.
- Preview: multi-page document/PDF navigation with annotation and redaction
  confirmation hooks.
- Workflows: versioned DAG editor surface with node insertion and validation.
- Plugins: permission-aware install/remove manager surface.
- Settings: privacy, tray, theme, provider, and DPI/display hooks.

The provider-independent editor crate supplies the durable contracts behind
these surfaces: validated image rectangles, media clips and normalized
waveforms, multi-page preview pages, editable metadata entries, and cycle-safe
workflow DAGs. QML owns only session presentation and delegates execution to
the existing core/provider boundary.

Configure from this directory with CMake and run `ctest`. The QML smoke test
loads the production resource bundle offscreen, the controller test exercises
the C++ contract, and `omniform-desktop-qml-contract` checks that all required
workspace surfaces and core invokables remain present.

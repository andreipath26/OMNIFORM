# OMNIFORM desktop shell

`desktop/app/` is the production Qt 6 shell. It owns the application entry
point, the QML workspace layout, and the desktop-facing navigation contracts.
The existing `desktop/spike/` directory remains a compatibility build for
callers that configure its `CMakeLists.txt` directly; its `JobController` is
shared by the production target until the core IPC boundary is replaced.

The production shell exposes these stable views:

- Dashboard: current job/provider state and workspace actions.
- History: persistent job-store summary and clear action.
- Queue: progress, retry, and cancellation controls.
- Workflows: versioned workflow-DAG contract surface.
- Plugins: core-owned plugin lifecycle summary.
- Schedules: persistent schedule/folder-watch summary.
- Settings: provider check and privacy/auto-rename controls.

Configure from this directory with CMake and run `ctest`. The QML smoke test
loads the production resource bundle offscreen, the controller test exercises
the C++ contract, and `omniform-desktop-qml-contract` checks that all required
workspace surfaces and core invokables remain present.

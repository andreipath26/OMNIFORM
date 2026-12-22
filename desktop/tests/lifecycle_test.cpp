#include <QApplication>
#include <QMenu>
#include <QSystemTrayIcon>
#include <QWindow>
#include <iostream>

#include "DesktopLifecycle.h"
#include "JobController.h"

static int fail(const char *message) {
    std::cerr << "DesktopLifecycle test failed: " << message << std::endl;
    return 1;
}

int main(int argc, char **argv) {
    QApplication app(argc, argv);
    if (argc != 2) {
        return fail("expected core executable path");
    }

    JobController jobs(QString::fromLocal8Bit(argv[1]));
    QWindow window;
    DesktopLifecycle lifecycle(&jobs, &window);
    auto *tray = lifecycle.findChild<QSystemTrayIcon *>();
    if (!tray || !tray->contextMenu()) {
        return fail("tray icon and context menu must be created");
    }
    const QList<QAction *> actions = tray->contextMenu()->actions();
    if (actions.size() < 3 || actions.at(0)->text() != QLatin1String("Open OMNIFORM")
        || actions.at(2)->text() != QLatin1String("Quit OMNIFORM")) {
        return fail("tray menu must expose open and quit actions");
    }

    jobs.setTrayEnabled(false);
    if (lifecycle.shouldHideOnClose()) {
        return fail("disabled tray must not intercept window close");
    }
    jobs.setTrayEnabled(true);
    if (QSystemTrayIcon::isSystemTrayAvailable() && !lifecycle.shouldHideOnClose()) {
        return fail("enabled tray must intercept close when a tray is available");
    }
    if (!QSystemTrayIcon::isSystemTrayAvailable() && tray->isVisible()) {
        return fail("tray must remain hidden when the desktop has no tray host");
    }
    lifecycle.hideWindow();
    if (window.isVisible()) {
        return fail("hideWindow did not hide the window");
    }
    lifecycle.restoreWindow();
    if (!window.isVisible()) {
        return fail("restoreWindow did not show the window");
    }
    return 0;
}

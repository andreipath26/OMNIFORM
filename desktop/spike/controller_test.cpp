#include <QCoreApplication>
#include <QDir>
#include <iostream>
#include "JobController.h"

static int fail(const char *msg) {
    std::cerr << "JobController test failed: " << msg << std::endl;
    return 1;
}

int main(int argc, char **argv) {
    QCoreApplication app(argc, argv);
    if (argc != 2) {
        return fail("expected core executable path");
    }

    JobController ctrl(QString::fromLocal8Bit(argv[1]));
    if (!ctrl.operationSupported(QStringLiteral("Convert"))) {
        return fail("Convert must be supported");
    }
    if (ctrl.operationSupported(QStringLiteral("NonExistentOp"))) {
        return fail("NonExistentOp must not be supported");
    }
    if (!ctrl.autoRename()) {
        return fail("autoRename must default to true");
    }
    ctrl.setAutoRename(false);
    if (ctrl.autoRename()) {
        return fail("setAutoRename(false) did not update property");
    }

    ctrl.runOperation(QStringLiteral("NonExistentOp"), {QStringLiteral("sample.txt")});
    if (ctrl.state() != QLatin1String("unavailable")) {
        return fail("unsupported op must transition to unavailable state");
    }

    ctrl.refreshProviders();
    if (ctrl.doctorSummary().isEmpty()) {
        return fail("refreshProviders should populate doctorSummary");
    }

    (void)ctrl.persistentJobsSummary();
    (void)ctrl.pluginsSummary();
    (void)ctrl.schedulesSummary();

    ctrl.cancelJob();
    return 0;
}

#include <QCoreApplication>
#include <QElapsedTimer>
#include <QEventLoop>
#include <QThread>

#include <cstdio>
#include <iostream>

#include "JobController.h"

namespace {

int fakeCore(int argc, char **argv) {
    if (argc >= 2 && QString::fromLocal8Bit(argv[1]) == QLatin1String("inspect")) {
        QThread::msleep(150);
        std::puts("kind: fixture");
        return 0;
    }
    return 2;
}

int fail(const char *message) {
    std::cerr << "JobController process safety test failed: " << message << std::endl;
    return 1;
}

bool waitForState(JobController &controller, const QString &state, int timeoutMs) {
    QElapsedTimer timer;
    timer.start();
    while (controller.state() != state && timer.elapsed() < timeoutMs) {
        QCoreApplication::processEvents(QEventLoop::AllEvents, 20);
    }
    return controller.state() == state;
}

} // namespace

int main(int argc, char **argv) {
    if (argc >= 2 && QString::fromLocal8Bit(argv[1]) == QLatin1String("inspect")) {
        return fakeCore(argc, argv);
    }

    QCoreApplication app(argc, argv);
    JobController controller(QString::fromLocal8Bit(argv[0]));

    controller.runOperation(QStringLiteral("Metadata"), {QStringLiteral("first.bin")});
    controller.cancelJob();
    if (controller.state() != QLatin1String("cancelled")) {
        return fail("cancelJob must immediately set cancelled state");
    }
    if (!waitForState(controller, QStringLiteral("cancelled"), 500)) {
        return fail("a cancelled process must not change the controller state");
    }

    controller.runOperation(QStringLiteral("Metadata"), {QStringLiteral("second.bin")});
    if (!waitForState(controller, QStringLiteral("succeeded"), 2000)) {
        return fail("the replacement process must complete successfully");
    }
    if (controller.output() != QLatin1String("kind: fixture")) {
        return fail("the replacement process output must be retained");
    }
    return 0;
}

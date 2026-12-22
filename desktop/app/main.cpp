#include <QApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QProcess>
#include <QStandardPaths>
#include <QUrl>

#include "DesktopLifecycle.h"
#include "JobController.h"

int main(int argc, char **argv)
{
    QApplication app(argc, argv);
    QApplication::setQuitOnLastWindowClosed(false);
    QString coreExecutable;
    if (argc >= 2) {
        coreExecutable = QString::fromLocal8Bit(argv[1]);
    } else {
        coreExecutable = QStandardPaths::findExecutable(QStringLiteral("omniform"));
        if (coreExecutable.isEmpty())
            coreExecutable = QCoreApplication::applicationDirPath() + QStringLiteral("/omniform");
        if (coreExecutable.isEmpty())
            coreExecutable = QStringLiteral("/usr/bin/omniform");
    }
    QProcess versionProbe;
    versionProbe.start(coreExecutable, {QStringLiteral("--version")});
    if (!versionProbe.waitForStarted(5000) || !versionProbe.waitForFinished(5000)
        || versionProbe.exitStatus() != QProcess::NormalExit || versionProbe.exitCode() != 0)
        return 3;

    const QString coreVersion = QString::fromUtf8(versionProbe.readAllStandardOutput()).trimmed();
    if (!coreVersion.startsWith(QStringLiteral("OMNIFORM ")))
        return 4;

    QQmlApplicationEngine engine;
    JobController jobs(coreExecutable);
    DesktopLifecycle lifecycle(&jobs, nullptr);
    engine.rootContext()->setContextProperty(QStringLiteral("coreVersion"), coreVersion);
    engine.rootContext()->setContextProperty(QStringLiteral("jobController"), &jobs);
    engine.rootContext()->setContextProperty(QStringLiteral("applicationLifecycle"), &lifecycle);
    engine.load(QUrl(QStringLiteral("qrc:/omniform/Main.qml")));
    if (engine.rootObjects().isEmpty())
        return 5;

    auto *window = qobject_cast<QWindow *>(engine.rootObjects().constFirst());
    if (!window)
        return 6;
    lifecycle.setWindow(window);

    if (qEnvironmentVariableIsSet("OMNIFORM_SMOKE"))
        return 0;
    return app.exec();
}

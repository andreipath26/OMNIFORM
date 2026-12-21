#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QProcess>
#include "JobController.h"

int main(int argc, char **argv) {
    QGuiApplication app(argc, argv);
    if (argc != 2) return 2;
    QProcess process;
    process.start(QString::fromLocal8Bit(argv[1]), {"--version"});
    if (!process.waitForStarted(5000) || !process.waitForFinished(5000)
        || process.exitStatus() != QProcess::NormalExit || process.exitCode() != 0) return 3;
    QString version = QString::fromUtf8(process.readAllStandardOutput()).trimmed();
    if (!version.startsWith("OMNIFORM ")) return 4;
    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("coreVersion", version);
    JobController jobs(QString::fromLocal8Bit(argv[1]));
    engine.rootContext()->setContextProperty("jobController", &jobs);
    engine.load(QUrl("qrc:/Main.qml"));
    if (engine.rootObjects().isEmpty()) return 5;
    if (qEnvironmentVariableIsSet("OMNIFORM_SMOKE")) return 0;
    return app.exec();
}

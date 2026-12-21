#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QProcess>
#include <QUrl>

#include "../spike/JobController.h"

int main(int argc, char **argv)
{
    QGuiApplication app(argc, argv);
    if (argc != 2)
        return 2;

    const QString coreExecutable = QString::fromLocal8Bit(argv[1]);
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
    engine.rootContext()->setContextProperty(QStringLiteral("coreVersion"), coreVersion);
    engine.rootContext()->setContextProperty(QStringLiteral("jobController"), &jobs);
    engine.load(QUrl(QStringLiteral("qrc:/omniform/Main.qml")));
    if (engine.rootObjects().isEmpty())
        return 5;

    if (qEnvironmentVariableIsSet("OMNIFORM_SMOKE"))
        return 0;
    return app.exec();
}

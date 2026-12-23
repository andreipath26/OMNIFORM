#include <QCoreApplication>
#include <QDir>
#include <QFile>
#include <QTemporaryDir>
#include <QImage>
#include <QSettings>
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

    QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
    settings.clear();
    settings.sync();
    JobController ctrl(QString::fromLocal8Bit(argv[1]));
    if (!ctrl.operationSupported(QStringLiteral("Convert"))) {
        return fail("Convert must be supported");
    }
    if (ctrl.operationSupported(QStringLiteral("NonExistentOp"))) {
        return fail("NonExistentOp must not be supported");
    }
    if (!ctrl.operationSupported(QStringLiteral("Trim"))
        || !ctrl.operationSupported(QStringLiteral("ImageRedact"))
        || !ctrl.operationSupported(QStringLiteral("Normalize"))) {
        return fail("media editor operations must be wired");
    }
    if (!ctrl.autoRename()) {
        return fail("autoRename must default to true");
    }
    ctrl.setAutoRename(false);
    if (ctrl.autoRename()) {
        return fail("setAutoRename(false) did not update property");
    }
    ctrl.setPrivacyMode(false);
    if (ctrl.privacyMode()) {
        return fail("setPrivacyMode(false) did not update property");
    }
    ctrl.setTrayEnabled(false);
    if (ctrl.trayEnabled()) {
        return fail("setTrayEnabled(false) did not update property");
    }
    ctrl.setDarkTheme(true);
    if (!ctrl.darkTheme()) {
        return fail("setDarkTheme(true) did not update property");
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

    QTemporaryDir temp;
    if (!temp.isValid()) {
        return fail("temporary test directory unavailable");
    }
    const QString input = temp.filePath(QStringLiteral("source.bin"));
    QFile source(input);
    if (!source.open(QIODevice::WriteOnly)) {
        return fail("failed to create metadata source");
    }
    source.write("source");
    source.close();
    const QString image = temp.filePath(QStringLiteral("preview.png"));
    QImage previewImage(32, 24, QImage::Format_ARGB32);
    previewImage.fill(Qt::blue);
    if (!previewImage.save(image)) {
        return fail("failed to create preview image");
    }
    if (ctrl.previewPageCount(image) != 1
        || !ctrl.previewSource(image, 1).startsWith(QStringLiteral("file:"))) {
        return fail("image preview must return a real local image source");
    }
    const QString metadataResult = ctrl.saveMetadata(input, QStringLiteral("Title"),
                                                     QStringLiteral("Author"), QStringLiteral("Body"));
    if (metadataResult.isEmpty()) {
        return fail("metadata operation must return a result");
    }
    if (!ctrl.validateWorkflow({QStringLiteral("Input"), QStringLiteral("Output")})
             .startsWith(QStringLiteral("workflow valid"))) {
        return fail("valid workflow was rejected");
    }
    const QString workflow = temp.filePath(QStringLiteral("workflow.json"));
    if (!ctrl.saveWorkflow(workflow, {QStringLiteral("Input"), QStringLiteral("Output")})
             .startsWith(QStringLiteral("workflow saved:"))
        || !QFile::exists(workflow)) {
        return fail("workflow save must create a JSON file");
    }
    if (!ctrl.validateWorkflow({QStringLiteral("Input"), QStringLiteral("Input")})
             .startsWith(QStringLiteral("workflow invalid:"))) {
        return fail("duplicate workflow nodes must be rejected");
    }

    ctrl.cancelJob();
    return 0;
}


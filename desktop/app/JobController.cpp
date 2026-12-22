#include "JobController.h"

#include <QUrl>
#include <QFile>
#include <QDir>
#include <QFileInfo>
#include <QHash>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSaveFile>
#include <QSet>
#include <QSettings>
#include <QRegularExpression>
#include <QStandardPaths>
#include <utility>

namespace {

QString localPreviewPath(const QString &urlOrPath) {
    const QUrl url(urlOrPath);
    return url.isLocalFile() ? url.toLocalFile() : urlOrPath;
}

QString extensionFor(const QString &path) {
    return QFileInfo(path).suffix().toLower();
}

QString imageMagickExecutable() {
    const QString magick = QStandardPaths::findExecutable(QStringLiteral("magick"));
    return magick.isEmpty() ? QStandardPaths::findExecutable(QStringLiteral("convert")) : magick;
}

bool runPreviewTool(const QString &program, const QStringList &arguments, int timeoutMs = 30000) {
    QProcess process;
    process.start(program, arguments);
    return process.waitForStarted(3000) && process.waitForFinished(timeoutMs)
           && process.exitStatus() == QProcess::NormalExit && process.exitCode() == 0;
}

QString pdfForDocument(const QString &input, const QString &cacheDir) {
    if (extensionFor(input) == QLatin1String("pdf")) {
        return input;
    }
    const QString converter = QStandardPaths::findExecutable(QStringLiteral("libreoffice"));
    if (converter.isEmpty()) {
        return {};
    }
    if (!runPreviewTool(converter, {QStringLiteral("--headless"), QStringLiteral("--convert-to"),
                                    QStringLiteral("pdf"), QStringLiteral("--outdir"), cacheDir,
                                    input}, 120000)) {
        return {};
    }
    const QString expected = QDir(cacheDir).filePath(QFileInfo(input).completeBaseName()
                                                     + QStringLiteral(".pdf"));
    if (QFileInfo::exists(expected)) {
        return expected;
    }
    const QStringList candidates = QDir(cacheDir).entryList({QStringLiteral("*.pdf")},
                                                              QDir::Files, QDir::Time);
    return candidates.isEmpty() ? QString() : QDir(cacheDir).filePath(candidates.first());
}

int pdfPages(const QString &pdf) {
    const QString pdfinfo = QStandardPaths::findExecutable(QStringLiteral("pdfinfo"));
    if (pdfinfo.isEmpty()) {
        return 1;
    }
    QProcess process;
    process.start(pdfinfo, {pdf});
    if (!process.waitForStarted(3000) || !process.waitForFinished(10000)
        || process.exitCode() != 0) {
        return 1;
    }
    const QString output = QString::fromUtf8(process.readAllStandardOutput());
    const QRegularExpression pages(QStringLiteral("^Pages:\\s*(\\d+)"),
                                   QRegularExpression::MultilineOption);
    const QRegularExpressionMatch match = pages.match(output);
    return match.hasMatch() ? qMax(1, match.captured(1).toInt()) : 1;
}

}

JobController::JobController(QString coreExecutable, QObject *parent)
    : QObject(parent), m_coreExecutable(std::move(coreExecutable)) {
    QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
    m_history = settings.value(QStringLiteral("jobHistory")).toStringList();
    m_autoRename = settings.value(QStringLiteral("autoRename"), true).toBool();
    m_privacyMode = settings.value(QStringLiteral("privacyMode"), true).toBool();
    m_trayEnabled = settings.value(QStringLiteral("trayEnabled"), true).toBool();
    m_darkTheme = settings.value(QStringLiteral("darkTheme"), false).toBool();
    m_firstRun = !settings.value(QStringLiteral("onboardingComplete"), false).toBool();
    m_onboardingSummary = m_firstRun
        ? QStringLiteral("OMNIFORM is local-first. The first-run guide will check optional providers, explain privacy, and let you choose defaults.")
        : QStringLiteral("Setup completed. You can rerun the capability check from Settings at any time.");
}

JobController::~JobController() {
    shutdown();
}

void JobController::shutdown() {
    if (!m_process) {
        return;
    }
    QProcess *process = m_process;
    m_process = nullptr;
    if (process->state() != QProcess::NotRunning) {
        process->terminate();
        if (!process->waitForFinished(2000)) {
            process->kill();
            process->waitForFinished(1000);
        }
    }
    delete process;
}

void JobController::persistHistory() const {
    QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
    settings.setValue(QStringLiteral("jobHistory"), m_history);
    settings.sync();
}

bool JobController::operationSupported(const QString &operation) const {
    return operation == QLatin1String("Metadata")
           || operation == QLatin1String("Convert")
           || operation == QLatin1String("Compress")
           || operation == QLatin1String("Extract")
           || operation == QLatin1String("Resize")
           || operation == QLatin1String("Crop")
           || operation == QLatin1String("Merge")
           || operation == QLatin1String("Trim")
           || operation == QLatin1String("Normalize")
           || operation == QLatin1String("ImageRedact")
           || operation == QLatin1String("Redact");
}

QString JobController::operationProvider(const QString &operation) const {
    if (operation == QLatin1String("Resize")
        || operation == QLatin1String("Crop")
        || operation == QLatin1String("Redact")) {
        return QStringLiteral("imagemagick (local)");
    }
    if (operation == QLatin1String("Merge")) {
        return QStringLiteral("qpdf (local)");
    }
    if (operation == QLatin1String("Trim") || operation == QLatin1String("Normalize")) {
        return QStringLiteral("ffmpeg (local)");
    }
    if (operation == QLatin1String("ImageRedact")) {
        return QStringLiteral("imagemagick (local)");
    }
    if (operation == QLatin1String("Metadata")
        || operation == QLatin1String("Convert")
        || operation == QLatin1String("Compress")
        || operation == QLatin1String("Extract")) {
        return QStringLiteral("omniform-core (local)");
    }
    return QStringLiteral("not registered");
}

QStringList JobController::availableTargets(const QString &urlOrPath) const {
    const QUrl url(urlOrPath);
    const QString local = url.isLocalFile() ? url.toLocalFile() : urlOrPath;
    const int dot = local.lastIndexOf(QLatin1Char('.'));
    if (dot < 0 || dot + 1 >= local.size()) {
        return {};
    }
    const QString ext = local.mid(dot + 1).toLower();

    QProcess probe;
    probe.start(m_coreExecutable, {QStringLiteral("graph"), ext});
    if (!probe.waitForStarted(2000) || !probe.waitForFinished(2000) || probe.exitCode() != 0) {
        return {};
    }

    QStringList targets;
    const QString stdoutText = QString::fromUtf8(probe.readAllStandardOutput());
    for (const QString &line : stdoutText.split(QLatin1Char('\n'), Qt::SkipEmptyParts)) {
        const int arrow = line.indexOf(QStringLiteral(" -> "));
        if (arrow < 0) {
            continue;
        }
        const QString rest = line.mid(arrow + 4);
        const int space = rest.indexOf(QLatin1Char(' '));
        const QString target = (space > 0 ? rest.left(space) : rest).trimmed();
        if (!target.isEmpty() && !targets.contains(target)) {
            targets.append(target);
        }
    }
    return targets;
}

void JobController::runConvert(const QString &url, const QString &targetExt) {
    const QUrl parsed(url);
    const QString inputPath = parsed.isLocalFile() ? parsed.toLocalFile() : url;
    if (inputPath.trimmed().isEmpty() || targetExt.trimmed().isEmpty()) {
        setState(QStringLiteral("failed"));
        setProgress(0);
        setOutput(QString());
        setError(QStringLiteral("Select a file and target format first."));
        return;
    }

    const int dot = inputPath.lastIndexOf(QLatin1Char('.'));
    const QString stem = dot > 0 ? inputPath.left(dot) : inputPath;
    const QString cleanExt = targetExt.trimmed().toLower();
    const QString outputPath = inputPath.endsWith(QLatin1Char('.') + cleanExt, Qt::CaseInsensitive)
                                   ? (stem + QStringLiteral(".formatted.") + cleanExt)
                                   : (stem + QLatin1Char('.') + cleanExt);

    if (m_process) {
        m_process->kill();
        m_process->deleteLater();
        m_process = nullptr;
    }

    setState(QStringLiteral("running"));
    setProgress(25);
    setOutput(QString());
    setError(QString());
    setProviderStatus(operationProvider(QStringLiteral("Convert")));

    m_lastWasConvert = true;
    m_lastUrls = {url};
    m_lastTargetExt = targetExt;
    m_history.prepend(QStringLiteral("Convert: ") + inputPath + QStringLiteral(" → ") + outputPath);
    if (m_history.size() > 20) {
        m_history.removeLast();
    }
    persistHistory();
    emit historyChanged();

    QStringList args;
    args << QStringLiteral("convert") << inputPath << outputPath;
    if (m_autoRename) {
        args << QStringLiteral("--auto-rename");
    }

    QProcess *process = new QProcess(this);
    m_process = process;
    connect(process, qOverload<int, QProcess::ExitStatus>(&QProcess::finished),
            this, [this, process](int exitCode, QProcess::ExitStatus exitStatus) {
                if (m_process != process) {
                    process->deleteLater();
                    return;
                }
                const QString stdoutText = QString::fromUtf8(process->readAllStandardOutput()).trimmed();
                const QString stderrText = QString::fromUtf8(process->readAllStandardError()).trimmed();
                if (exitStatus == QProcess::NormalExit && exitCode == 0) {
                    setProgress(100);
                    setState(QStringLiteral("succeeded"));
                    setOutput(stdoutText);
                    setError(QString());
                } else {
                    setProgress(100);
                    setState(QStringLiteral("failed"));
                    setOutput(stdoutText);
                    setError(stderrText.isEmpty()
                                 ? QStringLiteral("Core process exited with code %1").arg(exitCode)
                                 : stderrText);
                }
                m_process = nullptr;
                process->deleteLater();
            });

    connect(process, &QProcess::errorOccurred, this, [this, process](QProcess::ProcessError) {
        if (m_process != process) {
            process->deleteLater();
            return;
        }
        setProgress(0);
        setState(QStringLiteral("failed"));
        setError(process->errorString());
        m_process = nullptr;
        process->deleteLater();
    });

    process->start(m_coreExecutable, args);
}

void JobController::runOperation(const QString &operation, const QStringList &urls) {
    if (!operationSupported(operation)) {
        setState(QStringLiteral("unavailable"));
        setProgress(0);
        setOutput(QString());
        setError(operation + QStringLiteral(" unavailable: ") + operationProvider(operation));
        setProviderStatus(operationProvider(operation));
        return;
    }

    QStringList localPaths;
    localPaths.reserve(urls.size());
    for (const QString &raw : urls) {
        const QUrl url(raw);
        if (url.isLocalFile()) {
            localPaths.append(url.toLocalFile());
        } else if (!raw.trimmed().isEmpty()) {
            localPaths.append(raw);
        }
    }

    if (localPaths.isEmpty()) {
        setState(QStringLiteral("failed"));
        setProgress(0);
        setOutput(QString());
        setError(QStringLiteral("No valid local file paths were provided."));
        return;
    }

    QStringList args;
    if (operation == QLatin1String("Convert")) {
        const QStringList targets = availableTargets(localPaths.first());
        if (!targets.isEmpty()) {
            runConvert(localPaths.first(), targets.first());
            return;
        }
        setState(QStringLiteral("failed"));
        setProgress(0);
        setOutput(QString());
        setError(QStringLiteral("No conversion targets registered for ") + localPaths.first());
        return;
    } else if (operation == QLatin1String("Compress")) {
        const QString first = localPaths.first();
        args << QStringLiteral("archive") << QStringLiteral("create") << (first + QStringLiteral(".tar")) << localPaths;
    } else if (operation == QLatin1String("Extract")) {
        const QString first = localPaths.first();
        args << QStringLiteral("archive") << QStringLiteral("extract") << first << (first + QStringLiteral("_extracted"));
    } else if (operation == QLatin1String("Resize")) {
        const QString first = localPaths.first();
        args << QStringLiteral("edit") << QStringLiteral("image") << QStringLiteral("resize")
             << first << (first + QStringLiteral(".resized.png")) << QStringLiteral("800x800>");
    } else if (operation == QLatin1String("Crop")) {
        const QString first = localPaths.first();
        args << QStringLiteral("edit") << QStringLiteral("image") << QStringLiteral("crop")
             << first << (first + QStringLiteral(".cropped.png")) << QStringLiteral("512x512+0+0");
    } else if (operation == QLatin1String("Merge")) {
        const QString first = localPaths.first();
        args << QStringLiteral("pdf") << QStringLiteral("merge") << (first + QStringLiteral(".merged.pdf")) << localPaths;
    } else if (operation == QLatin1String("Redact")) {
        const QString first = localPaths.first();
        args << QStringLiteral("edit") << QStringLiteral("pdf") << QStringLiteral("redact")
             << first << (first + QStringLiteral(".redacted.pdf"))
             << QStringLiteral("1") << QStringLiteral("40") << QStringLiteral("40")
             << QStringLiteral("200") << QStringLiteral("60") << QStringLiteral("--confirm");
    } else if (operation == QLatin1String("Trim")) {
        const QString first = localPaths.first();
        const int dot = first.lastIndexOf(QLatin1Char('.'));
        const QString output = (dot > 0 ? first.left(dot) : first) + QStringLiteral(".trimmed")
                               + (dot > 0 ? first.mid(dot) : QStringLiteral(".mp4"));
        args << QStringLiteral("edit") << QStringLiteral("media") << QStringLiteral("trim")
             << first << output << QStringLiteral("0") << QStringLiteral("30");
    } else if (operation == QLatin1String("Normalize")) {
        const QString first = localPaths.first();
        const int dot = first.lastIndexOf(QLatin1Char('.'));
        const QString output = (dot > 0 ? first.left(dot) : first) + QStringLiteral(".normalized")
                               + (dot > 0 ? first.mid(dot) : QStringLiteral(".wav"));
        args << QStringLiteral("edit") << QStringLiteral("media") << QStringLiteral("normalize")
             << first << output;
    } else if (operation == QLatin1String("ImageRedact")) {
        const QString first = localPaths.first();
        const int dot = first.lastIndexOf(QLatin1Char('.'));
        const QString output = (dot > 0 ? first.left(dot) : first) + QStringLiteral(".redacted")
                               + (dot > 0 ? first.mid(dot) : QStringLiteral(".png"));
        args << first << QStringLiteral("-fill") << QStringLiteral("black")
             << QStringLiteral("-draw") << QStringLiteral("rectangle:40,40 240,100") << output;
    } else {
        args << QStringLiteral("inspect") << localPaths;
    }

    m_lastWasConvert = false;
    m_lastOperation = operation;
    m_lastUrls = urls;

    m_history.prepend(operation + QStringLiteral(": ") + localPaths.first());
    if (m_history.size() > 20) {
        m_history.removeLast();
    }
    persistHistory();
    emit historyChanged();

    if (m_process) {
        m_process->kill();
        m_process->deleteLater();
        m_process = nullptr;
    }

    setState(QStringLiteral("running"));
    setProgress(25);
    setOutput(QString());
    setError(QString());
    setProviderStatus(operationProvider(operation));

    QProcess *process = new QProcess(this);
    m_process = process;
    connect(process, qOverload<int, QProcess::ExitStatus>(&QProcess::finished),
            this, [this, process](int exitCode, QProcess::ExitStatus exitStatus) {
                if (m_process != process) {
                    process->deleteLater();
                    return;
                }
                const QString stdoutText = QString::fromUtf8(process->readAllStandardOutput()).trimmed();
                const QString stderrText = QString::fromUtf8(process->readAllStandardError()).trimmed();
                if (exitStatus == QProcess::NormalExit && exitCode == 0) {
                    setProgress(100);
                    setState(QStringLiteral("succeeded"));
                    setOutput(stdoutText);
                    setError(QString());
                } else {
                    setProgress(100);
                    setState(QStringLiteral("failed"));
                    setOutput(stdoutText);
                    setError(stderrText.isEmpty()
                                 ? QStringLiteral("Core process exited with code %1").arg(exitCode)
                                 : stderrText);
                }
                m_process = nullptr;
                process->deleteLater();
            });

    connect(process, &QProcess::errorOccurred, this, [this, process](QProcess::ProcessError) {
        if (m_process != process) {
            process->deleteLater();
            return;
        }
        setProgress(0);
        setState(QStringLiteral("failed"));
        setError(process->errorString());
        m_process = nullptr;
        process->deleteLater();
    });

    const QString executable = operation == QLatin1String("ImageRedact")
                                   ? imageMagickExecutable()
                                   : m_coreExecutable;
    if (executable.isEmpty()) {
        setState(QStringLiteral("unavailable"));
        setProgress(0);
        setError(QStringLiteral("ImageMagick is unavailable; install magick or convert."));
        process->deleteLater();
        m_process = nullptr;
        return;
    }
    process->start(executable, args);
}

void JobController::setState(const QString &state) {
    if (m_state != state) {
        m_state = state;
        emit stateChanged();
    }
}

void JobController::setProgress(int progress) {
    if (m_progress != progress) {
        m_progress = progress;
        emit progressChanged();
    }
}

void JobController::setOutput(const QString &output) {
    if (m_output != output) {
        m_output = output;
        emit outputChanged();
    }
}

void JobController::setError(const QString &error) {
    if (m_error != error) {
        m_error = error;
        emit errorChanged();
    }
}

void JobController::setProviderStatus(const QString &status) {
    if (m_providerStatus != status) {
        m_providerStatus = status;
        emit providerStatusChanged();
    }
}

void JobController::setAutoRename(bool enabled) {
    if (m_autoRename != enabled) {
        m_autoRename = enabled;
        QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
        settings.setValue(QStringLiteral("autoRename"), enabled);
        emit autoRenameChanged();
    }
}

void JobController::setPrivacyMode(bool enabled) {
    if (m_privacyMode != enabled) {
        m_privacyMode = enabled;
        QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
        settings.setValue(QStringLiteral("privacyMode"), enabled);
        emit privacyModeChanged();
    }
}

void JobController::setTrayEnabled(bool enabled) {
    if (m_trayEnabled != enabled) {
        m_trayEnabled = enabled;
        QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
        settings.setValue(QStringLiteral("trayEnabled"), enabled);
        emit trayEnabledChanged();
    }
}

void JobController::setDarkTheme(bool enabled) {
    if (m_darkTheme != enabled) {
        m_darkTheme = enabled;
        QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
        settings.setValue(QStringLiteral("darkTheme"), enabled);
        emit darkThemeChanged();
    }
}

void JobController::retryLastJob() {
    if (m_lastWasConvert && !m_lastUrls.isEmpty() && !m_lastTargetExt.isEmpty()) {
        runConvert(m_lastUrls.first(), m_lastTargetExt);
    } else if (!m_lastOperation.isEmpty() && !m_lastUrls.isEmpty()) {
        runOperation(m_lastOperation, m_lastUrls);
    }
}

void JobController::refreshProviders() {
    QProcess probe;
    probe.start(m_coreExecutable, {QStringLiteral("setup"), QStringLiteral("--check")});
    if (!probe.waitForStarted(2000) || !probe.waitForFinished(4000)) {
        m_doctorSummary = QStringLiteral("setup check failed to start");
        emit doctorSummaryChanged();
        return;
    }
    const QString text = QString::fromUtf8(probe.readAllStandardOutput()).trimmed();
    m_doctorSummary = text.isEmpty() ? QStringLiteral("no providers reported") : text;
    emit doctorSummaryChanged();
}

void JobController::cancelJob() {
    if (m_process) {
        m_process->kill();
        m_process->deleteLater();
        m_process = nullptr;
        setProgress(0);
        setState(QStringLiteral("cancelled"));
        setError(QStringLiteral("Job cancelled by user"));
    }
}

QString JobController::previewFile(const QString &urlOrPath) const {
    const QUrl url(urlOrPath);
    const QString local = url.isLocalFile() ? url.toLocalFile() : urlOrPath;
    QProcess probe;
    probe.start(m_coreExecutable, {QStringLiteral("inspect"), local});
    if (!probe.waitForStarted(2000) || !probe.waitForFinished(2000) || probe.exitCode() != 0) {
        return QString();
    }
    return QString::fromUtf8(probe.readAllStandardOutput()).trimmed();
}

QString JobController::previewKind(const QString &urlOrPath) const {
    const QString summary = previewFile(urlOrPath);
    for (const QString &line : summary.split(QLatin1Char('\n'), Qt::SkipEmptyParts)) {
        if (line.startsWith(QStringLiteral("kind:"))) {
            return line.mid(QStringLiteral("kind:").size()).trimmed();
        }
        if (line.startsWith(QStringLiteral("type:"))) {
            return line.mid(QStringLiteral("type:").size()).trimmed();
        }
    }
    return QStringLiteral("unknown");
}

int JobController::previewPageCount(const QString &urlOrPath) const {
    const QString local = localPreviewPath(urlOrPath);
    if (local.trimmed().isEmpty() || !QFileInfo::exists(local)) {
        return 1;
    }
    const QString ext = extensionFor(local);
    if (ext == QLatin1String("pdf") || ext == QLatin1String("doc")
        || ext == QLatin1String("docx") || ext == QLatin1String("odt")
        || ext == QLatin1String("rtf") || ext == QLatin1String("xls")
        || ext == QLatin1String("xlsx") || ext == QLatin1String("ods")
        || ext == QLatin1String("ppt") || ext == QLatin1String("pptx")
        || ext == QLatin1String("odp")) {
        const QString pdf = pdfForDocument(local, m_previewDir.path());
        return pdf.isEmpty() ? 1 : pdfPages(pdf);
    }
    return 1;
}

QString JobController::previewSource(const QString &urlOrPath, int page) const {
    const QString local = localPreviewPath(urlOrPath);
    if (local.trimmed().isEmpty() || !QFileInfo::exists(local)) {
        return {};
    }
    const QString ext = extensionFor(local);
    const QStringList imageExtensions = {QStringLiteral("png"), QStringLiteral("jpg"),
                                         QStringLiteral("jpeg"), QStringLiteral("bmp"),
                                         QStringLiteral("gif"), QStringLiteral("webp"),
                                         QStringLiteral("tif"), QStringLiteral("tiff"),
                                         QStringLiteral("svg"), QStringLiteral("ico")};
    if (imageExtensions.contains(ext)) {
        return QUrl::fromLocalFile(local).toString();
    }

    const QString pdf = pdfForDocument(local, m_previewDir.path());
    if (pdf.isEmpty()) {
        return {};
    }
    const int safePage = qBound(1, page, pdfPages(pdf));
    const QString stem = QFileInfo(local).completeBaseName().replace(QRegularExpression(QStringLiteral("[^A-Za-z0-9_-]")),
                                                                       QStringLiteral("_"));
    const QString outputBase = QDir(m_previewDir.path()).filePath(
        QStringLiteral("%1-page-%2").arg(stem).arg(safePage));
    const QString png = outputBase + QStringLiteral(".png");
    if (!QFileInfo::exists(png)) {
        const QString renderer = QStandardPaths::findExecutable(QStringLiteral("pdftoppm"));
        if (renderer.isEmpty()
            || !runPreviewTool(renderer, {QStringLiteral("-f"), QString::number(safePage),
                                          QStringLiteral("-l"), QString::number(safePage),
                                          QStringLiteral("-png"), QStringLiteral("-singlefile"),
                                          pdf, outputBase}, 120000)) {
            return {};
        }
    }
    return QFileInfo::exists(png) ? QUrl::fromLocalFile(png).toString() : QString();
}

QString JobController::persistentJobsSummary() const {
    QProcess probe;
    probe.start(m_coreExecutable, {QStringLiteral("jobs")});
    if (!probe.waitForStarted(2000) || !probe.waitForFinished(3000) || probe.exitCode() != 0) {
        return QString();
    }
    return QString::fromUtf8(probe.readAllStandardOutput()).trimmed();
}

QString JobController::clearPersistentJobs() {
    QProcess proc;
    proc.start(m_coreExecutable, {QStringLiteral("jobs"), QStringLiteral("clear")});
    if (!proc.waitForStarted(2000) || !proc.waitForFinished(3000)) {
        return QString();
    }
    return QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
}

QString JobController::clearHistory() {
    m_history.clear();
    persistHistory();
    emit historyChanged();
    return QStringLiteral("job history cleared");
}

QString JobController::pluginsSummary() const {
    QProcess probe;
    probe.start(m_coreExecutable, {QStringLiteral("plugin"), QStringLiteral("list")});
    if (!probe.waitForStarted(2000) || !probe.waitForFinished(3000) || probe.exitCode() != 0) {
        return QString();
    }
    return QString::fromUtf8(probe.readAllStandardOutput()).trimmed();
}

QString JobController::discoverPlugins() const {
    const QStringList roots = {
        QDir::homePath() + QStringLiteral("/.local/share/omniform/plugins/catalog"),
        QDir::homePath() + QStringLiteral("/.config/omniform/plugins/catalog")
    };
    QStringList manifests;
    for (const QString &root : roots) {
        const QDir dir(root);
        for (const QString &file : dir.entryList({QStringLiteral("*.json")}, QDir::Files, QDir::Name)) {
            manifests.append(dir.filePath(file));
        }
    }
    return manifests.isEmpty()
        ? QStringLiteral("No local plugin catalog manifests found. Choose a trusted manifest to install.")
        : QStringLiteral("Discovered plugin manifests:\n") + manifests.join(QLatin1Char('\n'));
}

QString JobController::pluginCompatibility(const QString &manifestPath) const {
    QFile file(manifestPath);
    if (!file.open(QIODevice::ReadOnly)) {
        return QStringLiteral("compatibility unavailable: cannot read manifest");
    }
    QJsonParseError parseError;
    const QJsonDocument document = QJsonDocument::fromJson(file.readAll(), &parseError);
    if (parseError.error != QJsonParseError::NoError || !document.isObject()) {
        return QStringLiteral("compatibility unavailable: invalid JSON");
    }
    const QJsonObject object = document.object();
    const QString api = object.value(QStringLiteral("api_version")).toString();
    const QString version = object.value(QStringLiteral("version")).toString();
    return api == QStringLiteral("1")
        ? QStringLiteral("compatible: API v%1, plugin v%2").arg(api, version)
        : QStringLiteral("incompatible: API v%1; OMNIFORM requires API v1").arg(api.isEmpty() ? QStringLiteral("missing") : api);
}

QString JobController::pluginPermissions(const QString &manifestPath) const {
    QFile file(manifestPath);
    if (!file.open(QIODevice::ReadOnly)) {
        return QStringLiteral("permissions unavailable: cannot read manifest");
    }
    const QJsonDocument document = QJsonDocument::fromJson(file.readAll());
    if (!document.isObject()) {
        return QStringLiteral("permissions unavailable: invalid manifest");
    }
    const QJsonArray permissions = document.object().value(QStringLiteral("permissions")).toArray();
    QStringList names;
    for (const QJsonValue &permission : permissions) {
        names.append(permission.toString());
    }
    return names.isEmpty()
        ? QStringLiteral("permissions: none")
        : QStringLiteral("permissions requested: %1").arg(names.join(QStringLiteral(", ")));
}

QString JobController::upgradePlugin(const QString &manifestPath) const {
    return installPlugin(manifestPath);
}

QString JobController::schedulesSummary() const {
    QProcess probe;
    probe.start(m_coreExecutable, {QStringLiteral("schedule"), QStringLiteral("list")});
    if (!probe.waitForStarted(2000) || !probe.waitForFinished(3000) || probe.exitCode() != 0) {
        return QString();
    }
    return QString::fromUtf8(probe.readAllStandardOutput()).trimmed();
}

QString JobController::saveMetadata(const QString &inputPath, const QString &title,
                                    const QString &author, const QString &description) const {
    if (inputPath.trimmed().isEmpty()) {
        return QStringLiteral("metadata save failed: choose an input file");
    }
    const int dot = inputPath.lastIndexOf(QLatin1Char('.'));
    const QString output = (dot > 0 ? inputPath.left(dot) : inputPath)
                           + QStringLiteral(".metadata")
                           + (dot > 0 ? inputPath.mid(dot) : QStringLiteral(".bin"));
    QProcess proc;
    proc.start(m_coreExecutable, {QStringLiteral("metadata"), QStringLiteral("set"), inputPath,
                                  output, title, author, description});
    if (!proc.waitForStarted(2000) || !proc.waitForFinished(10000)) {
        return QStringLiteral("metadata save failed: core did not start");
    }
    const QString out = QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
    const QString err = QString::fromUtf8(proc.readAllStandardError()).trimmed();
    return proc.exitCode() == 0 ? out
                                : (err.isEmpty() ? QStringLiteral("metadata save failed") : err);
}

QString JobController::validateWorkflow(const QStringList &nodes) const {
    QSet<QString> seen;
    for (const QString &node : nodes) {
        if (node.trimmed().isEmpty() || seen.contains(node)) {
            return QStringLiteral("workflow invalid: node names must be non-empty and unique");
        }
        seen.insert(node);
    }
    if (nodes.size() < 2) {
        return QStringLiteral("workflow invalid: at least two nodes are required");
    }
    return QStringLiteral("workflow valid: %1 nodes, acyclic linear execution").arg(nodes.size());
}

QString JobController::saveWorkflow(const QString &path, const QStringList &nodes) const {
    QStringList edges;
    for (qsizetype i = 1; i < nodes.size(); ++i)
        edges.append(nodes.at(i - 1) + QStringLiteral(" → ") + nodes.at(i));
    return saveWorkflowGraph(path, nodes, edges);
}

QString JobController::migrateWorkflow(const QString &path) const {
    if (path.trimmed().isEmpty()) {
        return QStringLiteral("workflow migration failed: choose a JSON path");
    }
    const QFileInfo input(path);
    const QString output = input.absolutePath() + QLatin1Char('/') + input.completeBaseName() + QStringLiteral(".v2.json");
    QProcess proc;
    proc.start(m_coreExecutable, {QStringLiteral("workflow"), QStringLiteral("migrate"), path, output});
    if (!proc.waitForStarted(2000) || !proc.waitForFinished(10000)) {
        return QStringLiteral("workflow migration failed to start");
    }
    const QString out = QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
    const QString err = QString::fromUtf8(proc.readAllStandardError()).trimmed();
    return proc.exitCode() == 0 ? out : (err.isEmpty() ? QStringLiteral("workflow migration failed") : err);
}

QString JobController::dependencyGuidance() const {
    QProcess probe;
    probe.start(m_coreExecutable, {QStringLiteral("setup"), QStringLiteral("--check")});
    if (!probe.waitForStarted(2000) || !probe.waitForFinished(5000)) {
        return QStringLiteral("Dependency check could not start. The OMNIFORM core executable is unavailable.");
    }
    const QString output = QString::fromUtf8(probe.readAllStandardOutput()).trimmed();
    return output.isEmpty()
        ? QStringLiteral("No dependency report was returned. Optional providers can be installed from the command line with `omniform setup`.")
        : output + QStringLiteral("\n\nOptional providers are never required for local core operations. Install only the formats you need.");
}

QString JobController::privacyExplanation() const {
    return QStringLiteral("Privacy mode keeps processing on this machine, blocks unapproved network access, and does not upload files.\n\n"
                          "Files are passed to local providers only when you start an operation. Plugins require explicit permission approval.\n\n"
                          "Turning privacy mode off changes policy for future operations; it does not transmit existing files automatically.");
}

QString JobController::settingsMigrationStatus() const {
    QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
    const int version = settings.value(QStringLiteral("settingsSchemaVersion"), 2).toInt();
    return QStringLiteral("Settings schema v%1 is active. Job history, privacy, theme, tray, and workflow preferences are stored locally.").arg(version);
}

void JobController::completeOnboarding() {
    QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
    settings.setValue(QStringLiteral("onboardingComplete"), true);
    settings.setValue(QStringLiteral("settingsSchemaVersion"), 2);
    settings.sync();
    if (m_firstRun) {
        m_firstRun = false;
        m_onboardingSummary = QStringLiteral("Setup completed. You can rerun the capability check from Settings at any time.");
        emit firstRunChanged();
        emit onboardingSummaryChanged();
    }
}

QString JobController::saveWorkflowGraph(const QString &path, const QStringList &nodes,
                                         const QStringList &edges) const {
    const QString validation = validateWorkflow(nodes);
    if (!validation.startsWith(QStringLiteral("workflow valid"))) {
        return validation;
    }
    if (path.trimmed().isEmpty()) {
        return QStringLiteral("workflow save failed: choose a JSON path");
    }
    QHash<QString, QStringList> dependencies;
    for (const QString &raw : edges) {
        const QStringList parts = raw.split(QStringLiteral(" → "));
        if (parts.size() != 2 || !nodes.contains(parts.at(0)) || !nodes.contains(parts.at(1))) {
            return QStringLiteral("workflow invalid: edge endpoints must reference nodes");
        }
        dependencies[parts.at(1)].append(parts.at(0));
    }
    QSaveFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Text)) {
        return QStringLiteral("workflow save failed: %1").arg(file.errorString());
    }
    QJsonObject workflow;
    QJsonArray steps;
    for (const QString &node : nodes) {
        QJsonObject step;
        step.insert(QStringLiteral("id"), node);
        step.insert(QStringLiteral("operation"), node.toLower());
        QJsonArray depends;
        for (const QString &dependency : dependencies.value(node))
            depends.append(dependency);
        step.insert(QStringLiteral("depends_on"), depends);
        QJsonObject condition;
        condition.insert(QStringLiteral("type"), QStringLiteral("always"));
        step.insert(QStringLiteral("condition"), condition);
        step.insert(QStringLiteral("arguments"), QJsonObject());
        step.insert(QStringLiteral("max_retries"), 0);
        steps.append(step);
    }
    workflow.insert(QStringLiteral("schema_version"), 2);
    workflow.insert(QStringLiteral("id"), QStringLiteral("desktop-workflow"));
    workflow.insert(QStringLiteral("name"), QStringLiteral("OMNIFORM Desktop Workflow"));
    workflow.insert(QStringLiteral("version"), 1);
    workflow.insert(QStringLiteral("steps"), steps);
    workflow.insert(QStringLiteral("description"), QStringLiteral("Created in OMNIFORM Desktop"));
    file.write(QJsonDocument(workflow).toJson(QJsonDocument::Indented));
    return file.commit() ? QStringLiteral("workflow saved: %1").arg(path)
                         : QStringLiteral("workflow save failed: %1").arg(file.errorString());
}

QString JobController::runArchiveCommand(const QStringList &arguments) const {
    QProcess proc;
    proc.start(m_coreExecutable, QStringList{QStringLiteral("archive")} + arguments);
    if (!proc.waitForStarted(2000) || !proc.waitForFinished(120000)) {
        return QStringLiteral("archive command failed to start");
    }
    const QString out = QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
    const QString err = QString::fromUtf8(proc.readAllStandardError()).trimmed();
    return proc.exitCode() == 0 ? out : (err.isEmpty() ? QStringLiteral("archive command failed") : err);
}

QString JobController::runPdfCommand(const QStringList &arguments) const {
    QProcess proc;
    proc.start(m_coreExecutable, QStringList{QStringLiteral("pdf")} + arguments);
    if (!proc.waitForStarted(2000) || !proc.waitForFinished(120000)) {
        return QStringLiteral("PDF command failed to start");
    }
    const QString out = QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
    const QString err = QString::fromUtf8(proc.readAllStandardError()).trimmed();
    return proc.exitCode() == 0 ? out : (err.isEmpty() ? QStringLiteral("PDF command failed") : err);
}

QString JobController::installPlugin(const QString &manifestPath) const {
    QProcess proc;
    proc.start(m_coreExecutable, {QStringLiteral("plugin"), QStringLiteral("install"), manifestPath,
                                  QStringLiteral("--yes")});
    if (!proc.waitForStarted(2000) || !proc.waitForFinished(10000)) {
        return QStringLiteral("plugin install failed to start");
    }
    const QString output = QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
    const QString error = QString::fromUtf8(proc.readAllStandardError()).trimmed();
    return proc.exitCode() == 0 ? output : (error.isEmpty() ? QStringLiteral("plugin install failed") : error);
}

QString JobController::removePlugin(const QString &pluginId) const {
    QProcess proc;
    proc.start(m_coreExecutable, {QStringLiteral("plugin"), QStringLiteral("remove"), pluginId});
    if (!proc.waitForStarted(2000) || !proc.waitForFinished(10000)) {
        return QStringLiteral("plugin removal failed to start");
    }
    const QString output = QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
    const QString error = QString::fromUtf8(proc.readAllStandardError()).trimmed();
    return proc.exitCode() == 0 ? output : (error.isEmpty() ? QStringLiteral("plugin removal failed") : error);
}

QString JobController::aiRuntimesSummary() const {
    QProcess probe;
    probe.start(m_coreExecutable, {QStringLiteral("ai"), QStringLiteral("runtimes")});
    if (!probe.waitForStarted(2000) || !probe.waitForFinished(3000) || probe.exitCode() != 0) {
        return QString();
    }
    return QString::fromUtf8(probe.readAllStandardOutput()).trimmed();
}

QString JobController::revokeAiProvider(const QString &providerId) {
    QProcess proc;
    proc.start(m_coreExecutable, {QStringLiteral("ai"), QStringLiteral("provider"), QStringLiteral("revoke"), providerId});
    if (!proc.waitForStarted(2000) || !proc.waitForFinished(3000)) {
        return QStringLiteral("failed to invoke revoke");
    }
    const QString out = QString::fromUtf8(proc.readAllStandardOutput()).trimmed();
    const QString err = QString::fromUtf8(proc.readAllStandardError()).trimmed();
    return out.isEmpty() ? err : out;
}

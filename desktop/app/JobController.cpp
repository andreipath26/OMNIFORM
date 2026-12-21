#include "JobController.h"

#include <QUrl>
#include <QFile>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QSaveFile>
#include <QSet>
#include <QSettings>
#include <QRegularExpression>
#include <utility>

JobController::JobController(QString coreExecutable, QObject *parent)
    : QObject(parent), m_coreExecutable(std::move(coreExecutable)) {
    QSettings settings(QStringLiteral("OMNIFORM"), QStringLiteral("Desktop"));
    m_history = settings.value(QStringLiteral("jobHistory")).toStringList();
    m_autoRename = settings.value(QStringLiteral("autoRename"), true).toBool();
    m_privacyMode = settings.value(QStringLiteral("privacyMode"), true).toBool();
    m_trayEnabled = settings.value(QStringLiteral("trayEnabled"), true).toBool();
    m_darkTheme = settings.value(QStringLiteral("darkTheme"), false).toBool();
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

    m_process = new QProcess(this);
    connect(m_process, qOverload<int, QProcess::ExitStatus>(&QProcess::finished),
            this, [this](int exitCode, QProcess::ExitStatus exitStatus) {
                const QString stdoutText = QString::fromUtf8(m_process->readAllStandardOutput()).trimmed();
                const QString stderrText = QString::fromUtf8(m_process->readAllStandardError()).trimmed();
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
                m_process->deleteLater();
                m_process = nullptr;
            });

    connect(m_process, &QProcess::errorOccurred, this, [this](QProcess::ProcessError) {
        if (!m_process) {
            return;
        }
        setProgress(0);
        setState(QStringLiteral("failed"));
        setError(m_process->errorString());
        m_process->deleteLater();
        m_process = nullptr;
    });

    m_process->start(m_coreExecutable, args);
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

    m_process = new QProcess(this);
    connect(m_process, qOverload<int, QProcess::ExitStatus>(&QProcess::finished),
            this, [this](int exitCode, QProcess::ExitStatus exitStatus) {
                const QString stdoutText = QString::fromUtf8(m_process->readAllStandardOutput()).trimmed();
                const QString stderrText = QString::fromUtf8(m_process->readAllStandardError()).trimmed();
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
                m_process->deleteLater();
                m_process = nullptr;
            });

    connect(m_process, &QProcess::errorOccurred, this, [this](QProcess::ProcessError) {
        if (!m_process) {
            return;
        }
        setProgress(0);
        setState(QStringLiteral("failed"));
        setError(m_process->errorString());
        m_process->deleteLater();
        m_process = nullptr;
    });

    const QString executable = operation == QLatin1String("ImageRedact")
                                   ? QStringLiteral("magick")
                                   : m_coreExecutable;
    m_process->start(executable, args);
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
    const QString summary = previewFile(urlOrPath);
    QRegularExpression pages(QStringLiteral("(?:pages?|page_count)\\s*[:=]\\s*(\\d+)"),
                             QRegularExpression::CaseInsensitiveOption);
    const QRegularExpressionMatch match = pages.match(summary);
    return match.hasMatch() ? qMax(1, match.captured(1).toInt()) : 1;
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
    const QString validation = validateWorkflow(nodes);
    if (!validation.startsWith(QStringLiteral("workflow valid"))) {
        return validation;
    }
    if (path.trimmed().isEmpty()) {
        return QStringLiteral("workflow save failed: choose a JSON path");
    }
    QSaveFile file(path);
    if (!file.open(QIODevice::WriteOnly | QIODevice::Text)) {
        return QStringLiteral("workflow save failed: %1").arg(file.errorString());
    }
    QJsonArray jsonNodes;
    for (const QString &node : nodes) {
        QJsonObject item;
        item.insert(QStringLiteral("id"), node);
        item.insert(QStringLiteral("operation"), node.toLower());
        jsonNodes.append(item);
    }
    QJsonObject workflow;
    workflow.insert(QStringLiteral("schema_version"), 1);
    workflow.insert(QStringLiteral("nodes"), jsonNodes);
    QJsonArray edges;
    for (qsizetype i = 1; i < nodes.size(); ++i) {
        QJsonObject edge;
        edge.insert(QStringLiteral("from"), nodes.at(i - 1));
        edge.insert(QStringLiteral("to"), nodes.at(i));
        edges.append(edge);
    }
    workflow.insert(QStringLiteral("edges"), edges);
    file.write(QJsonDocument(workflow).toJson(QJsonDocument::Indented));
    return file.commit() ? QStringLiteral("workflow saved: %1").arg(path)
                         : QStringLiteral("workflow save failed: %1").arg(file.errorString());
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

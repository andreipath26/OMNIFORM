#include "JobController.h"

#include <QUrl>
#include <utility>

JobController::JobController(QString coreExecutable, QObject *parent)
    : QObject(parent), m_coreExecutable(std::move(coreExecutable)) {}

bool JobController::operationSupported(const QString &operation) const {
    return operation == QLatin1String("Metadata")
           || operation == QLatin1String("Convert")
           || operation == QLatin1String("Compress")
           || operation == QLatin1String("Extract")
           || operation == QLatin1String("Resize")
           || operation == QLatin1String("Crop")
           || operation == QLatin1String("Merge")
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

    m_process->start(m_coreExecutable, args);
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
        emit autoRenameChanged();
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

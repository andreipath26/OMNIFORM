#include "JobController.h"

#include <QUrl>
#include <utility>

JobController::JobController(QString coreExecutable, QObject *parent)
    : QObject(parent), m_coreExecutable(std::move(coreExecutable)) {}

bool JobController::operationSupported(const QString &operation) const {
    return operation == QLatin1String("Metadata");
}

QString JobController::operationProvider(const QString &operation) const {
    if (operation == QLatin1String("Metadata")) {
        return QStringLiteral("omniform-core (local)");
    }
    return QStringLiteral("not registered");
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

    QStringList args;
    args.append(QStringLiteral("inspect"));
    args.append(localPaths);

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

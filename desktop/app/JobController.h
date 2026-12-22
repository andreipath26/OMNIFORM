#pragma once

#include <QObject>
#include <QProcess>
#include <QTemporaryDir>
#include <QString>
#include <QStringList>

class JobController : public QObject {
    Q_OBJECT
    Q_PROPERTY(QString state READ state NOTIFY stateChanged)
    Q_PROPERTY(int progress READ progress NOTIFY progressChanged)
    Q_PROPERTY(QString output READ output NOTIFY outputChanged)
    Q_PROPERTY(QString error READ error NOTIFY errorChanged)
    Q_PROPERTY(QString providerStatus READ providerStatus NOTIFY providerStatusChanged)
    Q_PROPERTY(QStringList history READ history NOTIFY historyChanged)
    Q_PROPERTY(bool autoRename READ autoRename WRITE setAutoRename NOTIFY autoRenameChanged)
    Q_PROPERTY(bool privacyMode READ privacyMode WRITE setPrivacyMode NOTIFY privacyModeChanged)
    Q_PROPERTY(bool trayEnabled READ trayEnabled WRITE setTrayEnabled NOTIFY trayEnabledChanged)
    Q_PROPERTY(bool darkTheme READ darkTheme WRITE setDarkTheme NOTIFY darkThemeChanged)
    Q_PROPERTY(QString doctorSummary READ doctorSummary NOTIFY doctorSummaryChanged)
    Q_PROPERTY(bool firstRun READ firstRun NOTIFY firstRunChanged)
    Q_PROPERTY(QString onboardingSummary READ onboardingSummary NOTIFY onboardingSummaryChanged)

public:
    explicit JobController(QString coreExecutable, QObject *parent = nullptr);
    ~JobController() override;

    QString state() const { return m_state; }
    int progress() const { return m_progress; }
    QString output() const { return m_output; }
    QString error() const { return m_error; }
    QString providerStatus() const { return m_providerStatus; }
    QStringList history() const { return m_history; }
    bool autoRename() const { return m_autoRename; }
    void setAutoRename(bool enabled);
    bool privacyMode() const { return m_privacyMode; }
    void setPrivacyMode(bool enabled);
    bool trayEnabled() const { return m_trayEnabled; }
    void setTrayEnabled(bool enabled);
    bool darkTheme() const { return m_darkTheme; }
    void setDarkTheme(bool enabled);
    QString doctorSummary() const { return m_doctorSummary; }
    bool firstRun() const { return m_firstRun; }
    QString onboardingSummary() const { return m_onboardingSummary; }

    Q_INVOKABLE bool operationSupported(const QString &operation) const;
    Q_INVOKABLE QString operationProvider(const QString &operation) const;
    Q_INVOKABLE QStringList availableTargets(const QString &urlOrPath) const;
    Q_INVOKABLE QString previewFile(const QString &urlOrPath) const;
    Q_INVOKABLE int previewPageCount(const QString &urlOrPath) const;
    Q_INVOKABLE QString previewKind(const QString &urlOrPath) const;
    Q_INVOKABLE QString previewSource(const QString &urlOrPath, int page = 1) const;
    Q_INVOKABLE QString persistentJobsSummary() const;
    Q_INVOKABLE QString clearPersistentJobs();
    Q_INVOKABLE QString clearHistory();
    Q_INVOKABLE QString pluginsSummary() const;
    Q_INVOKABLE QString discoverPlugins() const;
    Q_INVOKABLE QString pluginCompatibility(const QString &manifestPath) const;
    Q_INVOKABLE QString pluginPermissions(const QString &manifestPath) const;
    Q_INVOKABLE QString upgradePlugin(const QString &manifestPath) const;
    Q_INVOKABLE QString schedulesSummary() const;
    Q_INVOKABLE QString saveMetadata(const QString &inputPath, const QString &title,
                                     const QString &author, const QString &description) const;
    Q_INVOKABLE QString validateWorkflow(const QStringList &nodes) const;
    Q_INVOKABLE QString saveWorkflow(const QString &path, const QStringList &nodes) const;
    Q_INVOKABLE QString saveWorkflowGraph(const QString &path, const QStringList &nodes,
                                          const QStringList &edges) const;
    Q_INVOKABLE QString runArchiveCommand(const QStringList &arguments) const;
    Q_INVOKABLE QString runPdfCommand(const QStringList &arguments) const;
    Q_INVOKABLE QString installPlugin(const QString &manifestPath) const;
    Q_INVOKABLE QString removePlugin(const QString &pluginId) const;
    Q_INVOKABLE QString aiRuntimesSummary() const;
    Q_INVOKABLE QString revokeAiProvider(const QString &providerId);
    Q_INVOKABLE QString dependencyGuidance() const;
    Q_INVOKABLE QString privacyExplanation() const;
    Q_INVOKABLE QString migrateWorkflow(const QString &path) const;
    Q_INVOKABLE QString settingsMigrationStatus() const;
    Q_INVOKABLE void completeOnboarding();
    Q_INVOKABLE void runOperation(const QString &operation, const QStringList &urls);
    Q_INVOKABLE void runConvert(const QString &url, const QString &targetExt);
    Q_INVOKABLE void retryLastJob();
    Q_INVOKABLE void refreshProviders();
    Q_INVOKABLE void cancelJob();
    Q_INVOKABLE void shutdown();

signals:
    void stateChanged();
    void progressChanged();
    void outputChanged();
    void errorChanged();
    void providerStatusChanged();
    void historyChanged();
    void autoRenameChanged();
    void privacyModeChanged();
    void trayEnabledChanged();
    void darkThemeChanged();
    void doctorSummaryChanged();
    void firstRunChanged();
    void onboardingSummaryChanged();

private:
    void setState(const QString &state);
    void setProgress(int progress);
    void setOutput(const QString &output);
    void setError(const QString &error);
    void setProviderStatus(const QString &status);
    void persistHistory() const;

    QString m_coreExecutable;
    QProcess *m_process = nullptr;
    QString m_state = QStringLiteral("idle");
    int m_progress = 0;
    QString m_output;
    QString m_error;
    QString m_providerStatus = QStringLiteral("omniform-core (local)");
    QStringList m_history;
    bool m_autoRename = true;
    bool m_privacyMode = true;
    bool m_trayEnabled = true;
    bool m_darkTheme = false;
    QString m_doctorSummary;
    QString m_onboardingSummary;
    bool m_firstRun = true;
    mutable QTemporaryDir m_previewDir;
    bool m_lastWasConvert = false;
    QString m_lastOperation;
    QStringList m_lastUrls;
    QString m_lastTargetExt;
};

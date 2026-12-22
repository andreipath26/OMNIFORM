#pragma once

#include <QObject>
#include <QWindow>

class JobController;
class QSystemTrayIcon;

class DesktopLifecycle final : public QObject {
    Q_OBJECT
    Q_PROPERTY(bool trayAvailable READ trayAvailable CONSTANT)
    Q_PROPERTY(bool quitting READ quitting NOTIFY quittingChanged)

public:
    DesktopLifecycle(JobController *jobs, QWindow *window, QObject *parent = nullptr);
    ~DesktopLifecycle() override;

    bool trayAvailable() const;
    bool quitting() const { return m_quitting; }
    void setWindow(QWindow *window) { m_window = window; }
    Q_INVOKABLE bool shouldHideOnClose() const;
    Q_INVOKABLE void hideWindow();
    Q_INVOKABLE void restoreWindow();
    Q_INVOKABLE void requestQuit();

public slots:
    void syncTray();

signals:
    void quittingChanged();

private:
    void setQuitting(bool quitting);

    JobController *m_jobs = nullptr;
    QWindow *m_window = nullptr;
    QSystemTrayIcon *m_tray = nullptr;
    bool m_quitting = false;
};

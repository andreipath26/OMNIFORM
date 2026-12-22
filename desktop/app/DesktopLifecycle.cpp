#include "DesktopLifecycle.h"

#include "JobController.h"

#include <QAction>
#include <QApplication>
#include <QCoreApplication>
#include <QMenu>
#include <QStyle>
#include <QSystemTrayIcon>
#include <QWindow>

DesktopLifecycle::DesktopLifecycle(JobController *jobs, QWindow *window, QObject *parent)
    : QObject(parent), m_jobs(jobs), m_window(window), m_tray(new QSystemTrayIcon(this)) {
    m_tray->setIcon(QApplication::style()->standardIcon(QStyle::SP_ComputerIcon));
    m_tray->setToolTip(QStringLiteral("OMNIFORM — local-first file tools"));

    auto *menu = new QMenu;
    QAction *restore = menu->addAction(QStringLiteral("Open OMNIFORM"));
    connect(restore, &QAction::triggered, this, &DesktopLifecycle::restoreWindow);
    menu->addSeparator();
    QAction *quit = menu->addAction(QStringLiteral("Quit OMNIFORM"));
    connect(quit, &QAction::triggered, this, &DesktopLifecycle::requestQuit);
    m_tray->setContextMenu(menu);

    connect(m_tray, &QSystemTrayIcon::activated, this,
            [this](QSystemTrayIcon::ActivationReason reason) {
                if (reason == QSystemTrayIcon::Trigger
                    || reason == QSystemTrayIcon::DoubleClick) {
                    restoreWindow();
                }
            });
    if (m_jobs) {
        connect(m_jobs, &JobController::trayEnabledChanged,
                this, &DesktopLifecycle::syncTray);
    }
    syncTray();
}

DesktopLifecycle::~DesktopLifecycle() {
    if (m_tray) {
        m_tray->hide();
        delete m_tray->contextMenu();
        m_tray->setContextMenu(nullptr);
    }
}

bool DesktopLifecycle::trayAvailable() const {
    return QSystemTrayIcon::isSystemTrayAvailable();
}

bool DesktopLifecycle::shouldHideOnClose() const {
    return m_jobs && m_jobs->trayEnabled() && trayAvailable() && !m_quitting;
}

void DesktopLifecycle::syncTray() {
    if (!m_tray || !m_jobs) {
        return;
    }
    m_tray->setVisible(m_jobs->trayEnabled() && trayAvailable() && !m_quitting);
}

void DesktopLifecycle::hideWindow() {
    if (m_window) {
        m_window->hide();
    }
}

void DesktopLifecycle::restoreWindow() {
    if (!m_window) {
        return;
    }
    m_window->show();
    m_window->raise();
    m_window->requestActivate();
}

void DesktopLifecycle::setQuitting(bool quitting) {
    if (m_quitting == quitting) {
        return;
    }
    m_quitting = quitting;
    emit quittingChanged();
}

void DesktopLifecycle::requestQuit() {
    if (m_quitting) {
        return;
    }
    setQuitting(true);
    syncTray();
    if (m_jobs) {
        m_jobs->shutdown();
    }
    QCoreApplication::quit();
}

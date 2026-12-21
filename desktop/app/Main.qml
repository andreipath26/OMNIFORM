import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

ApplicationWindow {
    id: shell
    objectName: "omniformDesktopShell"
    width: 1280
    height: 760
    minimumWidth: 980
    minimumHeight: 620
    visible: true
    title: "OMNIFORM"
    color: palette.window

    property string activeView: "Dashboard"
    property string notice: "All operations run locally."
    property string pluginText: ""
    property string scheduleText: ""
    property string historyText: ""
    property string workflowText: ""
    property string settingsText: ""

    function refreshWorkspace() {
        historyText = jobController.persistentJobsSummary()
        pluginText = jobController.pluginsSummary()
        scheduleText = jobController.schedulesSummary()
        workflowText = "Workflow graph contract ready"
        settingsText = jobController.doctorSummary.length > 0
                ? jobController.doctorSummary : "Provider checks have not run yet"
    }
    function activate(view) {
        activeView = view
        if (view === "History" || view === "Dashboard") historyText = jobController.persistentJobsSummary()
        if (view === "Plugins") pluginText = jobController.pluginsSummary()
        if (view === "Schedules") scheduleText = jobController.schedulesSummary()
    }

    Component.onCompleted: refreshWorkspace()

    header: ToolBar {
        RowLayout {
            anchors.fill: parent
            anchors.leftMargin: 18
            anchors.rightMargin: 18
            Label { text: "OMNIFORM"; font.bold: true; font.pixelSize: 16; Layout.alignment: Qt.AlignVCenter }
            Label { text: "Desktop"; opacity: 0.6; Layout.alignment: Qt.AlignVCenter }
            Item { Layout.fillWidth: true }
            Label { text: coreVersion; opacity: 0.65; Layout.alignment: Qt.AlignVCenter }
            Button { text: "Refresh"; onClicked: refreshWorkspace() }
        }
    }

    RowLayout {
        anchors.fill: parent
        spacing: 0

        Frame {
            Layout.fillHeight: true
            Layout.preferredWidth: 190
            padding: 12
            ColumnLayout {
                anchors.fill: parent
                spacing: 4
                Label { text: "WORKSPACE"; opacity: 0.6; font.pixelSize: 11; Layout.bottomMargin: 4 }
                Repeater {
                    model: ["Dashboard", "History", "Queue", "Workflows", "Plugins", "Schedules", "Settings"]
                    delegate: Button {
                        required property string modelData
                        text: modelData
                        Layout.fillWidth: true
                        highlighted: shell.activeView === modelData
                        onClicked: shell.activate(modelData)
                    }
                }
                Item { Layout.fillHeight: true }
                Label { text: "LOCAL / OFFLINE"; color: "#20B981"; font.bold: true; font.pixelSize: 10 }
                Label { text: "No file upload without approval"; wrapMode: Text.WordWrap; opacity: 0.65; font.pixelSize: 10; Layout.fillWidth: true }
            }
        }

        StackLayout {
            id: pages
            Layout.fillWidth: true
            Layout.fillHeight: true
            currentIndex: ["Dashboard", "History", "Queue", "Workflows", "Plugins", "Schedules", "Settings"].indexOf(shell.activeView)

            Page { objectName: "dashboardPage"; title: "Dashboard"; Dashboard {} }
            Page { objectName: "historyPage"; title: "History"; ContractPage { heading: "Persistent history"; description: "Completed and recovered jobs supplied by the core job store."; value: shell.historyText; actionText: "Clear history"; onAction: { shell.historyText = jobController.clearPersistentJobs(); shell.notice = "Persistent history cleared" } } }
            Page { objectName: "queuePage"; title: "Queue"; QueuePage {} }
            Page { objectName: "workflowPage"; title: "Workflows"; ContractPage { heading: "Workflow builder"; description: "Versioned workflow DAG contract for future visual editing and execution."; value: shell.workflowText; actionText: "Reload contract"; onAction: shell.workflowText = "Workflow graph contract ready" } }
            Page { objectName: "pluginsPage"; title: "Plugins"; ContractPage { heading: "Plugin manager"; description: "Installed plugins and lifecycle state are owned by the core."; value: shell.pluginText; actionText: "Reload plugins"; onAction: shell.pluginText = jobController.pluginsSummary() } }
            Page { objectName: "schedulesPage"; title: "Schedules"; ContractPage { heading: "Schedules and watches"; description: "Persistent schedules and folder-watch state exposed by the core."; value: shell.scheduleText; actionText: "Reload schedules"; onAction: shell.scheduleText = jobController.schedulesSummary() } }
            Page { objectName: "settingsPage"; title: "Settings"; SettingsPage {} }
        }
    }

    component ContractPage: Page {
        property alias heading: titleLabel.text
        property string description: ""
        property string value: ""
        property string actionText: "Refresh"
        signal action()
        padding: 28
        ColumnLayout {
            anchors.fill: parent
            spacing: 14
            Label { id: titleLabel; font.pixelSize: 24; font.bold: true }
            Label { text: parent.parent.description; opacity: 0.7; wrapMode: Text.WordWrap; Layout.fillWidth: true }
            Frame { Layout.fillWidth: true; Layout.fillHeight: true; ScrollView { anchors.fill: parent; TextArea { text: parent.parent.parent.value.length > 0 ? parent.parent.parent.value : "No data reported by the core."; readOnly: true; wrapMode: TextArea.Wrap; selectByMouse: true } } }
            Button { text: parent.parent.actionText; onClicked: parent.parent.action() }
        }
    }

    component Dashboard: Page {
        padding: 28
        ColumnLayout {
            anchors.fill: parent; spacing: 18
            Label { text: "Dashboard"; font.pixelSize: 26; font.bold: true }
            Label { text: "One desktop contract for conversion, history, workflows, plugins, and schedules."; opacity: 0.7 }
            RowLayout { Layout.fillWidth: true; spacing: 12
                StatCard { label: "Jobs"; value: jobController.history.length }
                StatCard { label: "State"; value: jobController.state }
                StatCard { label: "Progress"; value: jobController.progress + "%" }
                StatCard { label: "Provider"; value: jobController.providerStatus }
            }
            Frame { Layout.fillWidth: true; Layout.fillHeight: true; ColumnLayout { anchors.fill: parent; anchors.margins: 18; spacing: 10
                Label { text: "Workspace status"; font.pixelSize: 17; font.bold: true }
                Label { text: shell.notice; opacity: 0.75; Layout.fillWidth: true }
                Label { text: jobController.error.length > 0 ? jobController.error : "Ready for a desktop job."; color: jobController.error.length > 0 ? "#E05252" : "#20B981"; Layout.fillWidth: true; wrapMode: Text.WordWrap }
                Item { Layout.fillHeight: true }
                RowLayout {
                    Button { text: "Open history"; onClicked: shell.activate("History") }
                    Button { text: "Open workflow builder"; onClicked: shell.activate("Workflows") }
                    Button { text: "Provider check"; onClicked: { jobController.refreshProviders(); shell.settingsText = jobController.doctorSummary } }
                }
            } }
        }
    }

    component QueuePage: Page {
        padding: 28
        ColumnLayout { anchors.fill: parent; spacing: 12
            Label { text: "Batch queue"; font.pixelSize: 24; font.bold: true }
            ProgressBar { Layout.fillWidth: true; value: jobController.progress / 100 }
            Label { text: jobController.state; opacity: 0.75 }
            Frame { Layout.fillWidth: true; Layout.fillHeight: true; ScrollView { anchors.fill: parent; TextArea { text: jobController.history.join("\n"); readOnly: true } } }
            RowLayout {
                Button { text: "Retry last"; onClicked: jobController.retryLastJob() }
                Button { text: "Cancel"; onClicked: jobController.cancelJob() }
            }
        }
    }

    component SettingsPage: Page {
        padding: 28
        ColumnLayout { anchors.fill: parent; spacing: 14
            Label { text: "Settings"; font.pixelSize: 24; font.bold: true }
            Label { text: "Provider discovery and privacy settings remain explicit desktop contracts."; opacity: 0.7 }
            CheckBox { text: "Auto-rename generated files"; checked: jobController.autoRename; onToggled: jobController.autoRename = checked }
            Frame { Layout.fillWidth: true; Layout.fillHeight: true; ScrollView { anchors.fill: parent; TextArea { text: shell.settingsText.length > 0 ? shell.settingsText : "Run Provider check to inspect local capabilities."; readOnly: true; wrapMode: TextArea.Wrap } } }
            Button { text: "Run provider check"; onClicked: { jobController.refreshProviders(); shell.settingsText = jobController.doctorSummary } }
        }
    }

    component StatCard: Frame {
        property string label: ""
        property string value: ""
        Layout.fillWidth: true
        ColumnLayout {
            anchors.fill: parent; anchors.margins: 14
            Label { text: parent.parent.value; font.bold: true; font.pixelSize: 20 }
            Label { text: parent.parent.label; opacity: 0.65; font.pixelSize: 11 }
        }
    }
}

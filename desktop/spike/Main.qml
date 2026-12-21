import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Window {
    id: shell
    width: 1280
    height: 760
    minimumWidth: 1120
    minimumHeight: 680
    visible: true
    color: "#0D101B"
    title: "OMNIFORM"
    flags: Qt.Window

    property string activeView: "Home"
    property string selectedOperation: "Convert"
    property string selectedTargetFormat: ""
    property var targetFormats: []
    property string previewSummary: ""
    property string statusMessage: "All operations run on this device. Your files stay private."

    readonly property color base: "#0D101B"
    readonly property color shellSurface: "#111423"
    readonly property color panel: "#141829"
    readonly property color elevated: "#1A1F35"
    readonly property color hover: "#222842"
    readonly property color border: "#23283E"
    readonly property color borderMuted: "#2E3552"
    readonly property color ink: "#F1F5F9"
    readonly property color muted: "#8E98B8"
    readonly property color dim: "#828DB0"
    readonly property color primary: "#6833EA"
    readonly property color primaryBright: "#8155FF"
    readonly property color primaryContainer: "#241748"
    readonly property color cyan: "#22D3EE"
    readonly property color cyanContainer: "#0E2938"
    readonly property color success: "#10B981"
    readonly property color successContainer: "#0B2922"
    readonly property color error: "#EF4444"

    readonly property var radialOperations: [
        { name: "AI", icon: "✦", accent: shell.primaryBright, supported: false },
        { name: "Convert", icon: "⇄", accent: shell.primaryBright, supported: true },
        { name: "Edit", icon: "◇", accent: shell.primaryBright, supported: false },
        { name: "Compress", icon: "▱", accent: shell.cyan, supported: true },
        { name: "Metadata", icon: "◆", accent: shell.cyan, supported: true },
        { name: "Batch", icon: "▤", accent: shell.cyan, supported: false },
        { name: "Workflows", icon: "⌘", accent: shell.cyan, supported: false },
        { name: "Plugins", icon: "✣", accent: shell.primaryBright, supported: false }
    ]

    ListModel { id: filesModel }

    function chooseView(view) { activeView = view }
    function chooseOperation(item) {
        selectedOperation = item.name
        statusMessage = item.supported ? item.name + " selected" : item.name + " is not available in this build"
        if (item.name === "Convert") activeView = "Convert"
        if (item.name === "Batch") activeView = "Queue"
        if (item.name === "Workflows") activeView = "Workflows"
    }
    function addFiles(urls) {
        for (let i = 0; i < urls.length; ++i) {
            const url = urls[i].toString()
            let duplicate = false
            for (let j = 0; j < filesModel.count; ++j)
                if (filesModel.get(j).url === url) duplicate = true
            if (!duplicate) filesModel.append({ url: url, name: decodeURIComponent(url.split("/").pop()), size: "—" })
        }
        refreshTargets()
        statusMessage = filesModel.count + " file" + (filesModel.count === 1 ? "" : "s") + " ready"
    }
    function refreshTargets() {
        if (filesModel.count === 0) { targetFormats = []; selectedTargetFormat = ""; previewSummary = ""; return }
        const first = filesModel.get(0).url
        targetFormats = jobController.availableTargets(first)
        selectedTargetFormat = targetFormats.length > 0 ? targetFormats[0] : ""
        previewSummary = jobController.previewFile(first).split("\n").slice(0, 3).join("  •  ")
    }
    function clearFiles() {
        filesModel.clear()
        refreshTargets()
        statusMessage = "Selection cleared"
    }
    function runConversion() {
        if (filesModel.count === 0) { statusMessage = "Add files before converting"; return }
        if (selectedTargetFormat.length === 0) { statusMessage = "Choose an output format"; return }
        jobController.runConvert(filesModel.get(0).url, selectedTargetFormat)
        statusMessage = "Conversion started"
        activeView = "Queue"
    }
    function stateColor() {
        if (jobController.state === "succeeded") return shell.success
        if (jobController.state === "failed" || jobController.state === "unavailable") return shell.error
        if (jobController.state === "running" || jobController.state === "queued") return shell.cyan
        return shell.muted
    }

    Shortcut { sequence: "Ctrl+Enter"; onActivated: runConversion() }
    Shortcut { sequence: "Escape"; onActivated: filesModel.count > 0 ? clearFiles() : Qt.quit() }

    Rectangle {
        anchors.fill: parent
        color: shell.base

        ColumnLayout {
            anchors.fill: parent
            spacing: 0

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 38
                color: shell.shellSurface
                border.color: shell.border
                RowLayout {
                    anchors.fill: parent
                    anchors.leftMargin: 16
                    anchors.rightMargin: 14
                    Label { text: "OMNIFORM"; color: shell.ink; font.family: "Geist"; font.pixelSize: 13; font.bold: true }
                    Item { Layout.fillWidth: true }
                    Label { text: "−"; color: shell.muted; font.pixelSize: 16 }
                    Label { text: "□"; color: shell.muted; font.pixelSize: 12 }
                    Label { text: "×"; color: shell.muted; font.pixelSize: 16 }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 0

                Rectangle {
                    Layout.preferredWidth: 176
                    Layout.fillHeight: true
                    color: shell.shellSurface
                    border.color: shell.border

                    ColumnLayout {
                        anchors.fill: parent
                        anchors.margins: 12
                        spacing: 5

                        Item { Layout.preferredHeight: 6 }

                        Repeater {
                            model: [
                                { label: "Home", icon: "⌂" },
                                { label: "Recent", icon: "◷" },
                                { label: "Queue", icon: "▱" },
                                { label: "Workflows", icon: "⌘" },
                                { label: "Plugins", icon: "✣" },
                                { label: "Settings", icon: "⚙" }
                            ]
                            delegate: Rectangle {
                                required property var modelData
                                Layout.fillWidth: true
                                Layout.preferredHeight: 34
                                radius: 5
                                color: shell.activeView === modelData.label ? shell.primary : "transparent"
                                border.color: shell.activeView === modelData.label ? shell.primaryBright : "transparent"
                                RowLayout {
                                    anchors.fill: parent
                                    anchors.leftMargin: 10
                                    spacing: 10
                                    Label { text: modelData.icon; color: shell.activeView === modelData.label ? "white" : shell.muted; font.family: "Geist"; font.pixelSize: 16 }
                                    Label { text: modelData.label; color: shell.activeView === modelData.label ? "white" : shell.muted; font.family: "Geist"; font.pixelSize: 11; font.bold: shell.activeView === modelData.label }
                                }
                                MouseArea { anchors.fill: parent; onClicked: chooseView(modelData.label) }
                            }
                        }

                        Item { Layout.fillHeight: true }

                        Rectangle {
                            Layout.fillWidth: true
                            height: 66
                            radius: 7
                            color: shell.successContainer
                            border.color: "#1D5E4B"
                            ColumnLayout {
                                anchors.fill: parent; anchors.margins: 9; spacing: 3
                                Label { text: "OFFLINE / LOCAL"; color: shell.success; font.family: "Geist"; font.pixelSize: 9; font.bold: true }
                                Label { text: "Your files stay private."; color: shell.muted; font.family: "Geist"; font.pixelSize: 9; wrapMode: Text.WordWrap; Layout.fillWidth: true }
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    color: shell.base

                    Loader {
                        anchors.fill: parent
                        sourceComponent: shell.activeView === "Home" ? homeView :
                                         (shell.activeView === "Convert" ? convertView :
                                         (shell.activeView === "Queue" ? queueView :
                                         (shell.activeView === "Workflows" ? workflowView : settingsView)))
                    }
                }
            }
        }
    }

    Component {
        id: homeView
        RowLayout {
            anchors.fill: parent
            anchors.margins: 20
            spacing: 16

            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                spacing: 3

                Label { text: "OMNIFORM"; color: shell.primaryBright; font.family: "Space Grotesk"; font.pixelSize: 15; font.bold: true }
                Label { text: "Universal File Transformation Platform"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 24; font.bold: true }
                Label { text: "Convert, edit, compress, enrich, and automate your files — offline-first."; color: shell.muted; font.family: "Geist"; font.pixelSize: 12 }
                Item { Layout.fillHeight: true }

                Item {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 455
                    Layout.minimumWidth: 600

                    Rectangle {
                        anchors.centerIn: parent
                        width: Math.min(parent.width, parent.height) - 44
                        height: width
                        radius: width / 2
                        color: "#13132A"
                        border.color: "#5530A7"
                        border.width: 1

                        Repeater {
                            model: shell.radialOperations
                            delegate: Rectangle {
                                required property var modelData
                                required property int index
                                property real angle: (index / shell.radialOperations.length) * 2 * Math.PI - Math.PI / 2
                                property real orbit: (parent.width / 2) - 45
                                width: 104; height: 104; radius: 52
                                x: parent.width / 2 + orbit * Math.cos(angle) - width / 2
                                y: parent.height / 2 + orbit * Math.sin(angle) - height / 2
                                color: "#19172D"
                                border.color: modelData.accent
                                border.width: 1
                                opacity: modelData.supported ? 1 : 0.62
                                Column {
                                    anchors.centerIn: parent; spacing: 3
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.icon; color: modelData.accent; font.pixelSize: 23 }
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.name; color: shell.ink; font.family: "Geist"; font.pixelSize: 10; font.bold: true }
                                }
                                MouseArea { anchors.fill: parent; onClicked: chooseOperation(modelData) }
                            }
                        }

                        Rectangle {
                            anchors.centerIn: parent
                            width: 180; height: 180; radius: 90
                            color: "#10111E"
                            border.color: shell.primaryBright
                            border.width: 2
                            Column {
                                anchors.centerIn: parent; spacing: 4
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: "OMNIFORM"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: "Ready"; color: shell.success; font.family: "Geist"; font.pixelSize: 10 }
                            }
                        }
                    }
                }
                Label { Layout.alignment: Qt.AlignHCenter; text: statusMessage; color: shell.muted; font.family: "Geist"; font.pixelSize: 10 }
            }

            ColumnLayout {
                Layout.preferredWidth: 330
                Layout.fillHeight: true
                spacing: 14

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 286
                    color: shell.panel
                    radius: 8
                    border.color: shell.border
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 14; spacing: 9
                        RowLayout {
                            Layout.fillWidth: true
                            Label { text: "Recent Files"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 14; font.bold: true }
                            Item { Layout.fillWidth: true }
                            Label { text: "View All"; color: shell.primaryBright; font.family: "Geist"; font.pixelSize: 9 }
                        }
                        Repeater {
                            model: [
                                { name: "Project_Brief.pdf", detail: "Converted to DOCX · 2 min ago", icon: "▣" },
                                { name: "Design_Assets.zip", detail: "Compressed · 8 min ago", icon: "▤" },
                                { name: "Report_Q4.xlsx", detail: "Converted to PDF · 14 min ago", icon: "▦" },
                                { name: "Product_Demo.mp4", detail: "Compressed · 21 min ago", icon: "▶" },
                                { name: "Specs.docx", detail: "Metadata updated · 28 min ago", icon: "▧" }
                            ]
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true; spacing: 9
                                Label { text: modelData.icon; color: shell.primaryBright; font.pixelSize: 16 }
                                ColumnLayout { Layout.fillWidth: true; spacing: 1; Label { text: modelData.name; color: shell.ink; font.family: "Geist"; font.pixelSize: 10; Layout.fillWidth: true; elide: Text.ElideRight }; Label { text: modelData.detail; color: shell.muted; font.family: "Geist"; font.pixelSize: 8; Layout.fillWidth: true; elide: Text.ElideRight } }
                                Label { text: "⋮"; color: shell.muted; font.pixelSize: 14 }
                            }
                        }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true
                    Layout.preferredHeight: 132
                    color: shell.successContainer
                    radius: 8
                    border.color: "#1D5E4B"
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 14; spacing: 7
                        Label { text: "System Status"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 14; font.bold: true }
                        RowLayout { spacing: 7; Rectangle { width: 8; height: 8; radius: 4; color: shell.success }; Label { text: "Offline / Local processing"; color: shell.success; font.family: "Geist"; font.pixelSize: 10; font.bold: true } }
                        Label { text: "All operations run on this device.\\nYour files stay private."; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 }
                    }
                }
            }
        }
    }

    Component {
        id: convertView
        ColumnLayout {
            anchors.fill: parent; anchors.margins: 20; spacing: 12
            RowLayout { Layout.fillWidth: true; Label { text: "Convert Files"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }; Item { Layout.fillWidth: true }; Rectangle { width: 132; height: 25; radius: 999; color: shell.successContainer; border.color: "#1D5E4B"; Label { anchors.centerIn: parent; text: "● Processing locally"; color: shell.success; font.family: "Geist"; font.pixelSize: 9; font.bold: true } } }
            Label { text: "Transform files between formats with full control."; color: shell.muted; font.family: "Geist"; font.pixelSize: 11 }

            RowLayout {
                Layout.fillWidth: true; Layout.fillHeight: true; spacing: 12

                Rectangle {
                    Layout.preferredWidth: 280; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 14; spacing: 9
                        RowLayout { Layout.fillWidth: true; Label { text: "Input Files (" + filesModel.count + ")"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 12; font.bold: true }; Item { Layout.fillWidth: true }; Button { text: "+ Add Files"; onClicked: statusMessage = "Drag files into the window to add them" } }
                        ListView { Layout.fillWidth: true; Layout.fillHeight: true; model: filesModel; clip: true; spacing: 5; delegate: RowLayout { required property string name; width: parent ? parent.width : 0; spacing: 6; Label { text: "☑"; color: shell.primaryBright; font.pixelSize: 11 }; Label { text: name; color: shell.ink; font.family: "Geist"; font.pixelSize: 10; elide: Text.ElideMiddle; Layout.fillWidth: true }; Label { text: "—"; color: shell.muted; font.family: "Geist Mono"; font.pixelSize: 9 } }; Label { anchors.centerIn: parent; visible: filesModel.count === 0; text: "Drop files here"; color: shell.dim; font.family: "Geist"; font.pixelSize: 10 } }
                        RowLayout { Layout.fillWidth: true; Label { text: filesModel.count + " files selected"; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 }; Item { Layout.fillWidth: true }; Button { text: "Clear"; onClicked: clearFiles() } }
                    }
                }

                Rectangle {
                    Layout.fillWidth: true; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border
                    ColumnLayout { anchors.fill: parent; anchors.margins: 14; spacing: 8; Item { Layout.fillHeight: true }; Label { Layout.alignment: Qt.AlignHCenter; text: filesModel.count > 0 ? "⇄" : "☁"; color: shell.primaryBright; font.pixelSize: 44 }; Label { Layout.alignment: Qt.AlignHCenter; text: filesModel.count > 0 ? "Ready to transform" : "Drag and drop files here"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 14; font.bold: true }; Label { Layout.alignment: Qt.AlignHCenter; text: filesModel.count > 0 ? (previewSummary.length > 0 ? previewSummary : "Choose an output format on the right") : "or click Add Files to select"; color: shell.dim; font.family: "Geist"; font.pixelSize: 10 }; Item { Layout.fillHeight: true } }
                }

                Rectangle {
                    Layout.preferredWidth: 280; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 14; spacing: 10
                        Label { text: "Conversion Settings"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 12; font.bold: true }
                        Label { text: "Output Format"; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 }
                        ComboBox { Layout.fillWidth: true; model: targetFormats; currentIndex: Math.max(0, targetFormats.indexOf(selectedTargetFormat)); onActivated: selectedTargetFormat = currentText }
                        Label { text: "Quality"; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 }
                        ComboBox { Layout.fillWidth: true; model: ["High (preserve formatting)", "Balanced", "Smallest file"] }
                        Label { text: "Output Location"; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 }
                        Rectangle { Layout.fillWidth: true; height: 32; color: shell.base; border.color: shell.border; radius: 6; Label { anchors.left: parent.left; anchors.leftMargin: 9; anchors.verticalCenter: parent.verticalCenter; text: "~/OMNIFORM/Output"; color: shell.muted; font.family: "Geist Mono"; font.pixelSize: 9 } }
                        Item { Layout.fillHeight: true }
                        Button { Layout.fillWidth: true; text: "⇄  Convert (" + filesModel.count + " Files)"; enabled: filesModel.count > 0 && selectedTargetFormat.length > 0; highlighted: true; onClicked: runConversion() }
                    }
                }
            }
        }
    }

    Component {
        id: queueView
        ColumnLayout {
            anchors.fill: parent; anchors.margins: 20; spacing: 12
            RowLayout { Layout.fillWidth: true; Label { text: "Batch Processing Queue"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }; Item { Layout.fillWidth: true }; Button { text: "Pause"; onClicked: statusMessage = "Pause requested" }; Button { text: "Retry Failed"; onClicked: jobController.retryLastJob() } }
            Label { text: "Run and monitor multiple file operations in parallel."; color: shell.muted; font.family: "Geist"; font.pixelSize: 11 }
            RowLayout { Layout.fillWidth: true; spacing: 10; Repeater { model: [{v: jobController.state === "running" ? "1" : "0", l: "Processing"}, {v: jobController.history.length, l: "Completed"}, {v: "0", l: "Pending"}, {v: jobController.progress + "%", l: "Current"}]; delegate: Rectangle { required property var modelData; Layout.fillWidth: true; height: 62; color: shell.panel; radius: 8; border.color: shell.border; Column { anchors.centerIn: parent; Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.v; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }; Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.l; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 } } } } }
            Rectangle { Layout.fillWidth: true; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border; ColumnLayout { anchors.fill: parent; anchors.margins: 14; spacing: 10; Label { text: "Activity Timeline"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 12; font.bold: true }; ProgressBar { Layout.fillWidth: true; from: 0; to: 100; value: jobController.progress }; Label { Layout.fillWidth: true; text: jobController.error.trim().length > 0 ? jobController.error : (jobController.output.trim().length > 0 ? jobController.output : statusMessage); color: jobController.error.trim().length > 0 ? shell.error : shell.muted; font.family: "Geist"; font.pixelSize: 10; wrapMode: Text.Wrap }; ListView { Layout.fillWidth: true; Layout.fillHeight: true; model: jobController.history; delegate: Label { required property string modelData; text: "•  " + modelData; color: shell.muted; font.family: "Geist Mono"; font.pixelSize: 9 } } } }
        }
    }

    Component {
        id: workflowView
        ColumnLayout {
            anchors.fill: parent; anchors.margins: 20; spacing: 12
            RowLayout { Layout.fillWidth: true; Label { text: "Workflow Builder"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }; Item { Layout.fillWidth: true }; Button { text: "▶ Run Workflow"; onClicked: statusMessage = "Workflow execution requires a saved workflow" }; Button { text: "Save"; onClicked: statusMessage = "Workflow saving is not wired yet" } }
            Label { text: "Create automated file transformation pipelines."; color: shell.muted; font.family: "Geist"; font.pixelSize: 11 }
            Rectangle { Layout.fillWidth: true; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border; Column { anchors.centerIn: parent; spacing: 8; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "⌘"; color: shell.purpleBright; font.pixelSize: 40 }; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "Workflow canvas"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 14; font.bold: true }; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "The deterministic workflow editor is next."; color: shell.muted; font.family: "Geist"; font.pixelSize: 10 } } }
        }
    }

    Component {
        id: settingsView
        ColumnLayout {
            anchors.fill: parent; anchors.margins: 20; spacing: 12
            Label { text: shell.activeView === "Settings" ? "Settings" : shell.activeView; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }
            Label { text: "Configure providers, models, privacy and application behavior."; color: shell.muted; font.family: "Geist"; font.pixelSize: 11 }
            Rectangle { Layout.fillWidth: true; Layout.preferredHeight: 120; color: shell.panel; radius: 8; border.color: shell.border; ColumnLayout { anchors.fill: parent; anchors.margins: 14; spacing: 6; Label { text: "Local processing"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 12; font.bold: true }; Label { text: "Offline mode is active. Remote providers and API keys will be configured through secure credential storage."; color: shell.muted; font.family: "Geist"; font.pixelSize: 10; wrapMode: Text.Wrap; Layout.fillWidth: true }; Label { text: jobController.providerStatus; color: shell.success; font.family: "Geist Mono"; font.pixelSize: 9 } } }
            Item { Layout.fillHeight: true }
        }
    }
}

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
    property string selectedTargetFormat: ""
    property var targetFormats: []
    property string previewSummary: "Select files to preview their detected type and available targets."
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

    ListModel { id: filesModel }

    function addFiles(urls) {
        for (let i = 0; i < urls.length; ++i) {
            const url = urls[i].toString()
            let duplicate = false
            for (let j = 0; j < filesModel.count; ++j)
                if (filesModel.get(j).url === url) duplicate = true
            if (!duplicate) filesModel.append({url: url, name: decodeURIComponent(url.split("/").pop()), size: "—"})
        }
        refreshTargets()
        statusMessage = filesModel.count + " file" + (filesModel.count === 1 ? "" : "s") + " ready"
    }
    function refreshTargets() {
        if (filesModel.count === 0) { targetFormats = []; selectedTargetFormat = ""; return }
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
    function openView(view) { activeView = view }
    function statusColor() {
        if (jobController.state === "succeeded") return shell.success
        if (jobController.state === "failed" || jobController.state === "unavailable") return shell.error
        if (jobController.state === "running" || jobController.state === "queued") return shell.cyan
        return shell.muted
    }

    Shortcut { sequence: "Ctrl+Enter"; onActivated: runConversion() }
    Shortcut { sequence: "Escape"; onActivated: filesModel.count > 0 ? clearFiles() : Qt.quit() }

    DropArea {
        anchors.fill: parent
        onDropped: function(drop) { if (drop.hasUrls) addFiles(drop.urls) }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 40
            color: shell.shellSurface
            border.color: shell.border
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 16
                anchors.rightMargin: 12
                Label { text: "OMNIFORM"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 15; font.bold: true }
                Item { Layout.fillWidth: true }
                Label { text: "−"; color: shell.muted; font.pixelSize: 17 }
                Label { text: "□"; color: shell.muted; font.pixelSize: 13 }
                Label { text: "×"; color: shell.muted; font.pixelSize: 17 }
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
                    spacing: 4
                    Repeater {
                        model: [
                            {label: "Home", icon: "⌂"},
                            {label: "Recent", icon: "◷"},
                            {label: "Queue", icon: "▱"},
                            {label: "Workflows", icon: "⌘"},
                            {label: "Plugins", icon: "✣"},
                            {label: "Settings", icon: "⚙"}
                        ]
                        delegate: Rectangle {
                            required property var modelData
                            Layout.fillWidth: true
                            height: 34
                            radius: 5
                            color: shell.activeView === modelData.label ? shell.primary : "transparent"
                            border.color: shell.activeView === modelData.label ? shell.primaryBright : "transparent"
                            RowLayout {
                                anchors.fill: parent
                                anchors.leftMargin: 12
                                spacing: 10
                                Label { text: modelData.icon; color: shell.activeView === modelData.label ? "white" : shell.muted; font.pixelSize: 17 }
                                Label { text: modelData.label; color: shell.activeView === modelData.label ? "white" : shell.muted; font.family: "Geist"; font.pixelSize: 12; font.bold: shell.activeView === modelData.label }
                            }
                            MouseArea { anchors.fill: parent; onClicked: openView(modelData.label === "Recent" ? "Home" : modelData.label === "Plugins" ? "Settings" : modelData.label) }
                        }
                    }
                    Item { Layout.fillHeight: true }
                    Rectangle {
                        Layout.fillWidth: true
                        height: 70
                        radius: 8
                        color: shell.successContainer
                        border.color: shell.success
                        ColumnLayout {
                            anchors.fill: parent; anchors.margins: 10; spacing: 3
                            Label { text: "OFFLINE / LOCAL"; color: shell.success; font.family: "Geist"; font.pixelSize: 9; font.bold: true }
                            Label { text: "All operations run on this device. Your files stay private."; color: shell.muted; font.family: "Geist"; font.pixelSize: 9; wrapMode: Text.WordWrap; Layout.fillWidth: true }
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
                                     shell.activeView === "Convert" ? convertView :
                                     shell.activeView === "Queue" ? queueView :
                                     shell.activeView === "Workflows" ? workflowView : settingsView
                }
            }
        }
    }

    Component {
        id: homeView
        RowLayout {
            anchors.fill: parent; anchors.margins: 24; spacing: 16
            ColumnLayout {
                Layout.fillWidth: true; Layout.fillHeight: true; spacing: 3
                Label { text: "OMNIFORM"; color: shell.primaryBright; font.family: "Space Grotesk"; font.pixelSize: 15; font.bold: true }
                Label { text: "Universal File Transformation Platform"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 24; font.bold: true }
                Label { text: "Convert, edit, compress, enrich, and automate your files — offline-first."; color: shell.muted; font.family: "Geist"; font.pixelSize: 12 }
                Item { Layout.fillHeight: true }
                Item {
                    Layout.fillWidth: true; Layout.preferredHeight: 440
                    Rectangle {
                        anchors.centerIn: parent
                        width: Math.min(parent.width, parent.height) - 36; height: width; radius: width / 2
                        color: "#13132A"; border.color: "#5530A7"
                        Repeater {
                            model: [
                                {label:"AI", icon:"✦", c:shell.primaryBright, view:"Settings"},
                                {label:"Convert", icon:"⇄", c:shell.primaryBright, view:"Convert"},
                                {label:"Edit", icon:"◇", c:shell.primaryBright, view:"Convert"},
                                {label:"Compress", icon:"▱", c:shell.cyan, view:"Convert"},
                                {label:"Metadata", icon:"◆", c:shell.cyan, view:"Convert"},
                                {label:"Batch", icon:"▤", c:shell.cyan, view:"Queue"},
                                {label:"Workflows", icon:"⌘", c:shell.cyan, view:"Workflows"},
                                {label:"Plugins", icon:"✣", c:shell.primaryBright, view:"Settings"}
                            ]
                            delegate: Rectangle {
                                required property var modelData; required property int index
                                property real angle: (index / 8) * 2 * Math.PI - Math.PI / 2
                                property real orbit: (parent.width / 2) - 42
                                width: 100; height: 100; radius: 50
                                x: parent.width / 2 + orbit * Math.cos(angle) - width / 2
                                y: parent.height / 2 + orbit * Math.sin(angle) - height / 2
                                color: "#19172D"; border.color: modelData.c
                                Column {
                                    anchors.centerIn: parent; spacing: 3
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.icon; color: modelData.c; font.pixelSize: 23 }
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.label; color: shell.ink; font.family: "Geist"; font.pixelSize: 10; font.bold: true }
                                }
                                MouseArea { anchors.fill: parent; onClicked: openView(modelData.view) }
                            }
                        }
                        Rectangle {
                            anchors.centerIn: parent; width: 178; height: 178; radius: 89; color: "#10111E"; border.color: shell.primaryBright; border.width: 2
                            Column {
                                anchors.centerIn: parent; spacing: 4
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: "OMNIFORM"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: "Ready"; color: shell.success; font.family: "Geist"; font.pixelSize: 10 }
                            }
                        }
                    }
                }
            }
            ColumnLayout {
                Layout.preferredWidth: 330; Layout.fillHeight: true; spacing: 14
                Rectangle {
                    Layout.fillWidth: true; Layout.preferredHeight: 286; color: shell.panel; radius: 8; border.color: shell.border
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
                                {name:"Project_Brief.pdf", detail:"Converted to DOCX • 2 min ago", icon:"▣"},
                                {name:"Design_Assets.zip", detail:"Compressed • 8 min ago", icon:"▤"},
                                {name:"Report_Q4.xlsx", detail:"Converted to PDF • 14 min ago", icon:"▦"},
                                {name:"Product_Demo.mp4", detail:"Compressed • 21 min ago", icon:"▶"},
                                {name:"Specs.docx", detail:"Metadata updated • 28 min ago", icon:"▧"}
                            ]
                            delegate: RowLayout {
                                required property var modelData
                                Layout.fillWidth: true; spacing: 9
                                Label { text: modelData.icon; color: shell.primaryBright; font.pixelSize: 16 }
                                ColumnLayout {
                                    Layout.fillWidth: true; spacing: 1
                                    Label { text: modelData.name; color: shell.ink; font.family: "Geist"; font.pixelSize: 10 }
                                    Label { text: modelData.detail; color: shell.muted; font.family: "Geist"; font.pixelSize: 8 }
                                }
                                Label { text: "⋮"; color: shell.muted; font.pixelSize: 14 }
                            }
                        }
                    }
                }
                Rectangle {
                    Layout.fillWidth: true; Layout.preferredHeight: 132; color: shell.successContainer; radius: 8; border.color: shell.success
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 14; spacing: 7
                        Label { text: "System Status"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 14; font.bold: true }
                        RowLayout {
                            spacing: 7
                            Rectangle { width: 8; height: 8; radius: 4; color: shell.success }
                            Label { text: "Offline / Local processing"; color: shell.success; font.family: "Geist"; font.pixelSize: 10; font.bold: true }
                        }
                        Label { text: "All operations run on this device. Your files stay private."; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 }
                    }
                }
            }
        }
    }

    Component {
        id: convertView
        ColumnLayout {
            anchors.fill: parent; anchors.margins: 24; spacing: 16
            RowLayout {
                Layout.fillWidth: true; spacing: 12
                Rectangle {
                    width: 40; height: 40; radius: 8; color: shell.primaryContainer; border.color: shell.primaryBright
                    Label { anchors.centerIn: parent; text: "⇄"; color: shell.primaryBright; font.pixelSize: 23 }
                }
                ColumnLayout {
                    spacing: 1
                    Label { text: "Convert Files"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }
                    Label { text: "Transform files between formats with full control."; color: shell.muted; font.family: "Geist"; font.pixelSize: 12 }
                }
            }
            RowLayout {
                Layout.fillWidth: true; Layout.fillHeight: true; spacing: 12
                Rectangle {
                    Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 4; color: shell.panel; border.color: shell.border; radius: 8
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 16; spacing: 12
                        Label { text: "Input Files (" + filesModel.count + ")"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 13; font.bold: true }
                        RowLayout {
                            Layout.fillWidth: true
                            Button { Layout.fillWidth: true; text: "+  Add Files"; onClicked: statusMessage = "Drag files into the window to add them" }
                            Button { Layout.fillWidth: true; text: "▣  Add Folder"; onClicked: statusMessage = "Folder import will use the local queue" }
                        }
                        ListView {
                            Layout.fillWidth: true; Layout.fillHeight: true; model: filesModel; clip: true
                            delegate: RowLayout {
                                required property string name
                                width: parent ? parent.width : 0; height: 28
                                CheckBox { checked: true }
                                Label { text: "▣"; color: shell.error; font.pixelSize: 15 }
                                Label { text: name; color: shell.ink; font.family: "Geist"; font.pixelSize: 12; elide: Text.ElideMiddle; Layout.fillWidth: true }
                                Label { text: "—"; color: shell.dim; font.family: "Geist Mono"; font.pixelSize: 10 }
                            }
                            Label { anchors.centerIn: parent; visible: filesModel.count === 0; text: "No files selected"; color: shell.dim; font.family: "Geist"; font.pixelSize: 11 }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Label { text: filesModel.count + " files • local selection"; color: shell.dim; font.family: "Geist Mono"; font.pixelSize: 10 }
                            Item { Layout.fillWidth: true }
                            Button { text: "Clear"; flat: true; onClicked: clearFiles() }
                        }
                    }
                }
                Rectangle {
                    Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 5; color: shell.panel; border.color: shell.border; radius: 8
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 16; spacing: 12
                        RowLayout {
                            Layout.fillWidth: true
                            Rectangle {
                                width: 142; height: 26; radius: 999; color: shell.successContainer; border.color: shell.success
                                Label { anchors.centerIn: parent; text: "▣  Processing locally"; color: shell.success; font.family: "Geist"; font.pixelSize: 10; font.bold: true }
                            }
                            Item { Layout.fillWidth: true }
                            Label { text: "Your files are processed on this device."; color: shell.muted; font.family: "Geist"; font.pixelSize: 11 }
                        }
                        Rectangle { Layout.fillWidth: true; height: 1; color: shell.border }
                        Item { Layout.fillHeight: true }
                        RowLayout {
                            Layout.alignment: Qt.AlignHCenter; spacing: 24
                            Rectangle {
                                width: 80; height: 96; radius: 8; color: shell.elevated; border.color: shell.borderMuted
                                Column {
                                    anchors.centerIn: parent
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: "▣"; color: shell.muted; font.pixelSize: 28 }
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: "PDF"; color: shell.ink; font.family: "Geist Mono"; font.pixelSize: 11; font.bold: true }
                                }
                            }
                            Label { text: "→"; color: shell.muted; font.pixelSize: 28 }
                            Rectangle {
                                width: 80; height: 96; radius: 8; color: shell.elevated; border.color: shell.borderMuted
                                Column {
                                    anchors.centerIn: parent
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: "▣"; color: shell.muted; font.pixelSize: 28 }
                                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: "DOCX"; color: shell.ink; font.family: "Geist Mono"; font.pixelSize: 11; font.bold: true }
                                }
                            }
                        }
                        Label { Layout.alignment: Qt.AlignHCenter; text: "PDF to DOCX Conversion"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 15; font.bold: true }
                        Label { Layout.alignment: Qt.AlignHCenter; text: "Convert your PDF files to editable Word documents."; color: shell.muted; font.family: "Geist"; font.pixelSize: 11 }
                        Rectangle {
                            Layout.fillWidth: true; height: 116; radius: 8; color: shell.base; border.color: shell.primaryBright
                            Column {
                                anchors.centerIn: parent; spacing: 7
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: "☁"; color: shell.muted; font.pixelSize: 27 }
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: "Drag and drop files here"; color: shell.ink; font.family: "Geist"; font.pixelSize: 12; font.bold: true }
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: "or click “Add Files” to select"; color: shell.dim; font.family: "Geist"; font.pixelSize: 10 }
                            }
                        }
                        Item { Layout.fillHeight: true }
                    }
                }
                Rectangle {
                    Layout.fillWidth: true; Layout.fillHeight: true; Layout.preferredWidth: 3; color: shell.panel; border.color: shell.border; radius: 8
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 16; spacing: 10
                        Label { text: "Conversion Settings"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 13; font.bold: true }
                        Label { text: "Output Format"; color: shell.muted; font.family: "Geist"; font.pixelSize: 10 }
                        ComboBox { Layout.fillWidth: true; model: targetFormats; currentIndex: Math.max(0, targetFormats.indexOf(selectedTargetFormat)); onActivated: selectedTargetFormat = currentText }
                        Label { text: "Quality"; color: shell.muted; font.family: "Geist"; font.pixelSize: 10 }
                        ComboBox { Layout.fillWidth: true; model: ["High (preserve formatting)", "Balanced", "Smallest file"] }
                        Label { text: "Output Location"; color: shell.muted; font.family: "Geist"; font.pixelSize: 10 }
                        Rectangle {
                            Layout.fillWidth: true; height: 32; color: shell.base; border.color: shell.borderMuted; radius: 6
                            Label { anchors.left: parent.left; anchors.leftMargin: 10; anchors.verticalCenter: parent.verticalCenter; text: "~/OMNIFORM/Output"; color: shell.muted; font.family: "Geist Mono"; font.pixelSize: 10 }
                        }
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
            anchors.fill: parent; anchors.margins: 24; spacing: 14
            RowLayout {
                Layout.fillWidth: true
                Label { text: "Batch Processing Queue"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }
                Item { Layout.fillWidth: true }
                Button { text: "Pause"; onClicked: statusMessage = "Pause requested" }
                Button { text: "Retry Failed"; onClicked: jobController.retryLastJob() }
            }
            Label { text: "Run and monitor multiple file operations in parallel."; color: shell.muted; font.family: "Geist"; font.pixelSize: 12 }
            RowLayout {
                Layout.fillWidth: true; spacing: 10
                Repeater {
                    model: [{v:jobController.state === "running" ? "1" : "0", l:"Processing"}, {v:jobController.history.length, l:"Completed"}, {v:"0", l:"Pending"}, {v:jobController.progress + "%", l:"Throughput (avg)"}]
                    delegate: Rectangle {
                        required property var modelData
                        Layout.fillWidth: true; height: 64; color: shell.panel; radius: 8; border.color: shell.border
                        Column {
                            anchors.centerIn: parent
                            Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.v; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }
                            Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.l; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 }
                        }
                    }
                }
            }
            RowLayout {
                Layout.fillWidth: true; Layout.fillHeight: true; spacing: 12
                Rectangle {
                    Layout.fillWidth: true; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 14; spacing: 9
                        Label { text: "File Name        Operation        Output        Progress        Status"; color: shell.muted; font.family: "Geist Mono"; font.pixelSize: 10 }
                        ListView {
                            Layout.fillWidth: true; Layout.fillHeight: true; model: jobController.history
                            delegate: Label { required property string modelData; text: "•  " + modelData; color: shell.ink; font.family: "Geist Mono"; font.pixelSize: 10 }
                        }
                        Label { text: filesModel.count + " files • " + jobController.state; color: shell.dim; font.family: "Geist Mono"; font.pixelSize: 10 }
                    }
                }
                Rectangle {
                    Layout.preferredWidth: 250; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 14; spacing: 10
                        Label { text: "Activity Timeline"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 13; font.bold: true }
                        ProgressBar { Layout.fillWidth: true; from: 0; to: 100; value: jobController.progress }
                        Label { Layout.fillWidth: true; text: jobController.error.length > 0 ? jobController.error : statusMessage; color: shell.muted; font.family: "Geist"; font.pixelSize: 10; wrapMode: Text.Wrap }
                    }
                }
            }
        }
    }

    Component {
        id: workflowView
        ColumnLayout {
            anchors.fill: parent; anchors.margins: 24; spacing: 14
            RowLayout {
                Layout.fillWidth: true
                Label { text: "Workflow Builder"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }
                Item { Layout.fillWidth: true }
                Button { text: "▶  Run Workflow"; onClicked: statusMessage = "Workflow execution requires a saved workflow" }
                Button { text: "Save"; onClicked: statusMessage = "Workflow saving is not wired yet" }
            }
            Label { text: "Create automated file transformation pipelines."; color: shell.muted; font.family: "Geist"; font.pixelSize: 12 }
            Rectangle {
                Layout.fillWidth: true; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border
                Column {
                    anchors.centerIn: parent; spacing: 12
                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: "⌘"; color: shell.primaryBright; font.pixelSize: 42 }
                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: "Watch Folder  →  Convert  →  Compress  →  Update Metadata  →  Export"; color: shell.ink; font.family: "Geist"; font.pixelSize: 12 }
                    Label { anchors.horizontalCenter: parent.horizontalCenter; text: "5 steps • Rust pipeline graph validated"; color: shell.muted; font.family: "Geist Mono"; font.pixelSize: 9 }
                    Button { anchors.horizontalCenter: parent.horizontalCenter; text: "+  Add Step"; onClicked: statusMessage = "Add Step will open the workflow operation palette" }
                }
            }
        }
    }

    Component {
        id: settingsView
        ColumnLayout {
            anchors.fill: parent; anchors.margins: 24; spacing: 14
            RowLayout {
                Layout.fillWidth: true
                Label { text: "Provider & AI Settings"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }
                Item { Layout.fillWidth: true }
                Rectangle {
                    width: 178; height: 27; radius: 999; color: shell.successContainer; border.color: shell.success
                    Label { anchors.centerIn: parent; text: "✓  No file upload without approval"; color: shell.success; font.family: "Geist"; font.pixelSize: 9; font.bold: true }
                }
            }
            Label { text: "Configure local models, remote endpoints, and strict privacy contracts."; color: shell.muted; font.family: "Geist"; font.pixelSize: 12 }
            RowLayout { Layout.fillWidth: true; Layout.fillHeight: true; spacing: 12
                Rectangle {
                    Layout.fillWidth: true; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 16; spacing: 10
                        Label { text: "Local Models"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 14; font.bold: true }
                        Label { text: "Local-only"; color: shell.success; font.family: "Geist"; font.pixelSize: 10; font.bold: true }
                        Rectangle {
                            Layout.fillWidth: true; height: 78; color: shell.elevated; radius: 7; border.color: shell.borderMuted
                            ColumnLayout {
                                anchors.fill: parent; anchors.margins: 10; spacing: 3
                                Label { text: "Ollama Local Runtime"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 12; font.bold: true }
                                Label { text: "qwen2.5-coder:7b"; color: shell.primaryBright; font.family: "Geist Mono"; font.pixelSize: 10 }
                                Label { text: "Loopback only (127.0.0.1:11434) • Active"; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 }
                            }
                        }
                        Rectangle {
                            Layout.fillWidth: true; height: 78; color: shell.elevated; radius: 7; border.color: shell.borderMuted
                            ColumnLayout {
                                anchors.fill: parent; anchors.margins: 10; spacing: 3
                                Label { text: "Llama.cpp Embedded"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 12; font.bold: true }
                                Label { text: "mistral-7b-instruct-q4"; color: shell.primaryBright; font.family: "Geist Mono"; font.pixelSize: 10 }
                                Label { text: "Network disabled (in-process Rust FFI) • Standby"; color: shell.muted; font.family: "Geist"; font.pixelSize: 9 }
                            }
                        }
                    }
                }
                Rectangle {
                    Layout.fillWidth: true; Layout.fillHeight: true; color: shell.panel; radius: 8; border.color: shell.border
                    ColumnLayout {
                        anchors.fill: parent; anchors.margins: 16; spacing: 10
                        Label { text: "Remote Models"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 14; font.bold: true }
                        Label { text: "Explicit approval required"; color: "#F59E0B"; font.family: "Geist"; font.pixelSize: 10; font.bold: true }
                        Label { text: "User-Owned API-Key Configuration"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 12; font.bold: true }
                        Label { text: "Keys are stored in your OS keychain and never exposed in plain text or logs."; color: shell.muted; font.family: "Geist"; font.pixelSize: 10; wrapMode: Text.Wrap; Layout.fillWidth: true }
                        ComboBox { Layout.fillWidth: true; model: ["Anthropic", "OpenAI", "Custom OpenAI-Compatible Endpoint"] }
                        TextField { Layout.fillWidth: true; placeholderText: "Model Name"; color: shell.ink }
                        ComboBox { Layout.fillWidth: true; model: ["No file upload without approval", "Local-only (block all outbound requests)", "Allow metadata-only prompts"] }
                        Rectangle {
                            Layout.fillWidth: true; height: 38; color: shell.elevated; border.color: shell.borderMuted; radius: 6
                            Label { anchors.left: parent.left; anchors.leftMargin: 10; anchors.verticalCenter: parent.verticalCenter; text: "API Key (Encrypted)"; color: shell.muted; font.family: "Geist Mono"; font.pixelSize: 10 }
                            Label { anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter; text: "••••••••"; color: shell.dim; font.pixelSize: 10 }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Button { Layout.fillWidth: true; text: "Test Connection"; onClicked: statusMessage = "Connection testing will use the secure provider backend" }
                            Button { text: "Revoke Key"; onClicked: statusMessage = "Key revocation requested" }
                        }
                        Button { Layout.fillWidth: true; text: "Delete Provider"; onClicked: statusMessage = "Provider deletion requested" }
                        Item { Layout.fillHeight: true }
                    }
                }
            }
        }
    }
}

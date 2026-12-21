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

    property string activeView: "Convert"
    property string selectedTargetFormat: ""
    property var targetFormats: []
    property string previewSummary: "Select files to preview their detected type and available targets."
    property string statusMessage: "Your files are processed on this device."
    readonly property color base: "#0D101B"
    readonly property color surfaceShell: "#111423"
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
    }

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
            color: shell.surfaceShell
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
                color: shell.surfaceShell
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
                            MouseArea { anchors.fill: parent; onClicked: shell.activeView = modelData.label }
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

                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 24
                    spacing: 16

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 12
                        Rectangle {
                            width: 40; height: 40; radius: 8
                            color: shell.primaryContainer
                            border.color: shell.primaryBright
                            Label { anchors.centerIn: parent; text: "⇄"; color: shell.primaryBright; font.pixelSize: 23 }
                        }
                        ColumnLayout {
                            spacing: 1
                            Label { text: "Convert Files"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 18; font.bold: true }
                            Label { text: "Transform files between formats with full control."; color: shell.muted; font.family: "Geist"; font.pixelSize: 12 }
                        }
                    }

                    RowLayout {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        spacing: 12

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.preferredWidth: 4
                            color: shell.panel
                            border.color: shell.border
                            radius: 8
                            ColumnLayout {
                                anchors.fill: parent; anchors.margins: 16; spacing: 12
                                Label { text: "Input Files (" + filesModel.count + ")"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 13; font.bold: true }
                                RowLayout {
                                    Layout.fillWidth: true; spacing: 8
                                    Button { Layout.fillWidth: true; text: "+  Add Files"; onClicked: statusMessage = "Drag files into the window to add them" }
                                    Button { Layout.fillWidth: true; text: "▣  Add Folder"; onClicked: statusMessage = "Folder import will use the same local queue" }
                                }
                                ListView {
                                    Layout.fillWidth: true; Layout.fillHeight: true; clip: true; spacing: 4; model: filesModel
                                    delegate: RowLayout {
                                        required property string name
                                        required property string size
                                        width: parent ? parent.width : 0
                                        height: 28
                                        spacing: 8
                                        CheckBox { checked: true; indicator.width: 14; indicator.height: 14 }
                                        Label { text: "▣"; color: shell.error; font.pixelSize: 15 }
                                        Label { text: name; color: shell.ink; font.family: "Geist"; font.pixelSize: 12; elide: Text.ElideMiddle; Layout.fillWidth: true }
                                        Label { text: size; color: shell.dim; font.family: "Geist Mono"; font.pixelSize: 10 }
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
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.preferredWidth: 5
                            color: shell.panel
                            border.color: shell.border
                            radius: 8
                            ColumnLayout {
                                anchors.fill: parent; anchors.margins: 16; spacing: 12
                                RowLayout {
                                    Layout.fillWidth: true
                                    Rectangle { width: 142; height: 26; radius: 999; color: shell.successContainer; border.color: shell.success; RowLayout { anchors.centerIn: parent; spacing: 5; Label { text: "▣"; color: shell.success; font.pixelSize: 11 }; Label { text: "Processing locally"; color: shell.success; font.family: "Geist"; font.pixelSize: 10; font.bold: true } } }
                                    Item { Layout.fillWidth: true }
                                    Label { text: "Your files are processed on this device."; color: shell.muted; font.family: "Geist"; font.pixelSize: 11 }
                                }
                                Rectangle { Layout.fillWidth: true; height: 1; color: shell.border }
                                Item { Layout.fillHeight: true }
                                RowLayout {
                                    Layout.alignment: Qt.AlignHCenter
                                    spacing: 24
                                    Rectangle { width: 80; height: 96; radius: 8; color: shell.elevated; border.color: shell.borderMuted; Column { anchors.centerIn: parent; spacing: 5; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "▣"; color: shell.muted; font.pixelSize: 28 }; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "PDF"; color: "white"; font.family: "Geist Mono"; font.pixelSize: 11; font.bold: true } } }
                                    Label { text: "→"; color: shell.muted; font.pixelSize: 28 }
                                    Rectangle { width: 80; height: 96; radius: 8; color: shell.elevated; border.color: shell.borderMuted; Column { anchors.centerIn: parent; spacing: 5; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "▣"; color: shell.muted; font.pixelSize: 28 }; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "DOCX"; color: "white"; font.family: "Geist Mono"; font.pixelSize: 11; font.bold: true } } }
                                }
                                Label { Layout.alignment: Qt.AlignHCenter; text: "PDF to DOCX Conversion"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 15; font.bold: true }
                                Label { Layout.alignment: Qt.AlignHCenter; text: "Convert your PDF files to editable Word documents."; color: shell.muted; font.family: "Geist"; font.pixelSize: 11 }
                                Rectangle {
                                    Layout.fillWidth: true; height: 116; radius: 8
                                    color: shell.base; border.color: shell.primaryBright; border.width: 1
                                    Column { anchors.centerIn: parent; spacing: 7; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "☁"; color: shell.muted; font.pixelSize: 27 }; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "Drag and drop files here"; color: shell.ink; font.family: "Geist"; font.pixelSize: 12; font.bold: true }; Label { anchors.horizontalCenter: parent.horizontalCenter; text: "or click “Add Files” to select"; color: shell.dim; font.family: "Geist"; font.pixelSize: 10 } }
                                }
                                Item { Layout.fillHeight: true }
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            Layout.preferredWidth: 3
                            color: shell.panel
                            border.color: shell.border
                            radius: 8
                            ColumnLayout {
                                anchors.fill: parent; anchors.margins: 16; spacing: 10
                                Label { text: "Conversion Settings"; color: shell.ink; font.family: "Space Grotesk"; font.pixelSize: 13; font.bold: true }
                                Label { text: "Output Format"; color: shell.muted; font.family: "Geist"; font.pixelSize: 10 }
                                ComboBox { Layout.fillWidth: true; model: targetFormats; currentIndex: Math.max(0, targetFormats.indexOf(selectedTargetFormat)); onActivated: selectedTargetFormat = currentText }
                                Label { text: "Quality"; color: shell.muted; font.family: "Geist"; font.pixelSize: 10 }
                                ComboBox { Layout.fillWidth: true; model: ["High (preserve formatting)", "Balanced", "Smallest file"] }
                                Label { text: "Output Location"; color: shell.muted; font.family: "Geist"; font.pixelSize: 10 }
                                Rectangle { Layout.fillWidth: true; height: 32; color: shell.base; border.color: shell.borderMuted; radius: 6; Label { anchors.left: parent.left; anchors.leftMargin: 10; anchors.verticalCenter: parent.verticalCenter; text: "~/OMNIFORM/Output"; color: shell.muted; font.family: "Geist Mono"; font.pixelSize: 10 } }
                                Item { Layout.fillHeight: true }
                                Button { Layout.fillWidth: true; text: "⇄  Convert (" + filesModel.count + " Files)"; enabled: filesModel.count > 0 && selectedTargetFormat.length > 0; highlighted: true; onClicked: runConversion() }
                            }
                        }
                    }
                }
            }
        }
    }
}

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window

Window {
    id: shell
    width: 640
    height: 640
    minimumWidth: 520
    minimumHeight: 520
    visible: true
    color: "transparent"
    flags: Qt.FramelessWindowHint | Qt.Window

    property string selectedOperation: "Convert"
    property string selectedTargetFormat: ""
    property var targetFormats: []
    property string previewSummary: ""
    property string statusMessage: "Drop files here to get started"
    readonly property color panelColor: "#1b2430"
    readonly property color panelBorder: "#435266"
    readonly property color accent: "#d98545"
    readonly property var operations: [
        { name: "Convert", icon: "⇄", hint: "Convert to a supported target format", supported: jobController.operationSupported("Convert"), provider: jobController.operationProvider("Convert") },
        { name: "Compress", icon: "◌", hint: "Archive selected files into a .tar bundle", supported: jobController.operationSupported("Compress"), provider: jobController.operationProvider("Compress") },
        { name: "Resize", icon: "↗", hint: "Resize image to 800x800 max via ImageMagick", supported: jobController.operationSupported("Resize"), provider: jobController.operationProvider("Resize") },
        { name: "Metadata", icon: "ⓘ", hint: "Inspect file metadata locally", supported: jobController.operationSupported("Metadata"), provider: jobController.operationProvider("Metadata") },
        { name: "Merge", icon: "⊕", hint: "Merge multiple PDFs via QPDF", supported: jobController.operationSupported("Merge"), provider: jobController.operationProvider("Merge") },
        { name: "Extract", icon: "↓", hint: "Safely extract .tar or .zip archive", supported: jobController.operationSupported("Extract"), provider: jobController.operationProvider("Extract") },
        { name: "Redact", icon: "▰", hint: "Permanently redact region (flattened output)", supported: jobController.operationSupported("Redact"), provider: jobController.operationProvider("Redact") },
        { name: "Crop", icon: "⌗", hint: "Crop image to 512x512 via ImageMagick", supported: jobController.operationSupported("Crop"), provider: jobController.operationProvider("Crop") }
    ]

    ListModel { id: filesModel }

    function refreshTargets() {
        if (filesModel.count === 0) {
            targetFormats = []
            selectedTargetFormat = ""
            previewSummary = ""
            return
        }
        const firstUrl = filesModel.get(0).url
        const targets = jobController.availableTargets(firstUrl)
        targetFormats = targets
        selectedTargetFormat = targets.length > 0 ? targets[0] : ""
        previewSummary = jobController.previewFile(firstUrl).split("\n").slice(0, 4).join("  •  ")
    }

    function addFiles(urls) {
        for (let i = 0; i < urls.length; ++i) {
            const url = urls[i].toString()
            let duplicate = false
            for (let j = 0; j < filesModel.count; ++j) {
                if (filesModel.get(j).url === url) { duplicate = true; break }
            }
            if (!duplicate)
                filesModel.append({ url: url, name: decodeURIComponent(url.split("/").pop()) })
        }
        refreshTargets()
        statusMessage = filesModel.count + " file" + (filesModel.count === 1 ? "" : "s") + " ready"
    }

    function chooseOperation(operation) {
        if (!operation.supported) {
            statusMessage = operation.name + " unavailable — " + operation.provider
            return
        }
        selectedOperation = operation.name
        statusMessage = operation.name + " selected"
    }

    function selectedUrls() {
        let urls = []
        for (let i = 0; i < filesModel.count; ++i) urls.push(filesModel.get(i).url)
        return urls
    }

    function runSelectedOperation() {
        if (filesModel.count === 0) {
            statusMessage = "Select at least one file first"
            return
        }
        if (!jobController.operationSupported(selectedOperation)) {
            statusMessage = selectedOperation + " unavailable — " + jobController.operationProvider(selectedOperation)
            return
        }
        if (selectedOperation === "Convert" && selectedTargetFormat.length > 0) {
            jobController.runConvert(filesModel.get(0).url, selectedTargetFormat)
            statusMessage = "Converting to ." + selectedTargetFormat
            return
        }
        jobController.runOperation(selectedOperation, selectedUrls())
        statusMessage = "Starting " + selectedOperation.toLowerCase() + " job"
    }

    Rectangle {
        id: backdrop
        anchors.fill: parent
        radius: 24
        color: shell.panelColor
        border.color: shell.panelBorder
        border.width: 1
        focus: true

        Component.onCompleted: forceActiveFocus()

        Keys.onEscapePressed: {
            if (jobController.state === "running") {
                jobController.cancelJob()
                shell.statusMessage = "Job cancelled"
            } else if (filesModel.count > 0) {
                filesModel.clear()
                shell.refreshTargets()
                shell.statusMessage = "Selection cleared"
            } else {
                Qt.quit()
            }
        }
        Keys.onPressed: function(event) {
            if (event.key >= Qt.Key_1 && event.key <= Qt.Key_8) {
                const idx = event.key - Qt.Key_1
                if (idx < shell.operations.length) {
                    shell.chooseOperation(shell.operations[idx])
                    event.accepted = true
                }
            } else if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter) {
                shell.runSelectedOperation()
                event.accepted = true
            }
        }

        DropArea {
            anchors.fill: parent
            onDropped: function(drop) {
                if (drop.hasUrls) shell.addFiles(drop.urls)
            }
        }

        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 24
            spacing: 10

            RowLayout {
                Layout.fillWidth: true
                spacing: 10
                Label { text: "OMNIFORM"; color: "white"; font.pixelSize: 20; font.bold: true }
                Label { text: "desktop shell"; color: "#9ba9b8"; font.pixelSize: 12; Layout.alignment: Qt.AlignBottom }
                Item { Layout.fillWidth: true }
                Label { text: "Esc " + (filesModel.count > 0 ? "clear" : "quit"); color: "#8392a3"; font.pixelSize: 11 }
            }

            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                Layout.minimumHeight: 390

                Rectangle {
                    anchors.centerIn: parent
                    width: Math.min(parent.width, parent.height) - 40
                    height: width
                    radius: width / 2
                    color: "#263342"
                    border.color: "#506176"
                    border.width: 1

                    Repeater {
                        model: shell.operations
                        delegate: Rectangle {
                            required property var modelData
                            required property int index
                            property real angle: (index / shell.operations.length) * 2 * Math.PI - Math.PI / 2
                            property real orbit: (parent.width / 2) - 54
                            width: 106
                            height: 58
                            radius: 12
                            x: parent.width / 2 + orbit * Math.cos(angle) - width / 2
                            y: parent.height / 2 + orbit * Math.sin(angle) - height / 2
                            opacity: modelData.supported ? 1.0 : 0.48
                            color: shell.selectedOperation === modelData.name ? shell.accent : "#344354"
                            border.color: modelData.supported ? (shell.selectedOperation === modelData.name ? "#f2b078" : "#617286") : "#4a5663"
                            border.width: 1

                            Column {
                                anchors.centerIn: parent
                                spacing: 1
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.icon; color: "white"; font.pixelSize: 18 }
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.name; color: "white"; font.pixelSize: 11; font.bold: true }
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.supported ? "ready" : "unavailable"; color: modelData.supported ? "#9de0aa" : "#e0a0a0"; font.pixelSize: 8 }
                            }
                            MouseArea {
                                anchors.fill: parent
                                hoverEnabled: true
                                enabled: modelData.supported
                                onClicked: shell.chooseOperation(modelData)
                                onEntered: shell.statusMessage = modelData.hint
                                onExited: shell.statusMessage = shell.selectedOperation + " selected"
                            }
                        }
                    }

                    Rectangle {
                        anchors.centerIn: parent
                        width: 170
                        height: 170
                        radius: width / 2
                        color: "#17202a"
                        border.color: shell.accent
                        border.width: 2
                        Column {
                            anchors.centerIn: parent
                            spacing: 5
                            Label { anchors.horizontalCenter: parent.horizontalCenter; text: "◎"; color: shell.accent; font.pixelSize: 34 }
                            Label { anchors.horizontalCenter: parent.horizontalCenter; text: shell.selectedOperation; color: "white"; font.pixelSize: 15; font.bold: true }
                            Label { anchors.horizontalCenter: parent.horizontalCenter; text: filesModel.count === 0 ? "Drop files" : filesModel.count + " selected"; color: "#aebaca"; font.pixelSize: 11 }
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 92
                radius: 12
                color: "#222d3a"
                border.color: shell.panelBorder
                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 12
                    Label { text: filesModel.count === 0 ? "＋" : "▣"; color: shell.accent; font.pixelSize: 26 }
                    ColumnLayout {
                        Layout.fillWidth: true
                        spacing: 3
                        Label { text: filesModel.count === 0 ? "Drop files anywhere in the shell" : "Files ready for " + shell.selectedOperation; color: "white"; font.pixelSize: 13 }
                        Label { text: shell.statusMessage; color: "#9ba9b8"; font.pixelSize: 11; elide: Text.ElideRight; Layout.fillWidth: true }
                    }
                    CheckBox {
                        text: "Auto-rename"
                        checked: jobController.autoRename
                        onToggled: jobController.autoRename = checked
                        Accessible.name: "Auto-rename colliding output files"
                    }
                    Button {
                        text: "Providers"
                        onClicked: {
                            jobController.refreshProviders()
                            shell.statusMessage = jobController.doctorSummary.split("\n").slice(0, 2).join(" | ")
                        }
                        Accessible.name: "Check local provider availability"
                    }
                    Button {
                        text: "AI"
                        onClicked: aiDialog.open()
                        Accessible.name: "Open local AI models and remote provider settings"
                    }
                    Popup {
                        id: aiDialog
                        modal: true
                        focus: true
                        width: 520
                        height: 360
                        anchors.centerIn: Overlay.overlay
                        property string modelsText: ""
                        property string providersText: ""
                        property string runtimesText: ""
                        onOpened: {
                            modelsText = jobController.aiModelsSummary()
                            providersText = jobController.aiProvidersSummary()
                            runtimesText = jobController.aiRuntimesSummary()
                        }
                        background: Rectangle { color: "#1b2430"; border.color: "#435266"; radius: 12 }
                        ColumnLayout {
                            anchors.fill: parent
                            anchors.margins: 12
                            spacing: 8
                            RowLayout {
                                Layout.fillWidth: true
                                Label { text: "Local AI & User-Owned Providers (Offline-First)"; color: "white"; font.bold: true; Layout.fillWidth: true }
                                Button { text: "Refresh"; onClicked: aiDialog.opened() }
                                Button { text: "Close"; onClicked: aiDialog.close() }
                            }
                            ScrollView {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                TextArea {
                                    readOnly: true
                                    color: "#dbe4ed"
                                    background: Rectangle { color: "#131a23"; radius: 6 }
                                    font.pixelSize: 10
                                    text: "RUNTIMES:\n" + (aiDialog.runtimesText || "(unavailable)") +
                                          "\n\nPROVIDERS:\n" + (aiDialog.providersText || "(none configured)") +
                                          "\n\nLOCAL CATALOG:\n" + (aiDialog.modelsText || "(unavailable)")
                                }
                            }
                        }
                    }
                    Button {
                        text: "Clear"
                        visible: filesModel.count > 0
                        onClicked: { filesModel.clear(); shell.refreshTargets(); shell.statusMessage = "Selection cleared" }
                    }
                    Button {
                        text: "Retry"
                        visible: jobController.state === "failed" || jobController.state === "cancelled"
                        onClicked: { jobController.retryLastJob(); shell.statusMessage = "Retrying last job" }
                        Accessible.name: "Retry failed or cancelled job"
                    }
                    Button {
                        text: "Cancel"
                        visible: jobController.state === "running" || jobController.state === "queued"
                        onClicked: { jobController.cancelJob(); shell.statusMessage = "Job cancelled" }
                    }
                    Button {
                        text: "Run"
                        enabled: filesModel.count > 0 && jobController.operationSupported(shell.selectedOperation) && jobController.state !== "running" && jobController.state !== "queued"
                        onClicked: shell.runSelectedOperation()
                    }
                }
            }

            RowLayout {
                Layout.fillWidth: true
                spacing: 6
                visible: filesModel.count > 0 && shell.selectedOperation === "Convert" && shell.targetFormats.length > 0
                Label { text: "Target:"; color: "#9ba9b8"; font.pixelSize: 11 }
                Repeater {
                    model: shell.targetFormats
                    delegate: Rectangle {
                        required property string modelData
                        width: 58
                        height: 24
                        radius: 6
                        color: shell.selectedTargetFormat === modelData ? shell.accent : "#303e4d"
                        border.color: shell.selectedTargetFormat === modelData ? "#f2b078" : "#4b5b6e"
                        Label {
                            anchors.centerIn: parent
                            text: "." + parent.modelData
                            color: "white"
                            font.pixelSize: 11
                            font.bold: shell.selectedTargetFormat === parent.modelData
                        }
                        MouseArea {
                            anchors.fill: parent
                            onClicked: {
                                shell.selectedTargetFormat = parent.modelData
                                shell.statusMessage = "Target set to ." + parent.modelData
                            }
                        }
                    }
                }
                Item { Layout.fillWidth: true }
            }

            ListView {
                Layout.fillWidth: true
                Layout.preferredHeight: Math.min(72, contentHeight)
                visible: filesModel.count > 0
                model: filesModel
                orientation: ListView.Horizontal
                spacing: 8
                clip: true
                delegate: Rectangle {
                    required property string name
                    width: 150
                    height: 30
                    radius: 6
                    color: "#303e4d"
                    Label { anchors.fill: parent; anchors.margins: 8; text: parent.name; color: "#dbe4ed"; font.pixelSize: 11; elide: Text.ElideMiddle; verticalAlignment: Text.AlignVCenter }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                Layout.preferredHeight: 128
                radius: 12
                color: "#17212b"
                border.color: shell.panelBorder
                ColumnLayout {
                    anchors.fill: parent
                    anchors.margins: 12
                    spacing: 5
                    RowLayout {
                        Layout.fillWidth: true
                        Label { text: "LOCAL JOB"; color: "#9ba9b8"; font.pixelSize: 10; font.bold: true }
                        Label { text: jobController.state.toUpperCase(); color: jobController.state === "succeeded" ? "#9de0aa" : (jobController.state === "failed" || jobController.state === "unavailable" ? "#e0a0a0" : shell.accent); font.pixelSize: 11; font.bold: true }
                        Item { Layout.fillWidth: true }
                        Label { text: jobController.progress + "%"; color: "white"; font.pixelSize: 11 }
                    }
                    ProgressBar { Layout.fillWidth: true; from: 0; to: 100; value: jobController.progress }
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 10
                        Image {
                            id: previewThumb
                            Layout.preferredWidth: 44
                            Layout.preferredHeight: 44
                            fillMode: Image.PreserveAspectFit
                            asynchronous: true
                            visible: filesModel.count > 0 && /\.(png|jpe?g|gif|bmp|webp|svg)$/i.test(filesModel.get(0).url)
                            source: visible ? filesModel.get(0).url : ""
                            Accessible.name: "Selected image preview"
                        }
                        Label {
                            Layout.fillWidth: true
                            text: jobController.error.trim().length > 0 ? jobController.error.trim() : (jobController.output.trim().length > 0 ? jobController.output.trim() : (shell.previewSummary.length > 0 ? shell.previewSummary : "No job has run yet"))
                            color: jobController.error.trim().length > 0 ? "#e0a0a0" : "#aebaca"
                            font.pixelSize: 10
                            wrapMode: Text.Wrap
                            maximumLineCount: 3
                            elide: Text.ElideRight
                        }
                    }
                    Label { Layout.fillWidth: true; text: "Provider: " + jobController.providerStatus + (jobController.history.length > 0 ? "  •  History (" + jobController.history.length + "): " + jobController.history[0] : ""); color: "#718294"; font.pixelSize: 9; elide: Text.ElideRight }
                }
            }
        }
    }
}

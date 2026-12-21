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
    property string statusMessage: "Drop files here to get started"
    readonly property color panelColor: "#1b2430"
    readonly property color panelBorder: "#435266"
    readonly property color accent: "#d98545"
    readonly property var operations: [
        { name: "Convert", icon: "⇄", hint: "Change format" },
        { name: "Compress", icon: "◌", hint: "Reduce size" },
        { name: "Resize", icon: "↗", hint: "Scale files" },
        { name: "Metadata", icon: "ⓘ", hint: "Inspect or clean" },
        { name: "Merge", icon: "⊕", hint: "Join files" },
        { name: "Extract", icon: "↓", hint: "Extract content" },
        { name: "Redact", icon: "▰", hint: "Remove sensitive data" },
        { name: "Crop", icon: "⌗", hint: "Trim content" }
    ]

    ListModel { id: filesModel }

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
        statusMessage = filesModel.count + " file" + (filesModel.count === 1 ? "" : "s") + " ready"
    }

    function chooseOperation(operation) {
        selectedOperation = operation.name
        statusMessage = operation.name + " selected"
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
            if (filesModel.count > 0) {
                filesModel.clear()
                shell.statusMessage = "Selection cleared"
            } else {
                Qt.quit()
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
                            color: shell.selectedOperation === modelData.name ? shell.accent : "#344354"
                            border.color: shell.selectedOperation === modelData.name ? "#f2b078" : "#617286"
                            border.width: 1

                            Column {
                                anchors.centerIn: parent
                                spacing: 1
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.icon; color: "white"; font.pixelSize: 18 }
                                Label { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.name; color: "white"; font.pixelSize: 11; font.bold: true }
                            }
                            MouseArea {
                                anchors.fill: parent
                                hoverEnabled: true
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
                    Button {
                        text: "Clear"
                        visible: filesModel.count > 0
                        onClicked: { filesModel.clear(); shell.statusMessage = "Selection cleared" }
                    }
                }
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
        }
    }
}

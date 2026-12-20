import QtQuick
import QtQuick.Window
Window {
    width: 360; height: 360
    visible: true
    color: "transparent"
    flags: Qt.FramelessWindowHint
    Rectangle {
        anchors.fill: parent
        radius: width / 2
        color: "#283544"
        Text { anchors.centerIn: parent; text: coreVersion; color: "white" }
        DropArea {
            anchors.fill: parent
            onDropped: function(drop) { if (drop.hasUrls) status.text = drop.urls.length + " files received" }
        }
        Text { id: status; anchors.horizontalCenter: parent.horizontalCenter; y: 220; color: "white"; text: "Drop files to test" }
    }
    Item { anchors.fill: parent; focus: true; Keys.onEscapePressed: Qt.quit() }
}

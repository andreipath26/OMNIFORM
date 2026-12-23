import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Window
import QtQuick.Accessibility

ApplicationWindow {
    id: shell
    objectName: "omniformDesktopShell"
    width: 1280
 height: 800
 minimumWidth: 980
 minimumHeight: 620
    visible: true
 title: "OMNIFORM"
 color: shell.darkTheme ? "#111827" : "#f8fafc"
 palette.window: shell.darkTheme ? "#111827" : "#f8fafc"
 palette.windowText: shell.darkTheme ? "#f8fafc" : "#111827"
 palette.base: shell.darkTheme ? "#1f2937" : "#ffffff"
 palette.text: shell.darkTheme ? "#f8fafc" : "#111827"
 palette.button: shell.darkTheme ? "#243447" : "#e5e7eb"
 palette.buttonText: shell.darkTheme ? "#f8fafc" : "#111827"
 palette.highlight: shell.darkTheme ? "#2563eb" : "#3b82f6"
 palette.highlightedText: "#ffffff"
    property string activeView: "Dashboard"
    property string notice: "All operations run locally."
    property bool darkTheme: jobController.darkTheme
    property bool trayEnabled: jobController.trayEnabled
    property bool privacyMode: jobController.privacyMode
    property real dpiScale: Screen.devicePixelRatio
    property var cropRect: ({x: 0, y: 0, width: 100, height: 100})
    property var redactionRects: []
    property var imageUndo: []
 property var imageRedo: []
    property real mediaPosition: 0
 property real mediaDuration: 120
    property int documentPage: 1
 property int documentPages: 4
    property string previewSource: ""
    property var metadata: ({Title: "Untitled", Author: "", Description: ""})
    property var workflowNodes: ["Input", "Transform", "Output"]
    property var workflowEdges: ["Input â Transform", "Transform â Output"]
    property string inputPath: ""
    property string workflowPath: "omniform-workflow.json"
    property string pluginManifestPath: ""
    property bool radialMenuOpen: false
    onClosing: function(close) {
        if (applicationLifecycle.shouldHideOnClose()) {
            close.accepted = false
            applicationLifecycle.hideWindow()
        } else {
            close.accepted = false
            applicationLifecycle.requestQuit()
        }
    }
    property string pluginStatus: ""

    // Files can be dropped anywhere on the shell.  Keep the path in the same
    // state used by the editor and preview pages so drag-and-drop does not
    // create a separate, untracked input path.
    DropArea {
        objectName: "fileDropArea"
        anchors.fill: parent
        z: 1000
        onEntered: function(drag) {
            if (drag.hasUrls)
                drag.accepted = true
        }
        onDropped: function(drop) {
            if (!drop.hasUrls || drop.urls.length === 0)
                return
            var dropped = drop.urls[0].toLocalFile()
            if (!dropped.length)
                return
            shell.inputPath = dropped
            shell.documentPage = 1
            shell.loadPreview()
            shell.activate("Editor")
            drop.acceptProposedAction()
        }
    }

    function activate(view) { activeView = view }
    function imageState() { return {cropRect: cropRect, redactionRects: redactionRects} }
    function restoreImageState(serialized) {
        var state = JSON.parse(serialized)
        cropRect = state.cropRect
        redactionRects = state.redactionRects || []
    }
    function saveImageState() { imageUndo = imageUndo.concat([JSON.stringify(imageState())])
 imageRedo = [] }
    function undoImage() { if (imageUndo.length) { imageRedo = imageRedo.concat([JSON.stringify(imageState())])
 restoreImageState(imageUndo[imageUndo.length - 1])
 imageUndo = imageUndo.slice(0, -1) } }
    function redoImage() { if (imageRedo.length) { imageUndo = imageUndo.concat([JSON.stringify(imageState())])
 restoreImageState(imageRedo[imageRedo.length - 1])
 imageRedo = imageRedo.slice(0, -1) } }
    function setMetadata(key, value) { var next = Object.assign({}, metadata)
 next[key] = value
 metadata = next }
    function rebuildWorkflowEdges() {
        var next = []
        for (var i = 1; i < workflowNodes.length; ++i)
            next.push(workflowNodes[i - 1] + " â " + workflowNodes[i])
        workflowEdges = next
    }
    function runEditorOperation(operation) {
        if (!inputPath.trim()) { notice = "Choose an input path before editing"
 return }
        jobController.runOperation(operation, [inputPath])
    }

    Component.onCompleted: {
        if (jobController.firstRun)
            onboarding.open()
    }

    Dialog {
        id: onboarding
        objectName: "firstRunOnboarding"
        modal: true
        title: "Welcome to OMNIFORM"
        width: Math.min(620, shell.width - 80)
        standardButtons: Dialog.Ok
        onAccepted: jobController.completeOnboarding()
        ColumnLayout {
            width: parent.width
            spacing: 12
            Label { text: "Local-first file tools for everyday work"
                font.pixelSize: 20; font.bold: true }
            Label { text: "OMNIFORM processes files locally by default. Optional providers are detected on your machine and are never silently installed or used."
                wrapMode: Text.WordWrap; Layout.fillWidth: true }
            Label { text: jobController.privacyExplanation()
                wrapMode: Text.WordWrap; Layout.fillWidth: true; opacity: .8 }
            Label { text: "Dependency guidance"
                font.bold: true }
            Label { text: jobController.onboardingSummary
                wrapMode: Text.WordWrap; Layout.fillWidth: true; opacity: .75 }
            Button { text: "Check optional providers"
                onClicked: shell.notice = jobController.dependencyGuidance() }
            Label { text: shell.notice
                wrapMode: Text.WordWrap; Layout.fillWidth: true; opacity: .8 }
        }
    }

    Shortcut {
        sequence: "Ctrl+Space"
        onActivated: {
            radialMenu.open()
            radialMenu.forceActiveFocus()
        }
    }

    Popup {
        id: radialMenu
        objectName: "contextualRadialMenu"
        x: (shell.width - width) / 2
        y: (shell.height - height) / 2
        width: 430
        height: 430
        modal: true
        focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        onOpened: shell.radialMenuOpen = true
        onClosed: shell.radialMenuOpen = false
        background: Rectangle {
            radius: width / 2
            color: shell.darkTheme ? "#172033" : "#ffffff"
            border.color: shell.darkTheme ? "#55d6be" : "#2563eb"
            border.width: 2
            opacity: 0.98
        }
        contentItem: Item {
            id: radialContent
            focus: true
            Keys.onPressed: function(event) {
                if (event.key === Qt.Key_Escape) {
                    radialMenu.close()
                    event.accepted = true
                }
            }
            Rectangle {
                anchors.centerIn: parent
                width: 116
                height: 116
                radius: 58
                color: shell.darkTheme ? "#243447" : "#e5e7eb"
                border.color: shell.darkTheme ? "#55d6be" : "#2563eb"
                Text {
                    anchors.centerIn: parent
                    text: "OMNI"
                    font.bold: true
                    color: shell.darkTheme ? "#f8fafc" : "#111827"
                }
            }
            Repeater {
                model: [
                    {label: "Editor", view: "Editor"},
                    {label: "Preview", view: "Preview"},
                    {label: "Workflows", view: "Workflows"},
                    {label: "Plugins", view: "Plugins"},
                    {label: "History", view: "History"},
                    {label: "Settings", view: "Settings"}
                ]
                delegate: Button {
                    required property var modelData
                    objectName: "radialAction" + modelData.view
                    Accessible.name: modelData.label + " view"
                    text: modelData.label
                    width: 112
                    height: 42
                    x: radialContent.width / 2 - width / 2 + Math.cos((index - 1) * Math.PI / 3) * 145
                    y: radialContent.height / 2 - height / 2 + Math.sin((index - 1) * Math.PI / 3) * 145
                    onClicked: {
                        shell.activate(modelData.view)
                        radialMenu.close()
                    }
                }
            }
        }
    }

    Dialog {
        id: pluginApprovalDialog
        objectName: "pluginApprovalDialog"
        modal: true
        title: "Approve plugin permissions"
        standardButtons: Dialog.Ok | Dialog.Cancel
        onAccepted: shell.notice = jobController.installPlugin(shell.pluginManifestPath)
        ColumnLayout {
            width: parent.width
            Label { text: shell.pluginStatus; wrapMode: Text.WordWrap; Layout.fillWidth: true }
            Label { text: "Installation will use only the permissions shown above."; wrapMode: Text.WordWrap; Layout.fillWidth: true; opacity: .8 }
        }
    }
    function loadPreview() {
        if (!inputPath.trim()) {
            documentPages = 1
            previewSource = ""
            return
        }
        documentPages = jobController.previewPageCount(inputPath)
        documentPage = Math.max(1, Math.min(documentPage, documentPages))
        previewSource = jobController.previewSource(inputPath, documentPage)
    }

    header: ToolBar { RowLayout { anchors.fill: parent
 anchors.leftMargin: 16
 anchors.rightMargin: 16
        Label { text: "OMNIFORM"
 font.bold: true
 font.pixelSize: 17 }
 Label { text: "Desktop editor"
 opacity: .6 }
 Item { Layout.fillWidth: true }
        Label { text: "DPI %1Ã".arg(shell.dpiScale.toFixed(2))
 opacity: .6 }
 Button { text: shell.darkTheme ? "Light" : "Dark"
 onClicked: jobController.darkTheme = !jobController.darkTheme }
 Button { objectName: "radialMenuButton"; text: "Radial menu"
 onClicked: { radialMenu.open(); radialMenu.forceActiveFocus() } }
 Button { text: "Refresh"
 onClicked: jobController.refreshProviders() }
    } }
    RowLayout { anchors.fill: parent
 spacing: 0
        Frame { Layout.fillHeight: true
 Layout.preferredWidth: 205
 padding: 10
 ColumnLayout { anchors.fill: parent
 spacing: 3
            Label { text: "WORKSPACE"
 opacity: .6
 font.pixelSize: 11
 Layout.bottomMargin: 5 }
            Repeater { model: ["Dashboard", "Editor", "Preview", "Workflows", "Plugins", "History", "Settings"]
 delegate: Button { required property string modelData
 text: modelData
 Layout.fillWidth: true
 highlighted: shell.activeView === modelData
 onClicked: shell.activate(modelData) } }
            Item { Layout.fillHeight: true }
 CheckBox { text: "System tray"
 checked: shell.trayEnabled
 onToggled: jobController.trayEnabled = checked }
            Label { text: shell.privacyMode ? "â PRIVATE / LOCAL" : "â privacy mode off"
 color: shell.privacyMode ? "#20B981" : "#d97706"
 font.bold: true
 font.pixelSize: 10 }
            Label { text: "No file upload without approval"
 wrapMode: Text.WordWrap
 opacity: .65
 font.pixelSize: 10
 Layout.fillWidth: true }
        } }
        StackLayout { id: pages
 Layout.fillWidth: true
 Layout.fillHeight: true
 currentIndex: ["Dashboard", "Editor", "Preview", "Workflows", "Plugins", "History", "Settings"].indexOf(shell.activeView)
            Page { objectName: "dashboardPage"
 padding: 28
 ColumnLayout { anchors.fill: parent
 spacing: 16
                Label { text: "Dashboard"
 font.pixelSize: 27
 font.bold: true }
 Label { text: "Local editing, preview, and workflow composition."
 opacity: .7 }
                RowLayout { Layout.fillWidth: true
 StatCard { label: "Jobs"
 value: jobController.history.length }
 StatCard { label: "Queue"
 value: jobController.state }
 StatCard { label: "Timeline"
 value: "%1s".arg(shell.mediaPosition.toFixed(1)) }
 StatCard { label: "Privacy"
 value: shell.privacyMode ? "Local" : "Review" } }
                Frame { Layout.fillWidth: true
 Layout.fillHeight: true
 ColumnLayout { anchors.fill: parent
 anchors.margins: 18
 Label { text: "Editor quick start"
 font.pixelSize: 18
 font.bold: true }
 Label { text: "Every edit is previewable
 image edits support undo/redo before execution."
 wrapMode: Text.WordWrap
 Layout.fillWidth: true
 opacity: .75 }
 RowLayout { Button { text: "Image editor"
 onClicked: shell.activate("Editor") }
 Button { text: "Media timeline"
 onClicked: { shell.activate("Editor"); editor.editorMode = "Media" } }
 Button { text: "Document preview"
 onClicked: shell.activate("Preview") } }
 Item { Layout.fillHeight: true }
 Label { text: jobController.error.length ? jobController.error : shell.notice
 color: jobController.error.length ? "#dc4444" : "#20B981" } } }
            } }
            Page { id: editor
 objectName: "editorPage"
 property string editorMode: "Image"
 padding: 22
 ColumnLayout { anchors.fill: parent
 spacing: 10
                RowLayout { Label { text: "Interactive editor"
 font.pixelSize: 25
 font.bold: true }
 Item { Layout.fillWidth: true }
 TextField { objectName: "editorInputPath"
 Layout.preferredWidth: 310
 placeholderText: "Input file path"
 text: shell.inputPath
 onEditingFinished: { shell.inputPath = text; shell.documentPage = 1; shell.loadPreview() } }
 ComboBox { model: ["Image", "Media", "Metadata"]
 currentIndex: ["Image", "Media", "Metadata"].indexOf(editor.editorMode)
 onActivated: editor.editorMode = currentText } }
                StackLayout { Layout.fillWidth: true
 Layout.fillHeight: true
 currentIndex: ["Image", "Media", "Metadata"].indexOf(editor.editorMode)
                    Page { objectName: "imageEditorPage"
 RowLayout { anchors.fill: parent
 Frame { Layout.fillWidth: true
 Layout.fillHeight: true
 ColumnLayout { anchors.fill: parent
 anchors.margins: 14
 Label { text: "Image canvas Â· crop and redact"
 font.bold: true
 font.pixelSize: 17 }
 Rectangle { Layout.fillWidth: true
 Layout.fillHeight: true
 color: "#18212b"
 border.color: "#4a90e2"
 MouseArea { anchors.fill: parent
  enabled: shell.inputPath.length > 0
  onPressed: function(mouse) {
   var x = Math.max(0, Math.min(100, mouse.x / width * 100))
   var y = Math.max(0, Math.min(100, mouse.y / height * 100))
   shell.saveImageState()
   shell.cropRect = ({x: x, y: y, width: Math.min(25, 100 - x), height: Math.min(18, 100 - y)})
  }
  onPositionChanged: function(mouse) {
   if (!(mouse.buttons & Qt.LeftButton)) return
   var right = Math.max(0, Math.min(100, mouse.x / width * 100))
   var bottom = Math.max(0, Math.min(100, mouse.y / height * 100))
   var r = Object.assign({}, shell.cropRect)
   r.width = Math.max(1, right - r.x)
   r.height = Math.max(1, bottom - r.y)
   shell.cropRect = r
  }
 }
 Rectangle { x: parent.width * shell.cropRect.x / 100
 y: parent.height * shell.cropRect.y / 100
 width: parent.width * shell.cropRect.width / 100
 height: parent.height * shell.cropRect.height / 100
 color: "transparent"
 border.color: "#55d6be"
 border.width: 2 }
 Label { anchors.centerIn: parent
 text: shell.inputPath.length ? "Editing %1".arg(shell.inputPath) : "Enter an input path to edit"
 horizontalAlignment: Text.AlignHCenter
 color: "#b8c5d1" } }
 RowLayout { Button { text: "Undo"
 enabled: shell.imageUndo.length > 0
 onClicked: shell.undoImage() }
 Button { text: "Redo"
 enabled: shell.imageRedo.length > 0
 onClicked: shell.redoImage() }
 Button { text: "Add redaction"
 enabled: shell.inputPath.length > 0
 onClicked: { shell.saveImageState()
 var redaction = ({x: 20, y: 20, width: 25, height: 18})
 shell.redactionRects = shell.redactionRects.concat([redaction])
 shell.cropRect = redaction
 shell.runEditorOperation("ImageRedact") } }
 Button { text: "Apply crop"
 enabled: shell.inputPath.length > 0
 onClicked: { shell.saveImageState()
 shell.runEditorOperation("Crop") } } } } }
 Frame { Layout.preferredWidth: 280
 Layout.fillHeight: true
 ColumnLayout { anchors.fill: parent
 anchors.margins: 14
 Label { text: "Crop rectangle (%)"
 font.bold: true }
 SpinBox { from: 0
 to: 99
 value: shell.cropRect.x
 onValueChanged: { var r = Object.assign({}, shell.cropRect)
 r.x = value
 shell.cropRect = r } }
 SpinBox { from: 0
 to: 99
 value: shell.cropRect.y
 onValueChanged: { var r = Object.assign({}, shell.cropRect)
 r.y = value
 shell.cropRect = r } }
 SpinBox { from: 1
 to: 100
 value: shell.cropRect.width
 onValueChanged: { var r = Object.assign({}, shell.cropRect)
 r.width = value
 shell.cropRect = r } }
 SpinBox { from: 1
 to: 100
 value: shell.cropRect.height
 onValueChanged: { var r = Object.assign({}, shell.cropRect)
 r.height = value
 shell.cropRect = r } }
 Label { text: "Edits invoke the local provider and create a derived output."
 wrapMode: Text.WordWrap
 opacity: .7
 Layout.fillWidth: true }
 Item { Layout.fillHeight: true } } } } }
                    Page { objectName: "mediaEditorPage"
 ColumnLayout { anchors.fill: parent
 spacing: 12
 Label { text: "Media timeline"
 font.pixelSize: 18
 font.bold: true }
 Rectangle { Layout.fillWidth: true
 height: 100
 color: "#18212b"
 Repeater { model: 48
 delegate: Rectangle { required property int index
 width: 4
 height: 18 + ((index * 37) % 70)
 x: index * (parent.width / 48)
 y: (100 - height) / 2
 color: "#55d6be" } } }
 Timer { id: playbackTimer
 interval: 100
 repeat: true
 onTriggered: {
  shell.mediaPosition = Math.min(shell.mediaDuration, shell.mediaPosition + 0.1)
  if (shell.mediaPosition >= shell.mediaDuration) stop()
 } }
 Slider { id: timelineScrubber
 objectName: "timelineScrubber"
 Layout.fillWidth: true
 from: 0
 to: shell.mediaDuration
 Binding { target: timelineScrubber
 property: "value"
 value: shell.mediaPosition
 when: !timelineScrubber.pressed }
 onMoved: shell.mediaPosition = value }
 RowLayout { Label { text: "%1 / %2 seconds".arg(shell.mediaPosition.toFixed(1)).arg(shell.mediaDuration) }
 Item { Layout.fillWidth: true }
 Button { text: playbackTimer.running ? "Pause" : "Play"
 onClicked: playbackTimer.running ? playbackTimer.stop() : playbackTimer.start() }
 Button { text: "Trim at playhead"
 enabled: shell.inputPath.length > 0
 onClicked: shell.runEditorOperation("Trim") }
 Button { text: "Normalize audio"
 enabled: shell.inputPath.length > 0
 onClicked: shell.runEditorOperation("Normalize") } }
 Frame { Layout.fillWidth: true
 Layout.fillHeight: true
 ColumnLayout { anchors.fill: parent
 anchors.margins: 14
 Label { text: shell.inputPath.length ? "Provider output: %1".arg(jobController.output || "running") : "Enter an input path above"
 font.bold: true }
 Label { text: jobController.error.length ? jobController.error : shell.notice
 wrapMode: Text.WordWrap
 Layout.fillWidth: true } } } } }
                    Page { objectName: "metadataEditorPage"
 ColumnLayout { anchors.fill: parent
 spacing: 12
 Label { text: "Metadata editor"
 font.pixelSize: 18
 font.bold: true }
 Repeater { model: ["Title", "Author", "Description"]
 delegate: RowLayout { required property string modelData
 Layout.fillWidth: true
 Label { text: modelData
 Layout.preferredWidth: 130 }
 TextField { Layout.fillWidth: true
 text: shell.metadata[modelData] || ""
 onEditingFinished: shell.setMetadata(modelData, text) }
 Button { text: "Clear"
 onClicked: shell.setMetadata(modelData, "") } } }
 Item { Layout.fillHeight: true }
 Button { text: "Save metadata changes"
 enabled: shell.inputPath.length > 0
 onClicked: shell.notice = jobController.saveMetadata(shell.inputPath, shell.metadata.Title || "", shell.metadata.Author || "", shell.metadata.Description || "") } } }
                }
            } }
            Page { objectName: "previewPage"
 padding: 22
 ColumnLayout { anchors.fill: parent
 spacing: 10
 RowLayout { Label { text: "Multi-page preview"
 font.pixelSize: 25
 font.bold: true }
 Item { Layout.fillWidth: true }
 TextField { Layout.preferredWidth: 310
 text: shell.inputPath
 placeholderText: "PDF or document path"
 onEditingFinished: { shell.inputPath = text; shell.documentPage = 1; shell.loadPreview() } }
 Label { text: "Page %1 of %2".arg(shell.documentPage).arg(shell.documentPages)
 opacity: .7 } }
 RowLayout { Layout.fillWidth: true
 Layout.fillHeight: true
 ListView { Layout.preferredWidth: 170
 Layout.fillHeight: true
 model: shell.documentPages
 spacing: 8
 delegate: Button { required property int modelData
 width: parent.width
 text: "Page %1".arg(modelData)
 highlighted: shell.documentPage === modelData
 onClicked: { shell.documentPage = modelData; shell.previewSource = jobController.previewSource(shell.inputPath, shell.documentPage) } }
 }
 Frame { Layout.fillWidth: true
 Layout.fillHeight: true
 ColumnLayout { anchors.fill: parent
 anchors.margins: 18
 Label { text: shell.inputPath.length ? "%1\nKind: %2\nPages: %3".arg(jobController.previewFile(shell.inputPath)).arg(jobController.previewKind(shell.inputPath)).arg(shell.documentPages) : "Enter a document path"
 font.bold: true
 wrapMode: Text.WordWrap
 Layout.fillWidth: true }
 Rectangle { Layout.fillWidth: true
 Layout.fillHeight: true
 color: "white"
 border.color: "#9ca3af"
 Image { anchors.fill: parent
 anchors.margins: 8
 source: shell.previewSource
 fillMode: Image.PreserveAspectFit
 asynchronous: true
 smooth: true
 visible: source.length > 0 }
 Label { anchors.centerIn: parent
 visible: !shell.previewSource.length
 text: shell.inputPath.length ? "Preview unavailable\nInstall the required local renderer for this file type." : "Choose an image, PDF, or document"
 color: "#4b5563"
 horizontalAlignment: Text.AlignHCenter } }
 RowLayout { Button { text: "Previous"
 enabled: shell.documentPage > 1
 onClicked: { shell.documentPage--; shell.previewSource = jobController.previewSource(shell.inputPath, shell.documentPage) } }
 Button { text: "Next"
 enabled: shell.documentPage < shell.documentPages
 onClicked: { shell.documentPage++; shell.previewSource = jobController.previewSource(shell.inputPath, shell.documentPage) } }
 Item { Layout.fillWidth: true }
 Button { text: "Redact"
 enabled: shell.inputPath.length > 0
 onClicked: shell.runEditorOperation("Redact") }
 Button { text: "OCR"
 enabled: shell.inputPath.toLowerCase().endsWith(".pdf")
 onClicked: shell.notice = jobController.runPdfCommand(["ocr", shell.inputPath, shell.inputPath + ".ocr"]) }
 Button { text: "Validate PDF/A"
 enabled: shell.inputPath.toLowerCase().endsWith(".pdf")
 onClicked: shell.notice = jobController.runPdfCommand(["validate-pdfa", shell.inputPath]) }
 Button { text: "Inspect"
 enabled: shell.inputPath.length > 0
 onClicked: { shell.notice = jobController.previewFile(shell.inputPath); shell.loadPreview() } } } } } } }
            Page { objectName: "workflowPage"
 padding: 22
 ColumnLayout { anchors.fill: parent
 spacing: 12
 RowLayout { Label { text: "Workflow DAG editor"
 font.pixelSize: 25
 font.bold: true }
 Item { Layout.fillWidth: true }
 TextField { Layout.preferredWidth: 240
 text: shell.workflowPath
 placeholderText: "Workflow JSON path"
 onEditingFinished: shell.workflowPath = text }
 Label { text: "Schema v2"
 color: "#20B981" } }
 RowLayout { Layout.fillWidth: true
 Layout.fillHeight: true
 Frame { Layout.fillWidth: true
 Layout.fillHeight: true
 ColumnLayout { anchors.fill: parent
 anchors.margins: 20
 Repeater { model: shell.workflowNodes
 delegate: Rectangle { required property string modelData
 Layout.fillWidth: true
 height: 65
 radius: 5
 color: "#243447"
 border.color: "#55d6be"
 Label { anchors.centerIn: parent
 text: modelData
 color: "white"
 font.bold: true } } }
 Item { Layout.fillHeight: true }
 Label { text: shell.workflowEdges.join("\n")
 opacity: .75 } } }
 Frame { Layout.preferredWidth: 260
 Layout.fillHeight: true
 ColumnLayout { anchors.fill: parent
 anchors.margins: 14
 Label { text: "Graph actions"
 font.bold: true }
 Button { text: "Add transform"
 onClicked: { shell.workflowNodes = shell.workflowNodes.concat(["Transform %1".arg(shell.workflowNodes.length)]); shell.rebuildWorkflowEdges() } }
 Button { text: "Remove last node"
 enabled: shell.workflowNodes.length > 2
 onClicked: { shell.workflowNodes = shell.workflowNodes.slice(0, -1); shell.rebuildWorkflowEdges() } }
 Button { text: "Validate DAG"
 onClicked: shell.notice = jobController.validateWorkflow(shell.workflowNodes) }
 Button { text: "Save version"
 onClicked: shell.notice = jobController.saveWorkflowGraph(shell.workflowPath, shell.workflowNodes, shell.workflowEdges) }
 Button { text: "Add branch"
 enabled: shell.workflowNodes.length > 2
 onClicked: { var edge = shell.workflowNodes[0] + " â " + shell.workflowNodes[shell.workflowNodes.length - 1]; if (shell.workflowEdges.indexOf(edge) < 0) shell.workflowEdges = shell.workflowEdges.concat([edge]) } }
 Button { text: "Migrate existing workflow"
 onClicked: shell.notice = jobController.migrateWorkflow(shell.workflowPath) }
 Item { Layout.fillHeight: true }
 Label { text: shell.notice
 wrapMode: Text.WordWrap
 opacity: .7 } } } } } }
            Page { objectName: "pluginPage"
 padding: 22
 ColumnLayout { anchors.fill: parent
 spacing: 12
 Label { text: "Plugin manager"
 font.pixelSize: 25
 font.bold: true }
 Label { text: "Plugins require explicit permissions and remain isolated from editor sessions."
 opacity: .7 }
 RowLayout { Layout.fillWidth: true
 TextField { Layout.fillWidth: true
 text: shell.pluginManifestPath
 placeholderText: "Plugin manifest JSON path"
 onEditingFinished: shell.pluginManifestPath = text }
 Button { text: "Review and approve"
 enabled: shell.pluginManifestPath.length > 0
 onClicked: { shell.pluginStatus = jobController.pluginCompatibility(shell.pluginManifestPath) + "\n" + jobController.pluginPermissions(shell.pluginManifestPath)
 pluginApprovalDialog.open() } }
 Button { text: "Install / upgrade"
 enabled: shell.pluginManifestPath.length > 0
 onClicked: shell.notice = jobController.upgradePlugin(shell.pluginManifestPath) }
 Button { text: "Discover"
 onClicked: shell.notice = jobController.discoverPlugins() }
 Button { text: "Refresh"
 onClicked: shell.notice = jobController.pluginsSummary() } }
 RowLayout { Layout.fillWidth: true
 TextField { id: pluginIdField; Layout.fillWidth: true; placeholderText: "Installed plugin id to remove" }
 Button { text: "Remove"
 enabled: pluginIdField.text.length > 0
 onClicked: shell.notice = jobController.removePlugin(pluginIdField.text) } }
 Frame { Layout.fillWidth: true
 Layout.fillHeight: true
 Label { anchors.centerIn: parent
 text: shell.notice.length ? shell.notice : jobController.pluginsSummary()
 wrapMode: Text.WordWrap
 width: parent.width - 30 } } } }
            Page { objectName: "historyPage"
 padding: 22
 ColumnLayout { anchors.fill: parent
 spacing: 12
 RowLayout { Label { text: "Persistent job history"
 font.pixelSize: 25
 font.bold: true }
 Item { Layout.fillWidth: true }
 Button { objectName: "clearHistory"; text: "Clear history"
 onClicked: shell.notice = jobController.clearHistory() } }
 Label { text: "Completed and started operations are retained locally on this machine."
 opacity: .7 }
 Frame { Layout.fillWidth: true
 Layout.fillHeight: true
 ListView { anchors.fill: parent
 anchors.margins: 14
 model: jobController.history
 spacing: 8
 delegate: Label { required property string modelData
 width: parent.width
 text: modelData
 elide: Text.ElideRight
 padding: 8
 background: Rectangle { color: shell.darkTheme ? "#1f2937" : "#e5e7eb"
 radius: 4 } } } } } }
            Page { objectName: "settingsPage"
 padding: 22
 ColumnLayout { anchors.fill: parent
 spacing: 12
 Label { text: "Settings & privacy"
 font.pixelSize: 25
 font.bold: true }
 Label { text: "Preferences are local and immediately reflected in the shell."
 opacity: .7 }
 CheckBox { objectName: "privacyMode"; text: "Privacy mode (block unapproved network access)"
 checked: jobController.privacyMode
 onToggled: jobController.privacyMode = checked }
 Button { text: "Explain privacy policy"
 onClicked: shell.notice = jobController.privacyExplanation() }
 CheckBox { objectName: "trayEnabled"; text: "Show system tray icon"
 checked: jobController.trayEnabled
 onToggled: jobController.trayEnabled = checked }
 CheckBox { text: "Dark theme"
 checked: shell.darkTheme
 onToggled: jobController.darkTheme = checked }
 CheckBox { text: "Auto-rename generated outputs"
 checked: jobController.autoRename
 onToggled: jobController.autoRename = checked }
 Frame { Layout.fillWidth: true
 Layout.fillHeight: true
 ColumnLayout { anchors.fill: parent
 anchors.margins: 14
 Label { text: "Display hooks"
 font.bold: true }
 Label { text: "Detected device pixel ratio: %1".arg(shell.dpiScale) }
 Label { text: "Qt window scaling handles monitor changes."
 opacity: .7 }
 Label { text: jobController.settingsMigrationStatus()
 wrapMode: Text.WordWrap
 Layout.fillWidth: true
 opacity: .7 }
 Label { text: shell.notice
 wrapMode: Text.WordWrap
 Layout.fillWidth: true
 opacity: .85 }
 Item { Layout.fillHeight: true }
 Button { text: "Run local capability check"
 onClicked: jobController.refreshProviders() } } } } }
        }
    }
    component StatCard: Frame { property string label: ""
 property string value: ""
 Layout.fillWidth: true
 ColumnLayout { anchors.fill: parent
 anchors.margins: 14
 Label { text: parent.parent.value
 font.bold: true
 font.pixelSize: 19 }
 Label { text: parent.parent.label
 opacity: .65
 font.pixelSize: 11 } } }
}
}

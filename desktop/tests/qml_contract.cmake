file(READ "${MAIN_QML}" qml)
foreach(contract IN ITEMS
    "Dashboard"
    "Interactive editor"
    "imageEditorPage"
    "mediaEditorPage"
    "metadataEditorPage"
    "timelineScrubber"
    "Multi-page preview"
    "workflowPage"
    "Plugin manager"
    "Persistent job history"
    "historyPage"
    "clearHistory"
    "Settings"
    "privacyMode"
    "trayEnabled"
    "dpiScale"
    "undoImage"
    "redoImage"
    "editorInputPath"
    "contextualRadialMenu"
    "radialMenuButton"
    "Ctrl+Space"
    "Accessible.name"
    "fileDropArea"
    "runEditorOperation"
    "editor.editorMode = \"Media\""
    "saveMetadata"
    "previewPageCount"
    "previewKind"
    "previewSource"
    "loadPreview"
    "playbackTimer"
    "Binding { target: timelineScrubber"
    "when: !timelineScrubber.pressed"
    "validateWorkflow"
    "saveWorkflow"
    "installPlugin"
    "pluginApprovalDialog"
    "Review and approve"
    "removePlugin"
    "pluginIdField"
    "rebuildWorkflowEdges"
    "applicationLifecycle"
    "shouldHideOnClose"
    "hideWindow"
    "requestQuit"
)
    string(FIND "${qml}" "${contract}" found)
    if(found EQUAL -1)
        message(FATAL_ERROR "Desktop QML contract missing: ${contract}")
    endif()
endforeach()

foreach(fake_handler IN ITEMS
    "Crop queued"
    "Media trim range updated"
    "Clip merge queued"
    "Metadata changes staged"
    "Workflow saving is not wired yet"
    "Plugin manifest picker opened"
)
    string(FIND "${qml}" "${fake_handler}" fake_found)
    if(NOT fake_found EQUAL -1)
        message(FATAL_ERROR "Status-only desktop handler remains: ${fake_handler}")
    endif()
endforeach()

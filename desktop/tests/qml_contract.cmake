file(READ "${MAIN_QML}" qml)
foreach(contract IN ITEMS
    "Dashboard"
    "History"
    "Queue"
    "Settings"
    "Workflows"
    "Plugins"
    "Schedules"
    "persistentJobsSummary"
    "pluginsSummary"
    "schedulesSummary"
    "clearPersistentJobs"
)
    string(FIND "${qml}" "${contract}" found)
    if(found EQUAL -1)
        message(FATAL_ERROR "Desktop QML contract missing: ${contract}")
    endif()
endforeach()

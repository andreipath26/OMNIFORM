cmake_minimum_required(VERSION 3.21)
project(OmniformDesktop LANGUAGES CXX)
include(CTest)
find_package(Qt6 REQUIRED COMPONENTS Quick QuickControls2)
qt_standard_project_setup()
qt_add_executable(omniform-spike main.cpp JobController.cpp JobController.h)
qt_add_resources(omniform-spike "qml" PREFIX "/" FILES Main.qml)
target_link_libraries(omniform-spike PRIVATE Qt6::Quick Qt6::QuickControls2)

add_executable(omniform-desktop-smoke-core smoke_core.cpp)

if(BUILD_TESTING)
    add_test(
        NAME omniform-desktop-qml-smoke
        COMMAND ${CMAKE_COMMAND} -E env
            QT_QPA_PLATFORM=offscreen
            OMNIFORM_SMOKE=1
            $<TARGET_FILE:omniform-spike>
            $<TARGET_FILE:omniform-desktop-smoke-core>
    )
    set_tests_properties(omniform-desktop-qml-smoke PROPERTIES
        TIMEOUT 20
        LABELS "desktop;qml;smoke"
    )
    add_test(
        NAME omniform-desktop-qprocess-arguments-smoke
        COMMAND $<TARGET_FILE:omniform-desktop-smoke-core>
            inspect
            "${CMAKE_CURRENT_SOURCE_DIR}/fixture with spaces.txt"
            "${CMAKE_CURRENT_SOURCE_DIR}/second-fixture.bin"
    )
    set_tests_properties(omniform-desktop-qprocess-arguments-smoke PROPERTIES
        LABELS "desktop;qprocess;smoke"
    )
endif()

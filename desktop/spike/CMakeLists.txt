cmake_minimum_required(VERSION 3.21)
project(OmniformDesktop LANGUAGES CXX)
include(CTest)
find_package(Qt6 REQUIRED COMPONENTS Quick QuickControls2)
qt_standard_project_setup()
qt_add_executable(omniform-spike main.cpp)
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
endif()

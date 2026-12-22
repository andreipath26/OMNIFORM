cmake_minimum_required(VERSION 3.21)
project(OmniformDesktop LANGUAGES CXX)
include(CTest)
find_package(Qt6 REQUIRED COMPONENTS Quick QuickControls2 Widgets)
if(APPLE)
    foreach(_tgt WrapOpenGL::WrapOpenGL Qt6::Gui Qt6::Quick Qt6::OpenGL)
        if(TARGET ${_tgt})
            get_target_property(_libs ${_tgt} INTERFACE_LINK_LIBRARIES)
            if(_libs)
                list(REMOVE_ITEM _libs "-framework AGL" "AGL")
                set_target_properties(${_tgt} PROPERTIES INTERFACE_LINK_LIBRARIES "${_libs}")
            endif()
            get_target_property(_opts ${_tgt} INTERFACE_LINK_OPTIONS)
            if(_opts)
                list(REMOVE_ITEM _opts "-framework AGL" "AGL")
                set_target_properties(${_tgt} PROPERTIES INTERFACE_LINK_OPTIONS "${_opts}")
            endif()
        endif()
    endforeach()
endif()
qt_standard_project_setup()
# Compatibility target only. Production sources and QML live in desktop/app;
# this target exists solely for older automation that still invokes the spike.
qt_add_executable(omniform-spike ../app/main.cpp ../app/JobController.cpp ../app/JobController.h
    ../app/DesktopLifecycle.cpp ../app/DesktopLifecycle.h)
qt_add_resources(omniform-spike "qml" PREFIX "/omniform" FILES ../app/Main.qml)
target_include_directories(omniform-spike PRIVATE ../app)
target_link_libraries(omniform-spike PRIVATE Qt6::Quick Qt6::QuickControls2 Qt6::Widgets)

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
    add_executable(omniform-desktop-controller-test controller_test.cpp ../app/JobController.cpp ../app/JobController.h)
    target_include_directories(omniform-desktop-controller-test PRIVATE ../app)
    target_link_libraries(omniform-desktop-controller-test PRIVATE Qt6::Core Qt6::Gui)
    add_test(
        NAME omniform-desktop-controller-test
        COMMAND $<TARGET_FILE:omniform-desktop-controller-test>
            $<TARGET_FILE:omniform-desktop-smoke-core>
    )
    set_tests_properties(omniform-desktop-controller-test PROPERTIES
        TIMEOUT 20
        LABELS "desktop;controller;unit"
    )
endif()

find_package(Qt6 REQUIRED COMPONENTS Widgets)

qt_add_executable(omniform-desktop
    main.cpp
    JobController.cpp
    JobController.h
    DesktopLifecycle.cpp
    DesktopLifecycle.h
)

qt_add_resources(omniform-desktop "desktop-qml"
    PREFIX "/omniform"
    FILES Main.qml
)

target_link_libraries(omniform-desktop PRIVATE Qt6::Core Qt6::Gui Qt6::Quick Qt6::QuickControls2 Qt6::Widgets)
target_include_directories(omniform-desktop PRIVATE ${CMAKE_CURRENT_SOURCE_DIR})

set_target_properties(omniform-desktop PROPERTIES
    OUTPUT_NAME omniform-desktop
    CXX_EXTENSIONS OFF
)

qt_add_executable(omniform-desktop
    main.cpp
    ../spike/JobController.cpp
    ../spike/JobController.h
)

qt_add_resources(omniform-desktop "desktop-qml"
    PREFIX "/omniform"
    FILES Main.qml
)

target_link_libraries(omniform-desktop PRIVATE Qt6::Core Qt6::Gui Qt6::Quick Qt6::QuickControls2)
target_include_directories(omniform-desktop PRIVATE ${CMAKE_CURRENT_SOURCE_DIR} ${CMAKE_CURRENT_SOURCE_DIR}/../spike)

set_target_properties(omniform-desktop PROPERTIES
    OUTPUT_NAME omniform-desktop
    CXX_EXTENSIONS OFF
)

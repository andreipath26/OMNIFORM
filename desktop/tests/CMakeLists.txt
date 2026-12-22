add_executable(omniform-desktop-smoke-core ../spike/smoke_core.cpp)

add_test(NAME omniform-desktop-production-qml-smoke
    COMMAND ${CMAKE_COMMAND} -E env
        QT_QPA_PLATFORM=offscreen
        OMNIFORM_SMOKE=1
        $<TARGET_FILE:omniform-desktop>
        $<TARGET_FILE:omniform-desktop-smoke-core>
)
set_tests_properties(omniform-desktop-production-qml-smoke PROPERTIES
    TIMEOUT 20 LABELS "desktop;qml;production;smoke"
)

add_executable(omniform-desktop-controller-test
    controller_test.cpp
    ../app/JobController.cpp
    ../app/JobController.h
)
target_link_libraries(omniform-desktop-controller-test PRIVATE Qt6::Core Qt6::Gui)
target_include_directories(omniform-desktop-controller-test PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../app)
add_test(NAME omniform-desktop-controller-contract
    COMMAND $<TARGET_FILE:omniform-desktop-controller-test>
        $<TARGET_FILE:omniform-desktop-smoke-core>
)
set_tests_properties(omniform-desktop-controller-contract PROPERTIES
    TIMEOUT 20 LABELS "desktop;controller;contract"
)

add_executable(omniform-desktop-lifecycle-test
    lifecycle_test.cpp
    ../app/DesktopLifecycle.cpp
    ../app/DesktopLifecycle.h
    ../app/JobController.cpp
    ../app/JobController.h
)
target_link_libraries(omniform-desktop-lifecycle-test PRIVATE Qt6::Core Qt6::Gui Qt6::Widgets)
target_include_directories(omniform-desktop-lifecycle-test PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../app)
add_test(NAME omniform-desktop-lifecycle-contract
    COMMAND ${CMAKE_COMMAND} -E env QT_QPA_PLATFORM=offscreen
        $<TARGET_FILE:omniform-desktop-lifecycle-test>
        $<TARGET_FILE:omniform-desktop-smoke-core>
)
set_tests_properties(omniform-desktop-lifecycle-contract PROPERTIES
    TIMEOUT 20 LABELS "desktop;lifecycle;tray;contract"
)

add_executable(omniform-desktop-process-safety-test
    process_safety_test.cpp
    ../app/JobController.cpp
    ../app/JobController.h
)
target_link_libraries(omniform-desktop-process-safety-test PRIVATE Qt6::Core Qt6::Gui)
target_include_directories(omniform-desktop-process-safety-test PRIVATE ${CMAKE_CURRENT_SOURCE_DIR}/../app)
add_test(NAME omniform-desktop-process-safety
    COMMAND $<TARGET_FILE:omniform-desktop-process-safety-test>
)
set_tests_properties(omniform-desktop-process-safety PROPERTIES
    TIMEOUT 10 LABELS "desktop;controller;process-safety"
)

add_test(NAME omniform-desktop-qml-contract
    COMMAND ${CMAKE_COMMAND} -DMAIN_QML=${CMAKE_CURRENT_SOURCE_DIR}/../app/Main.qml
        -P ${CMAKE_CURRENT_SOURCE_DIR}/qml_contract.cmake
)
set_tests_properties(omniform-desktop-qml-contract PROPERTIES
    LABELS "desktop;qml;contract"
)

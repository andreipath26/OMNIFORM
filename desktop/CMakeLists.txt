cmake_minimum_required(VERSION 3.21)
project(OmniformDesktop LANGUAGES CXX)

include(CTest)
find_package(Qt6 REQUIRED COMPONENTS Core Gui Widgets Quick QuickControls2)

qt_standard_project_setup()

# The production desktop shell lives in app/.  The spike remains a separately
# buildable compatibility target for downstream users that still invoke
# desktop/spike/CMakeLists.txt directly.
add_subdirectory(app)

if(BUILD_TESTING)
    enable_testing()
    add_subdirectory(tests)
endif()

cmake_minimum_required(VERSION 3.20)
project(relive C)
set(CMAKE_C_STANDARD 11)
set(CMAKE_C_STANDARD_REQUIRED ON)
if(NOT CMAKE_BUILD_TYPE)
  set(CMAKE_BUILD_TYPE Release)
endif()
option(RELIVE_APP "Build the raylib app (the cores, tests and self-play need no raylib)" ON)
find_package(Threads REQUIRED)

add_library(core STATIC src/core/core.c src/core/pong.c src/core/empire.c src/core/maze.c
  src/core/games.c src/core/metrics.c)
target_include_directories(core PUBLIC src/core)
target_compile_options(core PRIVATE -Wall -Wextra)
if(UNIX)
  target_link_libraries(core PUBLIC m)
endif()

add_library(trial STATIC src/tools/trial.c src/tools/steps.c)
target_include_directories(trial PUBLIC src/tools)
target_link_libraries(trial PUBLIC core Threads::Threads)
add_executable(selfplay src/tools/selfplay.c)
target_link_libraries(selfplay trial)
add_executable(tuning src/tools/tuning.c)
target_link_libraries(tuning trial)

enable_testing()
add_executable(test_core tests/test_core.c)
target_link_libraries(test_core trial)
add_test(NAME core COMMAND test_core)

if(RELIVE_APP)
  # raylib sizes its gamepad arrays at compile time and defaults to 4, so a system
  # raylib would silently ignore pads 5 and 6. Build our own with GLFW's limit of 16.
  include(FetchContent)
  set(BUILD_EXAMPLES OFF CACHE BOOL "" FORCE)
  FetchContent_Declare(raylib
    URL https://codeload.github.com/raysan5/raylib/tar.gz/refs/tags/5.5
    PATCH_COMMAND ${CMAKE_COMMAND} -P ${CMAKE_CURRENT_SOURCE_DIR}/cmake/more_gamepads.cmake)
  FetchContent_MakeAvailable(raylib)

  add_executable(relive src/app/main.c src/app/draw.c src/app/draw_pong.c src/app/draw_maze.c
    src/app/draw_empire.c src/app/glyphs.c src/app/input.c src/app/sound.c)
  target_compile_options(relive PRIVATE -Wall -Wextra)
  target_link_libraries(relive core raylib)
endif()

# The two programs that run the models: `listen` for speech, `llama-server` for translation.
# They share one ggml, and with it one set of files for the graphics card.
cmake_minimum_required(VERSION 3.21)
project(parrotfish-engines C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_RUNTIME_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)
set(CMAKE_LIBRARY_OUTPUT_DIRECTORY ${CMAKE_BINARY_DIR}/bin)

foreach(off
    LLAMA_BUILD_TESTS LLAMA_BUILD_EXAMPLES LLAMA_BUILD_APP LLAMA_BUILD_UI LLAMA_USE_PREBUILT_UI
    LLAMA_OPENSSL LLAMA_TOOLS_INSTALL LLAMA_BUILD_IS_DEV
    WHISPER_BUILD_TESTS WHISPER_BUILD_EXAMPLES WHISPER_BUILD_SERVER WHISPER_BUILD_IS_DEV
    GGML_NATIVE GGML_OPENMP GGML_CCACHE)
  set(${off} OFF CACHE BOOL "" FORCE)
endforeach()
set(LLAMA_BUILD_COMMON ON CACHE BOOL "" FORCE)
set(LLAMA_BUILD_TOOLS ON CACHE BOOL "" FORCE)
set(LLAMA_BUILD_SERVER ON CACHE BOOL "" FORCE)

add_subdirectory(src/llama.cpp EXCLUDE_FROM_ALL)
add_subdirectory(src/whisper.cpp EXCLUDE_FROM_ALL)

add_executable(listen listen.cpp)
target_link_libraries(listen PRIVATE whisper parakeet)

if(WIN32)
  # Makes Windows hand over names of files in UTF-8, or a film called "Amélie" can't be opened.
  target_sources(listen PRIVATE utf8.rc)
endif()
add_custom_target(engines DEPENDS listen llama-server)
if(APPLE)
  add_dependencies(engines ggml-metal-lib)
endif()

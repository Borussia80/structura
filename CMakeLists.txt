cmake_minimum_required(VERSION 3.22)
project(kedividek-dolphin VERSION 0.1.2 LANGUAGES CXX)

set(QT_MIN_VERSION "6.6.0")
set(KF_MIN_VERSION "6.0.0")

find_package(ECM ${KF_MIN_VERSION} REQUIRED NO_MODULE)
set(CMAKE_MODULE_PATH ${ECM_MODULE_PATH})

include(KDEInstallDirs)
include(KDECMakeSettings)
include(KDECompilerSettings NO_POLICY_SCOPE)
include(FeatureSummary)

# O KDE compila sem exceções por padrão, mas o cxx converte cada Result::Err
# do Rust numa rust::Error lançada no C++, então precisamos delas.
kde_enable_exceptions()

find_package(Qt6 ${QT_MIN_VERSION} REQUIRED COMPONENTS Core Gui Widgets)
find_package(KF6 ${KF_MIN_VERSION} REQUIRED COMPONENTS CoreAddons KIO JobWidgets)

# Os plugins são bibliotecas compartilhadas: tudo que entra nelas precisa ser PIC.
set(CMAKE_POSITION_INDEPENDENT_CODE ON)

# --- Rust (núcleo) via Corrosion -------------------------------------------
include(FetchContent)
FetchContent_Declare(
    Corrosion
    GIT_REPOSITORY https://github.com/corrosion-rs/corrosion.git
    GIT_TAG v0.6.1
)
FetchContent_MakeAvailable(Corrosion)

corrosion_import_crate(MANIFEST_PATH rust/Cargo.toml CRATES kedividek_core CRATE_TYPES staticlib)
# Gera os headers/fontes C++ do #[cxx::bridge] e uma lib estática que já liga o crate.
corrosion_add_cxxbridge(kedividek_bridge CRATE kedividek_core FILES lib.rs)

# --- Plugin de menu de contexto ---------------------------------------------
kcoreaddons_add_plugin(kedividekaction
    SOURCES src/kedividekaction.cpp src/kedividekaction.h src/rustbridge.h
    INSTALL_NAMESPACE "kf6/kfileitemaction")
target_link_libraries(kedividekaction PRIVATE
    kedividek_bridge
    KF6::KIOWidgets
    KF6::JobWidgets
    Qt6::Widgets)

# --- Plugin de emblemas (overlay) -------------------------------------------
kcoreaddons_add_plugin(kedividekoverlay
    SOURCES src/kedividekoverlay.cpp src/kedividekoverlay.h src/rustbridge.h
    INSTALL_NAMESPACE "kf6/overlayicon")
target_link_libraries(kedividekoverlay PRIVATE
    kedividek_bridge
    KF6::KIOCore)

# Cada plugin carrega sua cópia do núcleo; não exporta os símbolos do Rust
# para não colidirem quando o Dolphin carrega os dois no mesmo processo.
foreach(plugin kedividekaction kedividekoverlay)
    target_link_options(${plugin} PRIVATE "LINKER:--exclude-libs,ALL")
endforeach()

# --- Testes de integração (carregam os plugins compilados) --------------------
# BUILD_TESTING vem do KDECMakeSettings (ligado por padrão). Nada daqui é instalado.
if(BUILD_TESTING)
    find_package(Qt6 ${QT_MIN_VERSION} REQUIRED COMPONENTS Test)
    add_executable(kedividek_integration tests/kedividek_integration.cpp)
    target_link_libraries(kedividek_integration PRIVATE
        Qt6::Test
        Qt6::Widgets
        KF6::KIOWidgets
        KF6::CoreAddons)
    target_compile_definitions(kedividek_integration PRIVATE
        KEDIVIDEK_ACTION_PLUGIN="$<TARGET_FILE:kedividekaction>"
        KEDIVIDEK_OVERLAY_PLUGIN="$<TARGET_FILE:kedividekoverlay>")
    add_dependencies(kedividek_integration kedividekaction kedividekoverlay)
    add_test(NAME kedividek_integration COMMAND kedividek_integration)
    set_tests_properties(kedividek_integration PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen"
        TIMEOUT 300)
endif()

feature_summary(WHAT ALL INCLUDE_QUIET_PACKAGES FATAL_ON_MISSING_REQUIRED_PACKAGES)

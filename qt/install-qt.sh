#!/usr/bin/env bash
# Install the SDK separately from Cargo; keep aqt's versioned layout intact.
set -euo pipefail

qt_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
qt_version=6.12.1
aqt_version=3.3.0

if [[ ${1:-} == --help || ${1:-} == -h ]]; then
    cat <<'EOF'
Usage: bash qt/install-qt.sh [destination]

Install Qt 6.12.1 for Linux x86_64, including Quick 3D and QML tools.
The default destination is qt/.deps/qt, as configured for Cargo and VS Code.
The destination is a symlink to the versioned SDK under qt/.deps/sdk.
Requires Python 3 with venv/pip support, internet access, and Linux system libraries.
Existing destinations are checked and preserved; move an incomplete SDK aside first.
EOF
    exit 0
fi
if (( $# > 1 )) || [[ ${1:-} == -* ]]; then
    echo 'Usage: bash qt/install-qt.sh [destination]' >&2
    exit 2
fi
if [[ $(uname -s) != Linux || $(uname -m) != x86_64 ]]; then
    echo 'This installer supports Linux x86_64 only.' >&2
    exit 1
fi

destination=${1:-"$qt_dir/.deps/qt"}
mkdir -p -- "$(dirname -- "$destination")"
destination=$(cd -- "$(dirname -- "$destination")" && pwd)/$(basename -- "$destination")

check_sdk() {
    local sdk=$1 tool module
    for tool in qmake6 qmlformat; do
        [[ -x "$sdk/bin/$tool" ]] || return 1
    done
    [[ $("$sdk/bin/qmake6" -query QT_VERSION) == "$qt_version" ]] || return 1
    [[ -x "$sdk/bin/qmlls" || -x "$sdk/libexec/qmlls" ]] || return 1
    [[ -d "$sdk/include/QtCore/$qt_version/QtCore/private" ]] || return 1
    [[ -d "$sdk/include/QtQml/$qt_version/QtQml/private" ]] || return 1
    [[ -d "$sdk/include/QtQuick3D" ]] || return 1
    for module in QtQuick QtQuick/Controls QtQuick3D QtTest; do
        [[ -f "$sdk/qml/$module/qmldir" ]] || return 1
    done
}

if [[ -e "$destination" || -L "$destination" ]]; then
    if check_sdk "$destination"; then
        echo "Qt $qt_version is already installed at $destination"
        exit 0
    fi
    echo "Existing destination is incomplete or is not Qt $qt_version: $destination" >&2
    echo 'Move it aside or choose another destination; it has not been modified.' >&2
    exit 1
fi

command -v python3 >/dev/null || { echo 'Install Python 3 and its venv package first.' >&2; exit 1; }
installer_env="$qt_dir/.deps/aqt-venv"
python3 -m venv "$installer_env"
"$installer_env/bin/python" -m pip install --disable-pip-version-check "aqtinstall==$aqt_version"

# Do not move the extracted SDK: aqt patches paths for this installation location.
sdk_root="$qt_dir/.deps/sdk"
sdk="$sdk_root/$qt_version/gcc_64"
"$installer_env/bin/python" -m aqt install-qt linux desktop "$qt_version" linux_gcc_64 \
    --outputdir "$sdk_root" --modules qtquick3d qtshadertools

# Online Installer packages may name qmake without the distro-style suffix.
if [[ ! -e "$sdk/bin/qmake6" && -x "$sdk/bin/qmake" ]]; then
    ln -s qmake "$sdk/bin/qmake6"
fi
if ! check_sdk "$sdk"; then
    echo "SDK validation failed at $sdk; destination has not been created." >&2
    exit 1
fi
ln -sT -- "$sdk" "$destination"
echo "Qt $qt_version installed at $destination"
echo 'The default destination works with Cargo and VS Code without environment overrides.'

#!/usr/bin/env bash
# Source from the repository root on Linux x86_64. Download into a private tool directory.
set -euo pipefail
: "${VOYAGER_TOOLS:?Choose a private tool directory outside the source tree}"
mkdir -p "$VOYAGER_TOOLS"
fetch_archive() {
    local name="$1" digest="$2" url="$3" file="$VOYAGER_TOOLS/$1"
    if [[ ! -f "$file" ]]; then
        curl --fail --silent --show-error --location --proto '=https' --proto-redir '=https' \
             --max-time 300 --output "$file.part" "$url"
        mv "$file.part" "$file"
    fi
    printf '%s  %s\n' "$digest" "$file" | sha256sum --check -
}
fetch_archive jdk.tar.gz bb8a93f9ae6e7a693b2b721e85dbeff26ae1a77447985a8d7afcdd9c7cf6222e \
    'https://github.com/adoptium/temurin21-binaries/releases/download/jdk-21.0.13.1%2B2/OpenJDK21U-jdk_x64_linux_hotspot_21.0.13.1_2.tar.gz'
fetch_archive gradle.zip b2e9488498a2495d12f499d55c9a16fc48b1961ef051d384e13276e333de9f9b \
    'https://services.gradle.org/distributions/gradle-9.9.4-bin.zip'
tar -xzf "$VOYAGER_TOOLS/jdk.tar.gz" -C "$VOYAGER_TOOLS"
unzip -oq "$VOYAGER_TOOLS/gradle.zip" -d "$VOYAGER_TOOLS"
export JAVA_HOME="$VOYAGER_TOOLS/jdk-21.0.13.1+2"
export GRADLE="$VOYAGER_TOOLS/gradle-9.9.4/bin/gradle"
export PATH="$JAVA_HOME/bin:$PATH"

#!/usr/bin/env bash
set -euo pipefail

readonly repository=upiksaleh/quranify-rs
readonly release_api="https://api.github.com/repos/$repository/releases"
readonly release_download="https://github.com/$repository/releases/download"
curl_options=(-q --location --show-error --proto '=https' --proto-redir '=https' --connect-timeout 15 --retry 2)

work_dir=''
staged_binary=''
accent='' bold='' green='' yellow='' red='' reset=''
mark='>' check='+'
progress=(--silent)

configure_output() {
    if [[ ! -t 2 || ${TERM:-dumb} == dumb ]]; then
        return
    fi

    progress=(--progress-bar)
    if [[ ${LC_ALL:-${LC_CTYPE:-${LANG:-}}} =~ [Uu][Tt][Ff]-?8 ]]; then
        mark='◆'
        check='✓'
    fi
    if [[ -z ${NO_COLOR:-} ]]; then
        accent=$'\033[1;36m' bold=$'\033[1m' green=$'\033[1;32m'
        yellow=$'\033[33m' red=$'\033[1;31m' reset=$'\033[0m'
    fi
}

step() {
    printf '  %s[%s/5]%s  %s%s%s\n' "$accent" "$1" "$reset" "$bold" "$2" "$reset"
}

detail() {
    printf '         %s\n' "$1"
}

fail() {
    printf '\n  %sError%s  %s\n' "$red" "$reset" "$1" >&2
    exit 1
}

cleanup() {
    if [[ -n $staged_binary ]]; then
        rm -f -- "$staged_binary"
    fi
    if [[ -n $work_dir ]]; then
        rm -rf -- "$work_dir"
    fi
}

latest_release() {
    local metadata="$work_dir/release.json"
    local status

    status=$(curl "${curl_options[@]}" --silent --max-time 30 \
        --output "$metadata" --write-out '%{http_code}' "$release_api/latest") \
        || fail 'Could not reach GitHub Releases.'

    case "$status" in
        200) ;;
        404)
            # GitHub's latest endpoint excludes prereleases.
            curl "${curl_options[@]}" --silent --fail --max-time 30 \
                --output "$metadata" "$release_api?per_page=1" \
                || fail 'Could not list published GitHub releases.'
            ;;
        *) fail "GitHub Releases returned HTTP $status. Retry or set QURANIFY_VERSION to a release tag." ;;
    esac

    sed -nE '/"tag_name"[[:space:]]*:/ {
        s/^.*"tag_name"[[:space:]]*:[[:space:]]*"([^"]+)".*$/\1/p
        q
    }' "$metadata"
}

main() {
    local os machine arch target tool
    local version package archive url expected_checksum
    local install_dir destination installed_version
    local -a checksum

    configure_output
    printf '\n  %s%s Quranify%s\n    Release installer\n\n' "$accent" "$mark" "$reset"

    step 1 'Check platform'
    os=$(uname -s)
    machine=$(uname -m)
    case "$machine" in
        x86_64|amd64) arch=x86_64 ;;
        aarch64|arm64) arch=aarch64 ;;
        *) fail "No release is available for $os ($machine)." ;;
    esac
    case "$os" in
        Linux) target="$arch-unknown-linux-gnu" ;;
        Darwin) target="$arch-apple-darwin" ;;
        *) fail "This installer supports Linux and macOS. See GitHub Releases for Windows archives." ;;
    esac
    for tool in curl tar; do
        command -v "$tool" >/dev/null || fail "Install $tool and run the installer again."
    done
    if command -v sha256sum >/dev/null; then
        checksum=(sha256sum)
    elif command -v shasum >/dev/null; then
        checksum=(shasum -a 256)
    else
        fail 'Install sha256sum or shasum to verify the download.'
    fi
    detail "$target"

    trap cleanup EXIT
    trap 'exit 130' INT
    trap 'exit 143' TERM
    work_dir=$(mktemp -d "${TMPDIR:-/tmp}/quranify.XXXXXXXX") \
        || fail 'Could not create a temporary download directory.'

    step 2 'Find release'
    version=${QURANIFY_VERSION:-}
    if [[ -z $version ]]; then
        version=$(latest_release)
    fi
    [[ $version =~ ^v[0-9][A-Za-z0-9.+_-]*$ ]] \
        || fail 'Expected a release tag such as v0.1.0-rc.2. Check QURANIFY_VERSION or GitHub Releases.'
    if [[ $version == *-* ]]; then
        detail "$version (prerelease)"
    else
        detail "$version"
    fi

    step 3 'Download archive'
    package="quranify-$version-$target"
    archive="$package.tar.gz"
    url="$release_download/$version"
    detail "$archive"
    curl "${curl_options[@]}" --silent --fail --max-time 30 --output "$work_dir/SHA256SUMS" "$url/SHA256SUMS" \
        || fail "Could not download SHA256SUMS for $version."
    curl "${curl_options[@]}" "${progress[@]}" --fail --speed-limit 1 --speed-time 30 \
        --output "$work_dir/$archive" "$url/$archive" \
        || fail "Could not download $archive."

    step 4 'Verify download'
    expected_checksum=$(awk -v archive="$archive" '$2 == archive || $2 == "*" archive { print $1; exit }' \
        "$work_dir/SHA256SUMS")
    [[ $expected_checksum =~ ^[A-Fa-f0-9]{64}$ ]] || fail "No valid SHA-256 checksum for $archive."
    (CDPATH= cd -- "$work_dir" && printf '%s  %s\n' "$expected_checksum" "$archive" | "${checksum[@]}" -c -) \
        >/dev/null || fail "SHA-256 verification failed for $archive."
    detail "${green}${check}${reset} SHA-256 verified"

    step 5 'Install executable'
    [[ -n ${QURANIFY_INSTALL_DIR:-${HOME:-}} ]] || fail 'Set HOME or QURANIFY_INSTALL_DIR.'
    install_dir=${QURANIFY_INSTALL_DIR:-"$HOME/.local/bin"}
    if [[ $install_dir != /* ]]; then
        install_dir="$PWD/$install_dir"
    fi
    mkdir -p -- "$install_dir" || fail "Could not create $install_dir. Set QURANIFY_INSTALL_DIR to a writable directory."
    install_dir=$(cd -- "$install_dir" && pwd -P) || fail "Could not access $install_dir."
    destination="$install_dir/quranify"
    [[ ! -d $destination ]] || fail "$destination is a directory. Choose another location with QURANIFY_INSTALL_DIR."

    staged_binary=$(mktemp "$install_dir/.quranify.XXXXXXXX") || fail "Could not write to $install_dir."
    tar -xOzf "$work_dir/$archive" "$package/quranify" >"$staged_binary" || fail "Could not extract quranify from $archive."
    chmod 0755 "$staged_binary" || fail 'Could not make quranify executable.'
    installed_version=$("$staged_binary" --version) || fail "The $target executable could not run. See the README for source installation."
    mv -f -- "$staged_binary" "$destination" || fail "Could not install to $destination."
    staged_binary=''
    detail "$destination"

    printf '\n  %s%s Installed%s  %s\n' "$green" "$check" "$reset" "$installed_version"
    if [[ $(command -v quranify) -ef $destination ]]; then
        printf '    Run %squranify%s to get started.\n' "$bold" "$reset"
    else
        printf '    Add the install directory to PATH, then run %squranify%s.\n' "$bold" "$reset"
        printf '      %sexport PATH=%q:"$PATH"%s\n' "$bold" "$install_dir" "$reset"
    fi
    if ! command -v mpv >/dev/null; then
        printf '    %sTip%s  Install mpv for Quranify streams and background sounds.\n' "$yellow" "$reset"
    fi
    printf '\n'
}

main "$@" >&2

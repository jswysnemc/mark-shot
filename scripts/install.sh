#!/usr/bin/env bash
# 【一键安装】【Linux 管理脚本】自动识别发行版与架构，复用 GitHub Releases 产物完成检查、校验、安装、升级与卸载

set -euo pipefail

REPO="${MARK_SHOT_REPO:-mark-shot/mark-shot}"
API_BASE="${MARK_SHOT_API_BASE:-https://api.github.com/repos/${REPO}}"
API_URL="${MARK_SHOT_UPDATE_URL:-}"
OS_RELEASE_FILE="${MARK_SHOT_OS_RELEASE:-/etc/os-release}"

ACTION="install"
METHOD="auto"
TARGET_VERSION=""
PREFIX="${HOME}/.local"
ASSUME_YES=0
FORCE=0

usage() {
    cat <<'EOF'
Mark Shot Linux installer and updater

Usage:
  install.sh [install|update|check|uninstall] [OPTIONS]

Commands:
  install      Install or upgrade Mark Shot from official GitHub Releases (default)
  update       Check and upgrade to the latest stable version
  check        Check installed version against the latest GitHub Release
  uninstall    Uninstall Mark Shot according to the detected installation method

Options:
  --version TAG          Install a specific release tag (e.g. v0.2.6 or 0.2.6)
  --method METHOD        Installation method: auto, deb, rpm, pacman, appimage, portable
  --prefix DIR           Prefix for portable/AppImage installs (default: ~/.local)
  --api-url URL          Override GitHub Release API endpoint
  -y, --yes              Skip interactive confirmation prompts
  -f, --force            Reinstall even when the installed version matches
  -h, --help             Show this help message
EOF
}

log_info() {
    printf '[mark-shot] %s\n' "$*"
}

log_error() {
    printf '[mark-shot] ERROR: %s\n' "$*" >&2
}

need_cmd() {
    if ! command -v "$1" >/dev/null 2>&1; then
        log_error "Required command not found: $1"
        exit 1
    fi
}

parse_args() {
    if [[ $# -gt 0 ]]; then
        case "$1" in
            install|update|check|uninstall)
                ACTION="$1"
                shift
                ;;
        esac
    fi
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --version)
                [[ $# -ge 2 ]] || { log_error "--version requires a value"; exit 1; }
                TARGET_VERSION="$2"
                shift 2
                ;;
            --method)
                [[ $# -ge 2 ]] || { log_error "--method requires a value"; exit 1; }
                METHOD="$2"
                shift 2
                ;;
            --prefix)
                [[ $# -ge 2 ]] || { log_error "--prefix requires a value"; exit 1; }
                PREFIX="$2"
                shift 2
                ;;
            --api-url)
                [[ $# -ge 2 ]] || { log_error "--api-url requires a value"; exit 1; }
                API_URL="$2"
                shift 2
                ;;
            -y|--yes)
                ASSUME_YES=1
                shift
                ;;
            -f|--force)
                FORCE=1
                shift
                ;;
            -h|--help)
                usage
                exit 0
                ;;
            *)
                log_error "Unknown option: $1"
                usage >&2
                exit 1
                ;;
        esac
    done
    case "$METHOD" in
        auto|deb|rpm|pacman|appimage|portable) ;;
        *)
            log_error "Unsupported --method: $METHOD"
            exit 1
            ;;
    esac
}

detect_arch() {
    local raw="${MARK_SHOT_ARCH:-$(uname -m)}"
    case "$raw" in
        x86_64|amd64) printf 'x86_64' ;;
        aarch64|arm64) printf 'aarch64' ;;
        *)
            log_error "Unsupported CPU architecture: $raw"
            exit 1
            ;;
    esac
}

read_os_release_field() {
    local key="$1"
    if [[ ! -r "$OS_RELEASE_FILE" ]]; then
        return 0
    fi
    awk -F= -v k="$key" '$1 == k { val=$2; gsub(/^["'\'']|["'\'']$/, "", val); print tolower(val); exit }' "$OS_RELEASE_FILE"
}

detect_distro_info() {
    DISTRO_ID="$(read_os_release_field ID)"
    DISTRO_ID_LIKE="$(read_os_release_field ID_LIKE)"
    DISTRO_VERSION_ID="$(read_os_release_field VERSION_ID)"
}

distro_is_family() {
    local family="$1"
    [[ "$DISTRO_ID" == "$family" ]] && return 0
    [[ " ${DISTRO_ID_LIKE} " == *" ${family} "* ]] && return 0
    return 1
}

detect_installed_version() {
    if command -v mark-shot >/dev/null 2>&1; then
        mark-shot --version 2>/dev/null | awk '{print $2}' | sed 's/^[vV]//'
    fi
}

detect_flatpak_installed() {
    command -v flatpak >/dev/null 2>&1 && flatpak list --app --columns=application 2>/dev/null | grep -qi 'markshot\|mark-shot'
}

resolve_method() {
    if [[ "$METHOD" != "auto" ]]; then
        printf '%s' "$METHOD"
        return
    fi
    if detect_flatpak_installed; then
        printf 'flatpak'
        return
    fi
    if distro_is_family "arch"; then
        printf 'aur'
        return
    fi
    if distro_is_family "debian" || distro_is_family "ubuntu"; then
        printf 'deb'
        return
    fi
    if distro_is_family "fedora" || distro_is_family "rhel" || distro_is_family "suse"; then
        printf 'rpm'
        return
    fi
    if [[ "$ARCH" == "x86_64" ]]; then
        printf 'appimage'
    else
        printf 'portable'
    fi
}

fetch_release_json() {
    local url="$API_URL"
    if [[ -z "$url" ]]; then
        if [[ -n "$TARGET_VERSION" ]]; then
            local tag="$TARGET_VERSION"
            [[ "$tag" == v* ]] || tag="v${tag}"
            url="${API_BASE}/releases/tags/${tag}"
        else
            url="${API_BASE}/releases/latest"
        fi
    fi
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL -H 'Accept: application/vnd.github+json' -H 'User-Agent: mark-shot-installer' "$url"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO- --header='Accept: application/vnd.github+json' --header='User-Agent: mark-shot-installer' "$url"
    else
        log_error "Neither curl nor wget is available"
        exit 1
    fi
}

# 【一键安装】【资产解析】调用 python3 或 jq 从 Release JSON 中按发行版、架构与安装方式匹配官方产物
resolve_release_metadata() {
    local json_file="$1"
    local resolved_method="$2"
    need_cmd python3
    python3 - "$json_file" "$resolved_method" "$ARCH" "$DISTRO_ID" "$DISTRO_VERSION_ID" <<'PY'
import json
import sys

json_path, method, arch, distro_id, version_id = sys.argv[1:6]
with open(json_path, "r", encoding="utf-8") as fh:
    data = json.load(fh)

if data.get("draft") or data.get("prerelease"):
    sys.stderr.write("Latest release is not a stable release\n")
    sys.exit(1)

tag = data.get("tag_name", "")
version = tag.lstrip("vV")
html_url = data.get("html_url", "")
body = (data.get("body") or "").strip()
assets = data.get("assets") or []

deb_arch = {"x86_64": "amd64", "aarch64": "arm64"}.get(arch, arch)
deb_qualifier = None
if distro_id == "ubuntu":
    if version_id.startswith("26.04"):
        deb_qualifier = "ubuntu26.04"
    elif version_id.startswith("24.04"):
        deb_qualifier = "ubuntu24.04"
elif distro_id == "debian" and version_id.startswith("13"):
    deb_qualifier = "debian13"

selected = None
if method == "deb":
    if deb_qualifier:
        for item in assets:
            name = item.get("name", "")
            if name.endswith(".deb") and deb_arch in name and deb_qualifier in name:
                selected = item
                break
    if selected is None:
        suffix = f"_{deb_arch}.deb"
        for item in assets:
            if item.get("name", "").endswith(suffix):
                selected = item
                break
elif method == "rpm":
    for item in assets:
        name = item.get("name", "")
        if name.endswith(".rpm") and not name.endswith(".src.rpm") and arch in name:
            selected = item
            break
elif method == "pacman":
    for item in assets:
        name = item.get("name", "")
        if name.endswith(".pkg.tar.zst") and arch in name:
            selected = item
            break
elif method == "appimage":
    for item in assets:
        name = item.get("name", "")
        if name.endswith(".AppImage") and arch in name:
            selected = item
            break
elif method == "portable":
    for item in assets:
        name = item.get("name", "")
        if "linux" in name and arch in name and name.endswith(".tar.gz"):
            selected = item
            break

digest = ""
asset_name = ""
asset_url = ""
if selected:
    asset_name = selected.get("name", "")
    asset_url = selected.get("browser_download_url", "")
    raw_digest = selected.get("digest") or ""
    if raw_digest.startswith("sha256:"):
        digest = raw_digest[len("sha256:"):].strip().lower()

summary_lines = []
for line in body.splitlines():
    cleaned = line.strip().lstrip("#").strip()
    if cleaned:
        summary_lines.append(cleaned)
    if len(summary_lines) >= 6:
        break

print(f"TAG={tag}")
print(f"VERSION={version}")
print(f"HTML_URL={html_url}")
print(f"ASSET_NAME={asset_name}")
print(f"ASSET_URL={asset_url}")
print(f"ASSET_SHA256={digest}")
print("SUMMARY_BEGIN")
print("\n".join(summary_lines))
print("SUMMARY_END")
PY
}

download_file() {
    local url="$1"
    local dest="$2"
    if command -v curl >/dev/null 2>&1; then
        curl -fL --progress-bar -H 'User-Agent: mark-shot-installer' -o "$dest" "$url"
    elif command -v wget >/dev/null 2>&1; then
        wget -O "$dest" --header='User-Agent: mark-shot-installer' "$url"
    else
        log_error "Neither curl nor wget is available"
        exit 1
    fi
}

verify_sha256() {
    local file="$1"
    local expected="$2"
    if [[ -z "$expected" ]]; then
        log_info "Release metadata did not include a SHA-256 digest; skipping checksum comparison"
        return 0
    fi
    need_cmd sha256sum
    local actual
    actual="$(sha256sum "$file" | awk '{print tolower($1)}')"
    if [[ "$actual" != "$expected" ]]; then
        log_error "SHA-256 verification failed for $(basename "$file")"
        log_error "Expected: $expected"
        log_error "Actual:   $actual"
        exit 1
    fi
    log_info "SHA-256 verified: $actual"
}

run_as_root() {
    if [[ "$(id -u)" -eq 0 ]]; then
        "$@"
    elif command -v sudo >/dev/null 2>&1; then
        sudo "$@"
    elif command -v doas >/dev/null 2>&1; then
        doas "$@"
    elif command -v pkexec >/dev/null 2>&1; then
        pkexec "$@"
    else
        log_error "Root privileges are required (sudo/doas/pkexec not found)"
        exit 1
    fi
}

confirm() {
    local prompt="$1"
    if [[ "$ASSUME_YES" -eq 1 ]]; then
        return 0
    fi
    if [[ ! -t 0 ]]; then
        return 0
    fi
    printf '%s [Y/n] ' "$prompt"
    local answer=""
    read -r answer || true
    case "$answer" in
        ""|[Yy]|[Yy][Ee][Ss]) return 0 ;;
        *) return 1 ;;
    esac
}

install_deb() {
    local pkg="$1"
    run_as_root apt-get install -y "$pkg"
}

install_rpm() {
    local pkg="$1"
    if command -v dnf >/dev/null 2>&1; then
        run_as_root dnf install -y "$pkg"
    elif command -v zypper >/dev/null 2>&1; then
        run_as_root zypper --non-interactive install --allow-unsigned-rpm "$pkg"
    else
        run_as_root rpm -Uvh "$pkg"
    fi
}

install_pacman() {
    local pkg="$1"
    run_as_root pacman -U --noconfirm "$pkg"
}

install_appimage() {
    local pkg="$1"
    mkdir -p "${PREFIX}/bin"
    local target="${PREFIX}/bin/mark-shot.AppImage"
    install -m 755 "$pkg" "$target"
    ln -sf "$target" "${PREFIX}/bin/mark-shot"
    log_info "Installed AppImage to ${target} (linked ${PREFIX}/bin/mark-shot)"
}

install_portable() {
    local pkg="$1"
    local stage_dir="$2"
    local extract_dir="${stage_dir}/extracted"
    mkdir -p "$extract_dir"
    tar -xzf "$pkg" -C "$extract_dir"
    local bin_path
    bin_path="$(find "$extract_dir" -type f -name mark-shot | head -n 1)"
    if [[ -z "$bin_path" ]]; then
        log_error "Could not locate mark-shot binary inside portable archive"
        exit 1
    fi
    local src_dir
    src_dir="$(dirname "$bin_path")"
    local lib_dir="${PREFIX}/lib/mark-shot"
    mkdir -p "$lib_dir" "${PREFIX}/bin"
    cp -a "${src_dir}/." "$lib_dir/"
    chmod 755 "${lib_dir}/mark-shot"
    ln -sf "${lib_dir}/mark-shot" "${PREFIX}/bin/mark-shot"
    log_info "Installed portable bundle to ${lib_dir} (linked ${PREFIX}/bin/mark-shot)"
}

do_uninstall() {
    local resolved="$1"
    case "$resolved" in
        flatpak)
            log_info "Mark Shot is installed via Flatpak. Run: flatpak uninstall io.github.jswysnemc.MarkShot"
            ;;
        aur|pacman)
            if pacman -Q mark-shot-bin >/dev/null 2>&1; then
                run_as_root pacman -Rns mark-shot-bin
            elif pacman -Q mark-shot >/dev/null 2>&1; then
                run_as_root pacman -Rns mark-shot
            else
                log_info "No pacman package for mark-shot is currently installed"
            fi
            ;;
        deb)
            run_as_root apt-get remove -y mark-shot
            ;;
        rpm)
            if command -v dnf >/dev/null 2>&1; then
                run_as_root dnf remove -y mark-shot
            elif command -v zypper >/dev/null 2>&1; then
                run_as_root zypper --non-interactive remove mark-shot
            else
                run_as_root rpm -e mark-shot
            fi
            ;;
        appimage)
            rm -f "${PREFIX}/bin/mark-shot.AppImage" "${PREFIX}/bin/mark-shot"
            log_info "Removed AppImage from ${PREFIX}/bin"
            ;;
        portable)
            rm -rf "${PREFIX}/lib/mark-shot"
            rm -f "${PREFIX}/bin/mark-shot"
            log_info "Removed portable installation from ${PREFIX}"
            ;;
    esac
}

main() {
    parse_args "$@"
    ARCH="$(detect_arch)"
    detect_distro_info
    local resolved_method
    resolved_method="$(resolve_method)"

    if [[ "$ACTION" == "uninstall" ]]; then
        do_uninstall "$resolved_method"
        exit 0
    fi

    local installed_version
    installed_version="$(detect_installed_version || true)"

    TMP_DIR="$(mktemp -d "${TMPDIR:-/tmp}/mark-shot-install.XXXXXX")"
    trap '[[ -n "${TMP_DIR:-}" ]] && rm -rf "$TMP_DIR"' EXIT

    local json_file="${TMP_DIR}/release.json"
    fetch_release_json >"$json_file"

    local meta
    meta="$(resolve_release_metadata "$json_file" "$resolved_method")"
    local tag version html_url asset_name asset_url asset_sha256 summary
    tag="$(printf '%s\n' "$meta" | awk -F= '$1=="TAG"{print substr($0,5); exit}')"
    version="$(printf '%s\n' "$meta" | awk -F= '$1=="VERSION"{print substr($0,9); exit}')"
    html_url="$(printf '%s\n' "$meta" | awk -F= '$1=="HTML_URL"{print substr($0,10); exit}')"
    asset_name="$(printf '%s\n' "$meta" | awk -F= '$1=="ASSET_NAME"{print substr($0,12); exit}')"
    asset_url="$(printf '%s\n' "$meta" | awk -F= '$1=="ASSET_URL"{print substr($0,11); exit}')"
    asset_sha256="$(printf '%s\n' "$meta" | awk -F= '$1=="ASSET_SHA256"{print substr($0,14); exit}')"
    summary="$(printf '%s\n' "$meta" | awk '/^SUMMARY_BEGIN$/{flag=1;next}/^SUMMARY_END$/{flag=0}flag')"

    log_info "Detected: distro=${DISTRO_ID:-unknown} ${DISTRO_VERSION_ID:-} arch=${ARCH} method=${resolved_method}"
    log_info "Installed: ${installed_version:-not installed} | Latest: ${version} (${tag})"

    if [[ "$ACTION" == "check" ]]; then
        [[ -n "$asset_name" ]] && log_info "Matched asset: ${asset_name}"
        [[ -n "$html_url" ]] && log_info "Release page: ${html_url}"
        if [[ -n "$summary" ]]; then
            printf '\n%s\n' "$summary"
        fi
        exit 0
    fi

    if [[ "$resolved_method" == "flatpak" ]]; then
        log_info "Mark Shot is managed by Flatpak. To avoid conflicts, update with: flatpak update"
        exit 0
    fi
    if [[ "$resolved_method" == "aur" ]]; then
        log_info "Arch-based distro detected. To avoid conflicting with AUR/pacman, install or update with:"
        log_info "  yay -Syu mark-shot-bin   (or paru -Syu mark-shot-bin)"
        log_info "To install the official GitHub Release .pkg.tar.zst directly, re-run with --method pacman."
        exit 0
    fi

    if [[ -n "$installed_version" && "$installed_version" == "$version" && "$FORCE" -eq 0 ]]; then
        log_info "Mark Shot ${version} is already installed. Use --force to reinstall."
        exit 0
    fi

    if [[ -z "$asset_name" || -z "$asset_url" ]]; then
        log_error "No matching release asset found for method=${resolved_method} arch=${ARCH} in ${tag}"
        log_info "Release page: ${html_url}"
        exit 1
    fi

    if ! confirm "Download and install ${asset_name} (${tag})?"; then
        log_info "Cancelled by user."
        exit 0
    fi

    local pkg_path="${TMP_DIR}/${asset_name}"
    log_info "Downloading ${asset_name}..."
    download_file "$asset_url" "$pkg_path"
    verify_sha256 "$pkg_path" "$asset_sha256"

    case "$resolved_method" in
        deb) install_deb "$pkg_path" ;;
        rpm) install_rpm "$pkg_path" ;;
        pacman) install_pacman "$pkg_path" ;;
        appimage) install_appimage "$pkg_path" ;;
        portable) install_portable "$pkg_path" "$TMP_DIR" ;;
    esac

    log_info "Mark Shot ${version} installation completed."
}

main "$@"

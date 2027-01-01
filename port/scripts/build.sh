#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-only
set -eu
export TYFZA1_CARGO=${TYFZA1_CARGO:-$(command -v cargo)}
export PATH=/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin
if [ -n "${TYFZA1_PROXY:-}" ]; then
    export http_proxy=$TYFZA1_PROXY https_proxy=$TYFZA1_PROXY
fi
export CURL_OPTIONS='--speed-time 60 --speed-limit 1024'
umask 022
PORT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
PROJECT=$(CDPATH= cd -- "$PORT/.." && pwd)
export TYFZA1_PROJECT=$PROJECT
TREE=${1:?Usage: build.sh /path/to/openwrt-checkout [jobs]}
TREE=$(realpath "$TREE")
JOBS=${2:-2}
if [ -z "${TYFZA1_RUNTIME_INPUTS:-}" ]; then
    python3 "$PROJECT/tools/prepare_pon_runtime.py" "$TREE/files" \
        --stock "${TYFZA1_STOCK_INPUTS:-$PROJECT/analysis/private/live-files}" \
        --check-inputs-only
fi
PE_RADIO_CFLAGS=-DPE_UPLINK sh "$PROJECT/scripts/build_pe_radio_wd.sh" "$PROJECT/artifacts/pe-radio-production"
if ! cmp -s "$PROJECT/artifacts/pe-radio-production/pe-tx-code.h" \
    "$PORT/overlay/target/linux/rtl9617c/files-6.18/drivers/net/wireless/realtek/rtl_ax_ap/pe-tx-code.h"; then
    cp "$PROJECT/artifacts/pe-radio-production/pe-tx-code.h" \
        "$PORT/overlay/target/linux/rtl9617c/files-6.18/drivers/net/wireless/realtek/rtl_ax_ap/pe-tx-code.h"
fi
sh "$PORT/scripts/sync-overlay.sh" "$TREE"
sh "$PROJECT/scripts/prepare_luci_feeds.sh" "$TREE"
cd "$TREE"
REGDB_PATCHED=0
if ! grep -Fq 'regulatory.db.p7s' package/firmware/wireless-regdb/Makefile; then
    patch -p1 --fuzz=0 < "$PORT/host-patches/110-wireless-regdb-signed.patch"
    REGDB_PATCHED=1
fi
if [ -x /usr/lib/llvm-18/bin/clang ] && [ -x /usr/lib/llvm-18/bin/llc ] &&
    ! grep -q '^CONFIG_BPF_TOOLCHAIN_.*=y$' .config; then
    sed -i '/^# CONFIG_DEVEL is not set$/d; /^CONFIG_DEVEL=/d' .config
    printf '%s\n' CONFIG_DEVEL=y CONFIG_BPF_TOOLCHAIN_HOST=y 'CONFIG_BPF_TOOLCHAIN_HOST_PATH="/usr/lib/llvm-18"' >> .config
fi
# Skip the defconfig round-trip when nothing that shapes the configuration
# changed since the last successful run; the cached tree already carries the
# matching .config and generated tmp/.package*.in files.
CONFIG_STAMP_VERSION=2
CONFIG_STAMP_FILE=tmp/.ci-config.stamp
CONFIG_STATE=$({
    printf '%s\n' "$CONFIG_STAMP_VERSION"
    cat "$PROJECT/VERSION" "$PORT/configs/tyfza1-boot.config" \
        "$PORT/configs/tyfza1-compat.config" "$TREE/feeds.conf" \
        "$PROJECT/port/sources.lock.json"
    if [ -n "${TYFZA1_CONFIG:-}" ] && [ -f "$TYFZA1_CONFIG" ]; then
        cat "$TYFZA1_CONFIG"
    fi
} | sha256sum | cut -d' ' -f1)
if [ -s .config ] && [ -f "$CONFIG_STAMP_FILE" ] &&
    [ "$(cat "$CONFIG_STAMP_FILE")" = "$CONFIG_STATE" ]; then
    echo "OpenWrt .config already matches inputs; skipping defconfig"
else
    CONFIG_SUM_BEFORE=$(sha256sum .config | cut -d' ' -f1)
    CONFIG_MTIME_BEFORE=$(stat -c %Y .config)
    make defconfig
    if [ "$(sha256sum .config | cut -d' ' -f1)" = "$CONFIG_SUM_BEFORE" ]; then
        touch -d "@$CONFIG_MTIME_BEFORE" .config
    fi
    CONFIG_DEFCONFIG_RAN=1
fi
for package in luci-app-tyfza1-pon luci-theme-argon luci-i18n-argon-config-zh-cn; do
    grep -qx "CONFIG_PACKAGE_$package=y" .config || {
        echo "Required firmware package missing after defconfig: $package" >&2
        exit 1
    }
done
while IFS= read -r setting; do
    case "$setting" in
        CONFIG_PACKAGE_*=m)
            grep -qx "${setting%=m}=[ym]" .config || {
                echo "Missing optional package after defconfig: $setting" >&2
                exit 1
            }
            ;;
        CONFIG_PACKAGE_*=y|'# CONFIG_PACKAGE_'*' is not set')
            grep -qxF "$setting" .config || {
                echo "Unexpected package selection after defconfig: $setting" >&2
                exit 1
            }
            ;;
    esac
done < "$PORT/configs/tyfza1-compat.config"
if [ "${CONFIG_DEFCONFIG_RAN:-0}" = 1 ]; then
    mkdir -p tmp
    printf '%s\n' "$CONFIG_STATE" > "$CONFIG_STAMP_FILE"
fi
if [ "$REGDB_PATCHED" = 1 ]; then
    make package/firmware/wireless-regdb/clean
fi
# On this WSL host, TCP fakeroot fails at the first file operation. Use the
# existing upstream SysV backend, not root builds or altered package ownership.
if grep -qi microsoft /proc/sys/kernel/osrelease; then
    if grep -q -- '--with-ipc=tcp' tools/fakeroot/Makefile; then
        patch -p1 < "$PORT/host-patches/100-fakeroot-sysv.patch"
        make tools/fakeroot/clean
    fi
fi
make -j"$JOBS" download
if [ -n "${TYFZA1_RUNTIME_INPUTS:-}" ]; then
    python3 "$PROJECT/tools/install_runtime_inputs.py" "$TYFZA1_RUNTIME_INPUTS" "$TREE/files"
else
    python3 "$PROJECT/tools/prepare_pon_runtime.py" "$TREE/files" \
        --stock "${TYFZA1_STOCK_INPUTS:-$PROJECT/analysis/private/live-files}"
    python3 "$PROJECT/tools/prepare_wifi_runtime.py" "$TREE/files" --openwrt-tree "$TREE"
fi
# Report which inputs would invalidate the cached kernel stamps so future
# incremental builds can be diagnosed from artifacts/build.log.
DIAG_LINUX_DIR=$(python3 "$PORT/tools/project_paths.py" --kernel-directory "$TREE" 2>/dev/null || true)
if [ -n "${DIAG_LINUX_DIR:-}" ]; then
    echo "== ci cache state =="
    stat -c '%y %n' .config tmp/.packageinfo "$DIAG_LINUX_DIR/.configured" "$DIAG_LINUX_DIR/.config" 2>/dev/null || true
    if [ -f "$DIAG_LINUX_DIR/.configured" ]; then
        echo "-- inputs newer than kernel .configured --"
        find target/linux/generic/config-* target/linux/rtl9617c/config-* \
            tmp/.packageinfo .config scripts/kconfig.pl \
            scripts/package-metadata.pl scripts/metadata.pm \
            include/kernel-defaults.mk include/kernel-build.mk \
            -maxdepth 0 -newer "$DIAG_LINUX_DIR/.configured" \
            -printf '%TY-%Tm-%Td %TH:%TM:%TS %p\n' 2>/dev/null | head -n 20 || true
        echo "-- kernel prepared stamp --"
        ls -l --time-style=full-iso "$DIAG_LINUX_DIR"/.prepared_* 2>/dev/null | head -n 3 || true
        echo "-- newest overlay files in target/linux --"
        find target/linux/rtl9617c -type f -newer "$DIAG_LINUX_DIR/.configured" \
            -printf '%TY-%Tm-%Td %TH:%TM:%TS %p\n' 2>/dev/null | sort | tail -n 10 || true
    fi
    echo "== end ci cache state =="
fi
make -j"$JOBS" world

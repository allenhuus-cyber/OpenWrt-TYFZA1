#!/bin/sh
# SPDX-License-Identifier: GPL-2.0-only
set -eu
export PATH=/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin
umask 022
copy_if_changed() {
    if [ ! -e "$2" ] || ! cmp -s "$1" "$2"; then
        cp "$1" "$2"
    fi
}
PORT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
TREE=${1:?Usage: sync-overlay.sh /path/to/openwrt-checkout}
PIN=$(python3 "$PORT/tools/project_paths.py" --field openwrt-commit)
test "$(git -C "$TREE" rev-parse HEAD)" = "$PIN" || {
    echo "OpenWrt HEAD differs from sources.lock.json" >&2
    exit 1
}
sh "$PORT/scripts/apply-openwrt-patches.sh" "$TREE"
# Mirror overlays with content comparison that leaves unchanged files and
# directories untouched (rsync --checksum still resets mtimes from the fresh
# git checkout, which invalidates OpenWrt's mtime-based kernel stamps).
sync_tree() {
    python3 "$PORT/scripts/sync_overlay_tree.py" "$1" "$2"
}
sync_tree "$PORT/overlay/target/linux/rtl9617c" "$TREE/target/linux/rtl9617c"
sync_tree "$PORT/packages/luci-app-tyfza1-pon" "$TREE/package/luci-app-tyfza1-pon"
sync_tree "$PORT/packages/tyfza1-pon-control" "$TREE/package/tyfza1-pon-control"
sync_tree "$PORT/packages/tyfza1-storage" "$TREE/package/tyfza1-storage"
copy_if_changed "$PORT/host-patches/211-dnsmasq-ubus-lifetime.patch" \
    "$TREE/package/network/services/dnsmasq/patches/211-dnsmasq-ubus-lifetime.patch"
# hostapd patches apply to its unpacked source, not the OpenWrt tree root.
copy_if_changed "$PORT/host-patches/471-hostapd-acs-no-survey.patch" \
    "$TREE/package/network/services/hostapd/patches/471-hostapd-acs-no-survey.patch"
mkdir -p "$TREE/package/network/config/firewall4/patches"
copy_if_changed "$PORT/host-patches/120-firewall4-netifd-lower-devices.patch" \
    "$TREE/package/network/config/firewall4/patches/120-firewall4-netifd-lower-devices.patch"
copy_if_changed "$PORT/host-patches/121-firewall4-interface-topology.patch" \
    "$TREE/package/network/config/firewall4/patches/121-firewall4-interface-topology.patch"
mkdir -p "$TREE/package/network/config/netifd/patches"
copy_if_changed "$PORT/host-patches/120-netifd-interface-topology.patch" \
    "$TREE/package/network/config/netifd/patches/120-netifd-interface-topology.patch"
mkdir -p "$TREE/package/network/utils/iwinfo/patches"
copy_if_changed "$PORT/host-patches/130-iwinfo-txpower-unknown.patch" \
    "$TREE/package/network/utils/iwinfo/patches/130-iwinfo-txpower-unknown.patch"
copy_if_changed "$PORT/host-patches/131-iwinfo-ap-scan.patch" \
    "$TREE/package/network/utils/iwinfo/patches/131-iwinfo-ap-scan.patch"
copy_if_changed "$PORT/host-patches/132-iwinfo-scan-timeout.patch" \
    "$TREE/package/network/utils/iwinfo/patches/132-iwinfo-scan-timeout.patch"
mkdir -p "$TREE/package/system/rpcd/patches"
rm -f "$TREE/package/system/rpcd/patches/132-rpcd-scan-pause.patch"
copy_if_changed "$PORT/host-patches/133-rpcd-async-scan.patch" \
    "$TREE/package/system/rpcd/patches/133-rpcd-async-scan.patch"
mkdir -p "$TREE/package/system/apk/patches" "$TREE/package/libs/uclient/patches"
copy_if_changed "$PORT/host-patches/192-apk-openwrt-mirror.patch" "$TREE/package/system/apk/patches/192-apk-openwrt-mirror.patch"
copy_if_changed "$PORT/host-patches/193-uclient-connect-message.patch" "$TREE/package/libs/uclient/patches/193-uclient-connect-message.patch"
# iperf3 GRO uses the per-stream blocking receive worker, like ordinary UDP.
if [ -d "$TREE/feeds/packages/net/iperf3" ]; then
    mkdir -p "$TREE/feeds/packages/net/iperf3/patches"
    copy_if_changed "$PORT/../tools/iperf-pon/iperf3-gro-blocking.patch" \
        "$TREE/feeds/packages/net/iperf3/patches/900-gro-blocking.patch"
fi
if [ -d "$TREE/feeds/luci/modules/luci-mod-status" ]; then
    sh "$PORT/scripts/apply-luci-patches.sh" "$TREE"
fi
CONFIG_NEW="$TREE/.config.overlay"
if [ -n "${TYFZA1_CONFIG:-}" ]; then
    cp "$TYFZA1_CONFIG" "$CONFIG_NEW"
elif [ -s "$TREE/.config" ]; then
    cp "$TREE/.config" "$CONFIG_NEW"
else
    cp "$PORT/configs/tyfza1-boot.config" "$CONFIG_NEW"
fi
VERSION=$(cat "$PORT/../VERSION")
# Keep package choices, but always identify firmware by the project version.
sed -i '/^CONFIG_VERSIONOPT=/d; /^# CONFIG_VERSIONOPT is not set$/d; /^CONFIG_VERSION_NUMBER=/d; /^CONFIG_VERSION_REPO=/d; /^CONFIG_SIGNED_PACKAGES=/d; /^# CONFIG_SIGNED_PACKAGES is not set$/d; /^CONFIG_SIGN_EACH_PACKAGE=/d; /^# CONFIG_SIGN_EACH_PACKAGE is not set$/d' "$CONFIG_NEW"
printf 'CONFIG_VERSIONOPT=y\nCONFIG_VERSION_NUMBER="%s"\n' "$VERSION" >> "$CONFIG_NEW"
printf 'CONFIG_VERSION_REPO="https://downloads.openwrt.org/snapshots"\nCONFIG_SIGNED_PACKAGES=y\nCONFIG_SIGN_EACH_PACKAGE=y\n' >> "$CONFIG_NEW"
# Keep the common plugin dependencies in existing and custom build configs.
while IFS= read -r setting; do
    case "$setting" in
        CONFIG_PACKAGE_*=m)
            option=${setting%%=*}
            if grep -qxF "$option=y" "$CONFIG_NEW"; then continue; fi
            ;;
        CONFIG_PACKAGE_*=y) option=${setting%%=*} ;;
        '# CONFIG_PACKAGE_'*' is not set') option=${setting#\# }; option=${option%% *} ;;
        *) continue ;;
    esac
    if grep -qxF "$setting" "$CONFIG_NEW"; then continue; fi
    sed -i "/^$option=/d; /^# $option is not set$/d" "$CONFIG_NEW"
    printf '%s\n' "$setting" >> "$CONFIG_NEW"
done < "$PORT/configs/tyfza1-compat.config"
if ! cmp -s "$TREE/.config" "$CONFIG_NEW" 2>/dev/null; then
    mv "$CONFIG_NEW" "$TREE/.config"
else
    rm -f "$CONFIG_NEW"
fi
echo "Applied RTL9617C overlay to $TREE at $PIN"

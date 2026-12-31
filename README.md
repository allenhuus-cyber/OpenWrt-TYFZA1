<div align="center">

# OpenWrt-TYFZA1

**天翼 TYFZA1 光猫 · OpenWrt 固件 · v0.1.0**

PON 光口 · 双频 Wi-Fi 6 · 硬件加速 · 单镜像双机型

<p>
  <a href="https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/releases"><img src="https://img.shields.io/github/v/release/allenhuus-cyber/OpenWrt-TYFZA1?include_prereleases&amp;label=release&amp;color=0f766e" alt="Latest Release"></a>
  <img src="https://img.shields.io/badge/Linux-6.18-1d4ed8" alt="Linux 6.18">
  <a href="COPYING"><img src="https://img.shields.io/badge/license-GPL--2.0-blue" alt="License: GPL-2.0"></a>
</p>

<p>
  <a href="#项目简介">项目简介</a> ·
  <a href="#刷机步骤">刷机步骤</a> ·
  <a href="#基础配置">基础配置</a> ·
  <a href="#反馈与许可">反馈与许可</a> ·
  <a href="RELEASE_NOTES.md">更新日志</a>
</p>

</div>

---

## 项目简介

天翼 TYFZA1（Realtek RTL9617C）的原生 OpenWrt 固件，基于上游
[`LeoooChen/PonWRT-TYFZA1`](https://github.com/LeoooChen/PonWRT-TYFZA1) `v0.9.5-beta`（`7655bfe`）定制，
本仓库版本代号 **0.1.0**。

后续版本均直接发布**编译好的固件**（见 [Releases](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/releases)），
下载后按下文步骤刷入即可，无需自行编译。

| 项目 | 说明 |
| :--- | :--- |
| 固件上游 | `LeoooChen/PonWRT-TYFZA1` `7655bfe`（`v0.9.5-beta`，OpenWrt `r0-79bc56c`，Linux `6.18.55`，`rtl9617c/generic`） |
| 本仓库版本 | `0.1.0`（本仓库独立版本代号，**不是**上游版本） |
| 固件特性 | PON 光口（EPON/10G-EPON/XG-PON/XGS-PON）、双频 Wi-Fi 6、双 PE 硬件加速、同频多 SSID（每射频最多 8 个 BSS） |
| 与上游差异 | 合入作者开发的多 SSID 无线驱动 5 个源码文件（`beacon.h`、`monitor.h`、`pci.c`、`role.h`、`port0.h`）及版本/文档，其余与上游一致 |
| 已知问题 | 上游未修复 BUG 一并继承，见 [docs/upstream-known-issues.md](docs/upstream-known-issues.md) |
| 许可 | GPL-2.0，见 [COPYING](COPYING)、[NOTICE.md](NOTICE.md) |

**支持机型**（单镜像双机型，首次刷机须在 U-Boot 选择对应启动配置）：

| 硬件版本 | 网口 / 光口 | U-Boot 启动配置 |
| :--- | :--- | :--- |
| 全千兆版 | 4× 千兆（`lan1`–`lan4`）+ `pon0` | `conf-1` |
| 2.5G 口版 | 1× 2.5G 蓝口（`lan1`）+ 3× 千兆（`lan2`–`lan4`）+ `pon0` | `conf-0` |

## 刷机步骤

### 1. 下载固件

前往 **[Releases](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/releases)** 下载：

| 文件 | 用途 |
| :--- | :--- |
| `sysupgrade.bin` | U-Boot 首次刷入，或 OpenWrt 升级（主固件） |
| `tyfza1-telnet-install.tar.gz` | 从原厂系统通过 Telnet 安装到备用槽 |
| `tyfza1-apk.tar.gz` | 本版离线 APK 源（含内核模块） |
| `SHA256SUMS` | 校验值，刷前建议核对 |

### 2. 首次刷入（U-Boot）

U-Boot 的安装与恢复方法见 [U-Boot-TYFZA1 安装指南](https://github.com/LeoooChen/U-Boot-TYFZA1#安装)。

1. 断开电源，按住 Reset 再通电，待 PON 与 LOS 灯同时亮起后松开，浏览器访问 `http://192.168.0.1`。
2. **先备份**：在「备份 → 整片 Flash」保存 `nand0-main.bin`（256 MiB）。
3. 在「OpenWrt 启动配置」选择并保存机型：**全千兆版选 `conf-1`，2.5G 版选 `conf-0`**。
4. 在「刷机 → 刷写系统」上传 `sysupgrade.bin` 并刷写。
5. 完成后点击「启动系统」，浏览器访问 `http://192.168.1.1`。

### 3. 日常升级

- LuCI：「系统 → 备份与更新」上传 `sysupgrade.bin`。
- 或 SSH 上传后执行（保留配置）：

  ```sh
  sysupgrade /tmp/sysupgrade.bin
  ```

  需要清空配置时加 `-n`（`sysupgrade -n /tmp/sysupgrade.bin`）。

从 v0.9.3 及更早的上游版本升级时，需先过渡到 v0.9.4 或更新版本（旧升级程序对 rootfs 有 32.09 MiB 限制）。

## 基础配置

首次登录 `http://192.168.1.1` 后先设置管理员密码。

| LuCI 入口 | 说明 |
| :--- | :--- |
| **ONU → 线路与认证** | 选择 PON 制式并填写运营商认证参数（留空沿用原厂值） |
| **ONU → 上网配置 / IPTV 与组播 / 硬件加速** | 设置 WAN（DHCP/PPPoE）、组播与 IGMP Snooping、查看硬件卸载与流表 |
| **网络 → 接口 → 设备** | 在 `pon0` 上创建 802.1Q VLAN（如 `pon0.41`）或 MACVLAN |
| **网络 → 无线** | 默认 `TYFZA1-5G` / `TYFZA1-2.4G`，WPA2 密码 `88888888`；可在此添加扩展 SSID |

2.4 GHz 默认 `HT20`，需要 Wi-Fi 6 或 40 MHz 时手动选 `HE20` / `HE40`。
多 SSID 的配置方法与验证记录见 [docs/mbssid-driver.md](docs/mbssid-driver.md) 与 [docs/mbssid-testing.md](docs/mbssid-testing.md)。

## 反馈与许可

- 问题反馈：本仓库 [Issues](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/issues)；上游固件通用问题也可参考 [上游 Issues](https://github.com/LeoooChen/PonWRT-TYFZA1/issues)
- 固件上游：[LeoooChen/PonWRT-TYFZA1](https://github.com/LeoooChen/PonWRT-TYFZA1)；开源基础：[OpenWrt](https://github.com/openwrt/openwrt)、[PonWrt](https://github.com/pbs05/ponwrt)、[openwrt-pon-userspace](https://github.com/pbs05/openwrt-pon-userspace)
- 本项目采用 [GNU GPL v2](COPYING) 开源。

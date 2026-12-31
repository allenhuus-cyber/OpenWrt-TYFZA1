<div align="center">

# TYFZA1 mbssid 固件

**天翼 TYFZA1 光猫 · 集成同频多 SSID 驱动的 OpenWrt 固件 · v0.1.0**

PON 光口 · 双频 Wi-Fi 6 · 同频多 SSID（每射频最多 8 个 BSS） · 双 PE 硬件加速 · 单镜像双机型

<p>
  <a href="https://github.com/allenhuus-cyber/PonWRT-TYFZA1-mbssid/releases"><img src="https://img.shields.io/github/v/release/allenhuus-cyber/PonWRT-TYFZA1-mbssid?include_prereleases&amp;label=release&amp;color=0f766e" alt="Latest Release"></a>
  <img src="https://img.shields.io/badge/Linux-6.18-1d4ed8" alt="Linux 6.18">
  <a href="COPYING"><img src="https://img.shields.io/badge/license-GPL--2.0-blue" alt="License: GPL-2.0"></a>
</p>

<p>
  <a href="#上游来源">上游来源</a> ·
  <a href="#同频多-ssid">多 SSID</a> ·
  <a href="#上游未修复的bug">未修复 BUG</a> ·
  <a href="#安装与升级">安装与升级</a> ·
  <a href="#基础配置">基础配置</a> ·
  <a href="#自行编译">自行编译</a> ·
  <a href="RELEASE_NOTES.md">更新日志</a>
</p>

</div>

---

独立的社区定制固件，非上游官方发布。把上游 `PonWRT-TYFZA1 v0.9.5-beta` 与本项目作者开发的同频多 SSID 驱动合并编译，
刷一次 `sysupgrade.bin` 即可同时得到 PON、双频 Wi-Fi 6、硬件加速与每射频最多 8 个 BSS 的能力。

## 上游来源

| 项目 | 说明 |
| :--- | :--- |
| 本仓库 | `allenhuus-cyber/PonWRT-TYFZA1-mbssid`，版本代号 **0.1.0** |
| 固件上游 | [`LeoooChen/PonWRT-TYFZA1`](https://github.com/LeoooChen/PonWRT-TYFZA1) `7655bfe`（`v0.9.5-beta`，OpenWrt `r0-79bc56c`，Linux `6.18.55`，`rtl9617c/generic`） |
| 多 SSID 驱动 | 本项目作者开发，独立仓库 [`allenhuus-cyber/TYFZA1-mbssid-driver`](https://github.com/allenhuus-cyber/TYFZA1-mbssid-driver) `d4182cf`（v0.1.1），源码已并入本仓库 |
| 与上游差异 | 仅合并驱动 5 个文件（`beacon.h`、`monitor.h`、`pci.c`、`role.h`、`port0.h`），并更新 `VERSION`、文档与工作流触发；其余代码与上游一致 |
| 许可 | GPL-2.0，详见 [COPYING](COPYING)、[NOTICE.md](NOTICE.md)、[驱动集成说明](docs/mbssid-driver.md) |

- `0.1.0` 是本仓库自身的版本代号，**不是**上游版本；上游固件代码仍为 `v0.9.5-beta`。
- 本 Release 复用同一源码树此前构建并实机验证的固件二进制（未重新编译），因此固件内 `DISTRIB_RELEASE` 仍显示 `0.9.5-mbssid-beta`。

## 核心特性

- **同频多 SSID**：每 radio 最多 8 个 BSS（1 主 + 7 扩展），双频合计最多 16 个 SSID；LuCI 直接添加扩展 AP，无需额外装驱动。
- **PON 与 IPTV**：支持 EPON（上游标注未测试）、10G-EPON、XG-PON、XGS-PON 认证，多组播通道与 IGMP 侦听。
- **双频 Wi-Fi 6**：5 GHz（RTL8852C）HE160，2.4 GHz（RTL8192XB）Wi-Fi 6；支持 AP / Client(STA) / Monitor / 802.11s Mesh。
- **硬件加速与 OpenWrt 生态**：双 Taroko PE + FE/NI/QM 硬件卸载；LuCI + Argon、MACVLAN、SFTP、官方 APK 源、标准 `sysupgrade`。
- **原厂数据保留**：自动读取本机身份/校准，首次迁移自动备份原厂数据并扩展可写空间。

### 支持机型

| 硬件版本 | 无线芯片 | 网口 / 光口 | U-Boot 启动配置 |
| :--- | :--- | :--- | :--- |
| **全千兆版** | RTL8852C (5G) + RTL8192XB (2.4G) | 4× 千兆（`lan1`–`lan4`）+ `pon0` | `conf-1` |
| **2.5G 口版** | RTL8852C (5G) + RTL8192XB (2.4G) | 1× 2.5G 蓝口（`lan1`）+ 3× 千兆（`lan2`–`lan4`）+ `pon0` | `conf-0` |

## 同频多 SSID

驱动由本项目作者开发并已随固件编译，细节与验证数据见 [docs/mbssid-driver.md](docs/mbssid-driver.md)。

在 LuCI **网络 → 无线** 对目标 radio 点击 **添加**：设备选同一 radio，模式选接入点，网络选 `lan`（或已建接口），
填写本机自己的 SSID、密码和**本机独有的本地管理单播 MAC**。同一 radio 下所有 BSS 共用信道与频宽；
保守配置建议先用 **WPA2-PSK / CCMP**、`ieee80211w=0`。`wifi reload` 后客户端短时报「找不到网络」等约 30 秒或重试即可。
**不要复制其它设备的无线配置。**

已验证：2.4G/5G 各主 + 扩展 SSID 冷启动与转发正常；安全组合 13/13（WPA2 / WPA3-SAE / PMF / 混合，单台 Win11 + Intel AX201）；
每 radio 8 BSS 可建立、`ap7` 可连接；30 分钟连续压力无 Oops/WARNING。

限制：2.4 GHz 下行吞吐偏低、重传偏多（原因未定位）；多客户端并发、长稳、UDP/QoS/漫游及其它客户端系统未验证。
详见 [已知问题](docs/upstream-known-issues.md#三本仓库多-ssid-驱动自身的已知限制)。

## 上游未修复的BUG

**本仓库不修复上游问题**，以下 open issue 在刷入后依然存在（截至 2026-12-31，完整说明见 [docs/upstream-known-issues.md](docs/upstream-known-issues.md)）：

| 上游 Issue | 问题 | 影响 |
| :--- | :--- | :--- |
| [#55](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/55) | 5 GHz RTL8852C WCPU SER L1 halt，缺少恢复流程 | 5 GHz 卡死，需重启 |
| [#53](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/53)、[#51](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/51) | XG-PON + PPPoE 经 LAN 外接 AP 下载偏慢（卸载路径约 345 / 绕过流表 603 Mbps） | 外接 AP 下行低于直连 |
| [#52](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/52) | 0.9.1 / 0.9.4 部分线路光口初始化异常（`-110`、`sync_result=0`） | 部分线路 PON 无法初始化 |
| [#50](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/50) | 部分 2.5G 批次（`11DXF30001`）面板灯位错位、拔线灯不灭 | 指示灯与端口不对应 |
| [#39](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/39)、[#45](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/45) | 硬件卸载开启时 LAN RX 丢包持续增加；按特定 IP 的防火墙放行异常 | 游戏/直播等场景丢包 |
| [#25](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/25)、[#19](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/19) | 硬件卸载并发卡死 / 看门狗复位、软重启后 PPPoE 协商失败、周期性断网无日志 | 稳定性风险 |
| [#22](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/22) | 开启 IGMP Snooping 后 IPTV 花屏/卡顿 | IPTV 观看异常 |
| [#57](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/57) | 10G-EPON MAC 认证线路状态长期显示「已注册 · 等待认证」 | 业务正常但状态误导 |
| [#54](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/54) | 固件内 LuCI 落后 snapshot 源，新插件无法运行 | 新版 LuCI 插件异常 |
| [#21](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/21)、[#23](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/23)、[#26](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/26) | 无线中继异常、2.5G 口 Wi-Fi 6 速度不达预期、个别环境千兆仅约 700 Mbps | 视环境复现 |

上游限制同样继承：EPON 未测试；中国区 5 GHz 149–161 最高 80 MHz、165 仅 20 MHz；2.4 GHz 默认 `HT20`；
v0.9.3 及更早的升级程序拒绝超过 32.09 MiB 的 rootfs。

## 安装与升级

前往 **[Releases](https://github.com/allenhuus-cyber/PonWRT-TYFZA1-mbssid/releases)** 下载：

| 文件 | 用途 |
| :--- | :--- |
| `sysupgrade.bin` | U-Boot 首次刷入，或 OpenWrt 升级 |
| `tyfza1-telnet-install.tar.gz` | 从原厂系统通过 Telnet 安装到备用槽 |
| `tyfza1-apk.tar.gz` | 本版离线 APK 源（含内核模块） |
| `SHA256SUMS` | 校验值 |

> 固件已内置多 SSID 驱动，**不需要**再安装 `TYFZA1-mbssid-driver` 的安装包；已有的扩展 SSID 配置可直接保留。

**U-Boot 首次刷机**（U-Boot 安装见 [上游指南](https://github.com/LeoooChen/U-Boot-TYFZA1#安装)）：

1. 断电，按住 Reset 通电，PON/LOS 灯同亮后松开，访问 `http://192.168.0.1`。
2. 刷机前先在「备份 → 整片 Flash」保存 `nand0-main.bin`（256 MiB）。
3. 在「OpenWrt 启动配置」保存机型：全千兆 `conf-1`，2.5G `conf-0`。
4. 「刷机 → 刷写系统」上传 `sysupgrade.bin`，完成后点「启动系统」，访问 `http://192.168.1.1`。

**日常升级**：LuCI「系统 → 备份与更新」上传，或 SSH 执行 `sysupgrade /tmp/sysupgrade.bin`（清空配置加 `-n`）。
从 v0.9.3 及更早版本升级需先过渡到 v0.9.4+（旧升级程序的 32.09 MiB rootfs 限制）。

## 基础配置

首次登录 `http://192.168.1.1` 先设管理员密码。

| LuCI 入口 | 说明 |
| :--- | :--- |
| **ONU → 线路与认证** | 选择 PON 制式并填写认证参数（留空沿用原厂值） |
| **ONU → 上网配置 / IPTV 与组播 / 硬件加速** | 设置 WAN（DHCP/PPPoE）、组播与 IGMP Snooping、查看卸载与流表 |
| **网络 → 接口 → 设备** | 在 `pon0` 上建 802.1Q VLAN（如 `pon0.41`）或 MACVLAN |
| **网络 → 无线** | 配置 2.4G / 5G 及扩展 SSID；默认 `TYFZA1-2.4G` / `TYFZA1-5G`，WPA2 密码 `88888888` |

2.4 GHz 默认 `HT20`，需要 Wi-Fi 6 或 40 MHz 时手动选 `HE20`/`HE40`；每个射频支持 AP / Client / Monitor / Mesh 中一种主模式。

## 自行编译

**GitHub Actions（推荐）**：本仓库的 `Build TYFZA1 firmware` 仅手动触发（`workflow_dispatch`）。
打开 **Actions → Build TYFZA1 firmware → Run workflow**，填写新 `release_tag`（覆盖已有 Release 需勾选 `replace_release`，
只出 Artifact 勾选 `build_only`，自定义软件包用 `config_file`）；完成后在 **Releases** 或 **Artifacts → firmware-and-build-log** 获取固件。
`v0.1.0` 未重新编译，直接复用了此前同一源码树的已验证产物。

> 上游的 `pr-checks.yml` / `network-feedback-checks.yml` 是基于单 BSS 源码的 C 桩回归测试，部分桩测试尚未适配多 SSID
> 新增的结构体与函数；本仓库仅在手动触发或 PR 时运行它们，不影响固件构建与发布。

**本地 Linux 编译**（需 Clang 18、Rust 1.96.1 + `aarch64-unknown-linux-musl`，按 [build-release.yml](.github/workflows/build-release.yml) 准备运行时与签名）：

```sh
sh port/scripts/prepare.sh sources/openwrt
TYFZA1_RUNTIME_INPUTS=/path/to/runtime-inputs TYFZA1_SIGNING_KEYS=/path/to/signing \
  sh port/scripts/build.sh sources/openwrt "$(nproc)"
sh scripts/package_release.sh sources/openwrt artifacts/release
```

驱动已在 `port/overlay/.../rtl_ax_ap/` 中，无需额外打补丁。多 SSID 吞吐与压力数据见驱动仓库 [docs/TESTING.md](https://github.com/allenhuus-cyber/TYFZA1-mbssid-driver/blob/main/docs/TESTING.md)，上游性能数据见上游 README。

## 反馈与许可

- 上游固件问题：[LeoooChen/PonWRT-TYFZA1 Issues](https://github.com/LeoooChen/PonWRT-TYFZA1/issues)
- 多 SSID 驱动问题：[TYFZA1-mbssid-driver Issues](https://github.com/allenhuus-cyber/TYFZA1-mbssid-driver/issues)
- 固件上游：[LeoooChen/PonWRT-TYFZA1](https://github.com/LeoooChen/PonWRT-TYFZA1)；开源基础：[OpenWrt](https://github.com/openwrt/openwrt)、[PonWrt](https://github.com/pbs05/ponwrt)、[openwrt-pon-userspace](https://github.com/pbs05/openwrt-pon-userspace)
- 本项目采用 [GNU GPL v2](COPYING) 开源；多 SSID 驱动由本项目作者开发。

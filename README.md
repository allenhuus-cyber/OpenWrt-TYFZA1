<div align="center">

# TYFZA1 mbssid 固件

**天翼 TYFZA1 光猫 · 集成同频多 SSID 驱动的 OpenWrt 固件 · v0.1.0**

PON 光口 · 双频 Wi-Fi 6 · 同频多 SSID（每射频最多 8 个 BSS） · 双 PE 硬件加速 · 单镜像双机型兼容

<p>
  <a href="https://github.com/allenhuus-cyber/PonWRT-TYFZA1-mbssid/releases"><img src="https://img.shields.io/github/v/release/allenhuus-cyber/PonWRT-TYFZA1-mbssid?include_prereleases&amp;label=release&amp;color=0f766e" alt="Latest Release"></a>
  <img src="https://img.shields.io/badge/Linux-6.18-1d4ed8" alt="Linux 6.18">
  <a href="COPYING"><img src="https://img.shields.io/badge/license-GPL--2.0-blue" alt="License: GPL-2.0"></a>
</p>

<p>
  <a href="#项目说明与上游来源">上游来源</a> ·
  <a href="#核心特性">核心特性</a> ·
  <a href="#同频多-ssidmbssid">多 SSID</a> ·
  <a href="#上游未修复的bug与已知问题">未修复 BUG</a> ·
  <a href="#安装与升级">安装与升级</a> ·
  <a href="#基础配置">基础配置</a> ·
  <a href="#自行编译">自行编译</a> ·
  <a href="RELEASE_NOTES.md">更新日志</a>
</p>

</div>

---

本仓库是一个**独立的社区定制固件项目**，不是 `LeoooChen/PonWRT-TYFZA1` 的官方发布。
它把上游固件与同频多 SSID 无线驱动合并编译：刷一次 `sysupgrade.bin`，即同时得到上游
`v0.9.5-beta` 的全部功能与每射频最多 8 个 BSS 的多 SSID 能力。

## 项目说明与上游来源

| 项目 | 说明 |
| :--- | :--- |
| 本仓库 | `allenhuus-cyber/PonWRT-TYFZA1-mbssid`，独立版本号 **0.1.0** |
| 固件上游 | [`LeoooChen/PonWRT-TYFZA1`](https://github.com/LeoooChen/PonWRT-TYFZA1) 提交 `7655bfe`（`v0.9.5-beta`，OpenWrt `r0-79bc56c`，Linux `6.18.55`，target `rtl9617c/generic`） |
| 驱动来源 | 本项目作者开发的同频多 SSID 驱动（独立驱动仓库 [`allenhuus-cyber/TYFZA1-mbssid-driver`](https://github.com/allenhuus-cyber/TYFZA1-mbssid-driver) 提交 `d4182cf` / v0.1.1，`rtl_ax_ap` 改动），已并入本仓库源码树 |
| 版本号说明 | `0.1.0` 是本仓库自身的版本代号，**不是**上游版本；底层固件代码仍是上游 `v0.9.5-beta` 加上多 SSID 驱动改动 |
| 与上游差异 | 仅合并驱动 5 个源码文件（`beacon.h`、`monitor.h`、`pci.c`、`role.h`、`port0.h`）与版本/文档；其余代码与上游基线一致 |
| 许可 | GPL-2.0；详见 [COPYING](COPYING)、[NOTICE.md](NOTICE.md) 与 [驱动集成说明](docs/mbssid-driver.md) |
| 上游发布记录 | 归档于 [docs/upstream-release-notes.md](docs/upstream-release-notes.md)，本仓库自身记录见 [RELEASE_NOTES.md](RELEASE_NOTES.md) |

**一句话理解**：上游提供光猫的 OpenWrt 固件（PON、双频 Wi-Fi 6、硬件加速、LuCI 等），
本仓库在其上加入同频多 SSID 驱动并重新发布；上游本身的问题不会被本仓库修复（见下文）。

> **关于 0.1.0 的产物**：本 Release 直接复用同一源码树（上游 `7655bfe` + 驱动 `d4182cf`）此前构建并实机验证过的固件二进制，未重新编译。
> 因此固件内 `DISTRIB_RELEASE` / 系统页面仍显示 `0.9.5-mbssid-beta`，仓库与 Release 的版本代号为 `0.1.0`。

## 核心特性

- **同频多 SSID（本仓库特色）**：`rtl_ax_ap` 驱动支持每个 radio 最多 8 个 BSS（1 主 + 7 扩展），双频合计最多 16 个 SSID；在 LuCI 中直接添加扩展 AP 即可使用，无需另行安装驱动。
- **PON 与 IPTV**：支持 EPON（上游标注未测试）、10G-EPON、XG-PON 与 XGS-PON 线路认证，内置多组播通道与 IGMP 侦听管理。
- **双频 Wi-Fi 6（HE160）**：5 GHz（RTL8852C）支持 160 MHz 频宽，2.4 GHz（RTL8192XB）支持 Wi-Fi 6；提供 AP、Client（STA）、Monitor 与 802.11s Mesh 模式。
- **全链路硬件加速**：基于 RTL9617C 双 Taroko PE 核心与 NI/FE/QM 硬件转发引擎，实现有线与无线流量双向硬件卸载，可在 LuCI 查看加速状态与硬件流表计数。
- **原生 OpenWrt 生态**：集成 LuCI 与 Argon 主题，内置 MACVLAN 与 SFTP 服务端，接入官方 APK 软件源并支持标准 `sysupgrade` 升级。
- **原厂数据保留与扩容**：自动读取本机身份、光学校准与射频校准；首次从原厂系统迁移时自动备份原厂数据，并释放多余系统分区扩展可写空间。

### 支持机型

| 硬件版本 | 芯片平台 | 无线芯片 | 机身网口与系统接口 | U-Boot 启动配置 |
| :--- | :--- | :--- | :--- | :--- |
| **全千兆版** | RTL9617C（四核 A55） | RTL8852C (5 GHz) + RTL8192XB (2.4 GHz) | 4× 千兆口（`lan1`–`lan4`）+ 光口（`pon0`） | `conf-1` |
| **2.5G 口版** | RTL9617C（四核 A55） | RTL8852C (5 GHz) + RTL8192XB (2.4 GHz) | 1× 2.5G 蓝口（`lan1`）+ 3× 千兆口（`lan2`–`lan4`）+ 光口（`pon0`） | `conf-0` |

## 同频多 SSID（mbssid）

同频多 SSID 驱动由本项目作者开发，源码已直接并入本仓库并随固件一起编译，完整说明见
[docs/mbssid-driver.md](docs/mbssid-driver.md)。

### 配置方法

进入 LuCI **网络 → 无线**，对要扩展的 radio 点击 **添加**：

1. 设备选择同一个 radio，模式选 **接入点**，网络选 `lan`（或已建接口）。
2. 填写本机自己的 SSID、密码，以及一个**本机独有的本地管理单播 MAC**
   （如 `da:xx:xx:xx:xx:xx`、`8e:xx:xx:xx:xx:xx` 等，不能与主 BSS 或其它 BSS 重复）。
3. 同一 radio 下所有 BSS 共用信道与频宽；保存并应用。
4. 保守配置建议先用 **WPA2-PSK / CCMP**、`ieee80211w=0`；WPA3-SAE、PMF 与 WPA2/WPA3 混合也已验证。

修改安全参数或执行 `wifi reload` 后，客户端（尤其 Windows）可能短时报「找不到网络」，
等待约 30 秒或重试即可，不是加密不兼容。**不要复制其它设备的无线配置。**

### 已验证范围（来自驱动项目 `d4182cf` 与本次集成复核）

- 2.4 GHz / 5 GHz 各主 + 扩展 SSID 冷启动正常，DHCP、HTTP、SSH、反向 ping 通过。
- 安全组合 13/13 通过：WPA2-PSK、PMF 可选/必需、WPA3-SAE、WPA2/WPA3 混合（单台 Windows 11 + Intel AX201）。
- 每 radio 8 个 BSS（全机 16 SSID）可建立，最高索引 `ap7` 可连接；本次实机复核到 3 个 BSS 动态增删。
- 30 分钟连续压力（双向 TCP 各 15 分钟）：无断线、无 ping 丢失、HTTP 全 200、dmesg 无 Oops/WARNING。
- 吞吐参考（单客户端，iperf3 TCP，含光猫 CPU 开销）：5G 单流约 527–763 Mbps、4 流上行 823–1235 Mbps / 下行 764–1119 Mbps；2.4G 单流上行约 82–84 Mbps / 下行约 45–52 Mbps；1GbE 有线基线约 944 / 946 Mbps。

### 限制

- 2.4 GHz 下行吞吐偏低、重传偏多，原因未定位。
- 多客户端并发、超过 30 分钟的长稳、UDP/QoS/漫游、其它客户端系统未验证。
- 详见 [上游未修复 BUG 与已知问题](docs/upstream-known-issues.md#三本仓库多-ssid-驱动自身的已知限制)。

## 上游未修复的BUG与已知问题

**本仓库只合并多 SSID 驱动，不包含对以下上游问题的修复。** 完整列表、链接与影响见
[docs/upstream-known-issues.md](docs/upstream-known-issues.md)。截至 2026-12-31，上游仍开放的主要 BUG 有：

| 上游 Issue | 问题摘要 | 影响 |
| :--- | :--- | :--- |
| [#55](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/55) | 5 GHz RTL8852C WCPU SER L1 halt，缺少 L1 恢复流程 | 5 GHz 射频卡死，需重启恢复 |
| [#53](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/53)、[#51](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/51) | XG-PON + PPPoE 经 LAN 外接 AP 下载偏慢（硬件卸载路径约 345 Mbps，绕过流表约 603 Mbps） | LAN 外接 AP 下行吞吐明显低于直连 |
| [#52](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/52) | 0.9.1 / 0.9.4 部分线路光口初始化异常（`-110`、`sync_result=0`） | 部分线路 PON 无法初始化 |
| [#50](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/50) | 部分 2.5G 批次（`11DXF30001`）面板 LED 灯位错位、拔线灯不灭 | 指示灯与实际端口不对应 |
| [#39](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/39)、[#45](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/45) | 硬件卸载开启时 LAN RX 丢包计数持续增加；按特定 IP 的防火墙放行异常 | 游戏/直播等场景实际丢包 |
| [#25](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/25)、[#19](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/19) | 硬件卸载并发大流量卡死 / 看门狗复位、软重启后 PPPoE 协商失败、周期性断网无日志 | 稳定性风险 |
| [#22](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/22) | 开启 IGMP Snooping 后 IPTV 花屏/卡顿（疑似组播风暴） | IPTV 观看异常 |
| [#57](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/57) | 10G-EPON MAC 认证线路 OLT 不发起 OAM LOID 时，状态长期显示「已注册 · 等待认证」 | 业务可用但状态显示误导 |
| [#54](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/54) | 固件内 LuCI 版本落后 snapshot 软件源，新插件无法运行 | 从 snapshot 安装的新版 LuCI 插件异常 |
| [#21](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/21)、[#23](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/23)、[#26](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/26) | 无线中继（Client）模式异常、部分机型 2.5G 口 Wi-Fi 6 速度不达预期、个别环境千兆仅约 700 Mbps | 视环境复现 |

另外，上游文档标注的限制同样继承：EPON 未测试；中国区 5 GHz 149–161 信道最高 80 MHz、165 信道 20 MHz；
2.4 GHz 出厂默认 `HT20`；旧版（v0.9.4 之前）升级程序拒绝超过 32.09 MiB 的 rootfs。

## 安装与升级

### 1. 下载固件

前往 **[GitHub Releases](https://github.com/allenhuus-cyber/PonWRT-TYFZA1-mbssid/releases)** 获取最新固件：

| 文件 | 说明 |
| :--- | :--- |
| `sysupgrade.bin` | 原生 U-Boot 首次刷入，或 OpenWrt 后续升级 |
| `tyfza1-telnet-install.tar.gz` | 从原厂系统通过 Telnet 安装至备用系统槽 |
| `tyfza1-apk.tar.gz` | 与本版固件匹配的离线 APK 软件源，含内核模块 |
| `SHA256SUMS` | 发布文件 SHA-256 校验值 |

> 本固件已内置多 SSID 驱动，**不需要**再安装 `TYFZA1-mbssid-driver` 的安装包或替换 `.ko`。
> 如果设备之前手动装过多 SSID 驱动，直接保留配置刷入本固件即可，模块会被固件内置版本替换。

### 2. 通过原生 U-Boot 安装（首次刷机）

U-Boot 的安装与恢复网页使用方法与上游一致，详见上游
[U-Boot-TYFZA1 安装指南](https://github.com/LeoooChen/U-Boot-TYFZA1#安装)。要点：

1. 已安装 U-Boot 1.8 的设备：断开电源，按住 Reset 再通电，待 PON 与 LOS 灯同时亮起后松开，访问 `http://192.168.0.1`。
2. 首次刷机前先在 U-Boot「备份 → 整片 Flash」保存 `nand0-main.bin`（256 MiB）。
3. 在「OpenWrt 启动配置」选择并保存机型：**全千兆版选 `conf-1`，2.5G 版选 `conf-0`**。
4. 在「刷机 → 刷写系统」上传 `sysupgrade.bin` 并刷写，完成后点击「启动系统」，访问 `http://192.168.1.1`。

### 3. 日常升级

在 LuCI「系统 → 备份与更新」上传 `sysupgrade.bin`，或 SSH 执行：

```sh
# 保留配置升级
sysupgrade /tmp/sysupgrade.bin

# 清空配置升级
sysupgrade -n /tmp/sysupgrade.bin
```

保留配置升级会沿用已有网络、无线与 ONU 配置。从更早的上游版本（含 v0.9.3 及以前）升级时，
注意旧升级程序对 rootfs 大小的限制（32.09 MiB），必要时先升级到 v0.9.4 或更新版本过渡。

## 基础配置

首次登录 `http://192.168.1.1` 后先设置管理员密码。主要入口：

| LuCI 入口 | 配置项 |
| :--- | :--- |
| **ONU → 线路与认证** | 选择 PON 制式并填写运营商认证参数（MAC、SN 等留空即沿用原厂值） |
| **ONU → 上网配置** | 查看业务接口地址，设置 WAN 的 DHCP 或 PPPoE |
| **ONU → IPTV 与组播** | 查看 OLT 下发组播通道，配置网桥 IGMP Snooping 与组播查询器 |
| **ONU → 硬件加速** | 查看转发引擎状态、硬件流表计数与流量卸载开关 |
| **网络 → 接口 → 设备** | 在 `pon0` 上创建 802.1Q VLAN（如 `pon0.41`）或 MACVLAN |
| **网络 → 无线** | 配置 2.4 GHz / 5 GHz 的 SSID、加密、信道、频宽与扩展 SSID |

- **默认无线**：全新刷入或恢复出厂后默认开启 `TYFZA1-2.4G` 与 `TYFZA1-5G`，WPA2，初始密码 `88888888`。
- **2.4 GHz 兼容性**：默认 `HT20`，需要 Wi-Fi 6 或 40 MHz 时手动选 `HE20` / `HE40`。
- **无线工作模式**：支持 AP、Client（STA）、Monitor 与 802.11s Mesh（每个射频一个主接口）。

## 性能实测（上游参考）

**上游 v0.9.1-beta**：5 GHz HE160 单流下行，UDP 固定 CPU1 1,965.80 Mbps / 固定 CPU2 1,979.01 Mbps，TCP 固定 CPU1 1,757.39 Mbps。

**上游 v0.9.0-beta** iperf3 单流（Mac ↔ TYFZA1，5 GHz HE160）：

| 协议 | 上行（Mac → TYFZA1） | 下行（TYFZA1 → Mac） |
| :--- | ---: | ---: |
| TCP | 1710.6 Mbps | 1766.2 Mbps |
| UDP | 1920.5 Mbps | 1985.5 Mbps |

LibreSpeed：下载 1848 Mbps、上传 1825 Mbps、延迟 2.80 ms、抖动 0.10 ms。
多 SSID 驱动模式的吞吐与压力数据见上文「同频多 SSID」一节；两组数据分别来自上游与驱动项目，
测试条件不同，不可直接横向比较。

## 硬件加速架构

PonWRT-TYFZA1 利用 RTL9617C 内置的两颗 MIPS32 / Taroko 包处理核心（PE），将 PCIe 无线收发直接桥接至
NI / FE / QM 硬件转发管线；5 GHz（RTL8852C）与 2.4 GHz（RTL8192XB）共享双 PE 数据通路，
ARM Cortex-A55 仅负责连接管理、密钥协商、流表下发与例外报文处理。

![Wi-Fi 硬件加速架构：PE0 负责上行，PE1 负责下行及发送完成回收，ARM 负责控制与例外报文](assets/wifi-offload-architecture.png)

- **上行通路（PE0）**：捕获无线 RX 报文并补充 RXBD，完成重排序与 PN/SN 校验后送入 NI；FE 按硬件流表执行 NAT / VLAN / PPPoE 改写并转发至 PON 或 LAN。
- **下行通路（PE1）**：PON / LAN 报文经 FE / NI / QM 进入无线 EPP 队列，由 PE1 选包、执行 A-MSDU 聚合，生成 WD / TXBD 并通过 PCIe 交由无线芯片发送。
- **缓冲回收**：PE1 处理 RPQ 发送完成通知并回收 BID / EQ 缓冲；PE0 依据 NI 消费进度回收上行缓冲并补充 RXBD。
- **职责分离**：无线芯片负责射频收发与加解密，FE 负责网络层硬件改写，双 PE 承担高速数据面转发。

硬件流量卸载首次启动后自动启用，可在「ONU → 硬件加速」调整。核心实现参见
[PE 固件源码](port/pe/rtl9617c-radio-wd.c) 与
[无线驱动源码](port/overlay/target/linux/rtl9617c/files-6.18/drivers/net/wireless/realtek/rtl_ax_ap)。

## 自行编译

### 使用 GitHub Actions（推荐）

工作流与上游一致，会自动获取 OpenWrt 源码与编译依赖、运行时文件与 FIT 签名材料：

1. 在仓库 **Actions** 页面启用工作流（如果是 Fork）。
2. 打开 **Build TYFZA1 firmware → Run workflow**，填写目标 `release_tag`（例如 `v0.1.0`；若该 Release 已存在需勾选 `replace_release`），
   需要只产出 Artifact 不发布 Release 时勾选 `build_only`。
3. 如需自定义软件包，可提交配置文件并在 `config_file` 填相对路径；覆写已有 Release 勾选 `replace_release`。
4. 构建完成后在 **Releases** 或该次运行的 **Artifacts → firmware-and-build-log** 下载固件。

本仓库的 `Build TYFZA1 firmware` 只保留手动触发（`workflow_dispatch`），不会因推送标签自动重复构建。
`v0.1.0` 的 Release 资产直接复用同一源码树此前经该工作流构建并通过实机验证的产物，未重新编译。

> 上游的 `pr-checks.yml` 与 `network-feedback-checks.yml` 是基于**单 BSS 驱动源码**编写的 C 桩回归测试；
> 合入多 SSID 驱动改动后，其中部分桩测试（如 `test_sta_client_lifecycle.py`、`test_wifi_cleanup_nonblocking.py`）
> 尚未适配新增的 MBSSID 结构体与辅助函数。本仓库仅在手动触发或 PR 时运行这两个工作流，不影响固件构建与发布。

### 本地 Linux 环境编译

与上游相同：准备 Linux 环境、**LLVM/Clang 18**、**Rust 1.96.1** 与 `aarch64-unknown-linux-musl` 目标，
按 [build-release.yml](.github/workflows/build-release.yml) 准备运行时文件与 FIT 签名目录后执行：

```sh
sh port/scripts/prepare.sh sources/openwrt
TYFZA1_RUNTIME_INPUTS=/path/to/runtime-inputs \
TYFZA1_SIGNING_KEYS=/path/to/signing \
sh port/scripts/build.sh sources/openwrt "$(nproc)"
sh scripts/package_release.sh sources/openwrt artifacts/release
```

多 SSID 驱动已直接放在 `port/overlay/.../rtl_ax_ap/`，无需额外打补丁或复制文件。

## 参与贡献与反馈

- 上游固件相关的问题请先到 [上游 Issues](https://github.com/LeoooChen/PonWRT-TYFZA1/issues) 检索与反馈；
- 多 SSID 驱动相关的问题请到 [TYFZA1-mbssid-driver Issues](https://github.com/allenhuus-cyber/TYFZA1-mbssid-driver/issues)；
- 本仓库只负责“上游固件 + 多 SSID 驱动”的合并构建与发布，不单独修复上游问题。

## 致谢与许可

- 固件上游：[LeoooChen/PonWRT-TYFZA1](https://github.com/LeoooChen/PonWRT-TYFZA1)（TYFZA1 原生 OpenWrt 固件与 GitHub Actions 构建流程）；
- 开源基础：[OpenWrt](https://github.com/openwrt/openwrt)、[PonWrt](https://github.com/pbs05/ponwrt) 与 [openwrt-pon-userspace](https://github.com/pbs05/openwrt-pon-userspace)。

同频多 SSID 驱动由本项目作者开发，不依赖第三方致谢；相关说明与验证记录见 [docs/mbssid-driver.md](docs/mbssid-driver.md)。

本项目采用 [GNU GPL v2](COPYING) 协议开源；驱动改动与第三方组件遵循各自许可。

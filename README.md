<div align="center">

# OpenWrt-TYFZA1

**天翼 TYFZA1 光猫的原生 OpenWrt 固件 · v0.1.0**

PON 光口 · 双频 Wi-Fi 6 · 双 PE 硬件加速 · 同频 16 SSID

<p>
  <a href="https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/releases"><img src="https://img.shields.io/github/v/release/allenhuus-cyber/OpenWrt-TYFZA1?include_prereleases&amp;label=release&amp;color=0f766e" alt="Latest Release"></a>
  <a href="https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/actions/workflows/build-release.yml"><img src="https://img.shields.io/github/actions/workflow/status/allenhuus-cyber/OpenWrt-TYFZA1/build-release.yml?label=build" alt="Build Status"></a>
  <a href="https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/actions/workflows/repo-checks.yml"><img src="https://img.shields.io/github/actions/workflow/status/allenhuus-cyber/OpenWrt-TYFZA1/repo-checks.yml?label=checks" alt="Repository Checks"></a>
  <img src="https://img.shields.io/badge/Linux-6.18-1d4ed8" alt="Linux 6.18">
  <a href="COPYING"><img src="https://img.shields.io/badge/license-GPL--2.0-blue" alt="License: GPL-2.0"></a>
  <a href="https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/stargazers"><img src="https://img.shields.io/github/stars/allenhuus-cyber/OpenWrt-TYFZA1?color=f5c542" alt="GitHub Stars"></a>
  <a href="https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/commits/main"><img src="https://img.shields.io/github/last-commit/allenhuus-cyber/OpenWrt-TYFZA1?color=64748b" alt="Last Commit"></a>
</p>

<p>
  <a href="#项目简介">项目简介</a> ·
  <a href="#核心特性">核心特性</a> ·
  <a href="#硬件加速架构">硬件加速架构</a> ·
  <a href="#安装与升级">安装与升级</a> ·
  <a href="#基础配置">基础配置</a> ·
  <a href="#常见问题">常见问题</a> ·
  <a href="#从源码构建">从源码构建</a> ·
  <a href="#参与贡献">参与贡献</a> ·
  <a href="#免责声明">免责声明</a> ·
  <a href="#致谢与许可">致谢与许可</a>
</p>

</div>

---

## 项目简介

**OpenWrt-TYFZA1** 是面向中国电信天翼 **TYFZA1**（Realtek RTL9617C 四核 Cortex-A55）光猫的原生 OpenWrt 固件，单镜像同时支持全千兆版与 2.5G 口版。本仓库基于上游 [`LeoooChen/PonWRT-TYFZA1`](https://github.com/LeoooChen/PonWRT-TYFZA1) `v0.9.5-beta`（`7655bfe`，OpenWrt `r0-79bc56c`，Linux `6.18.55`，`rtl9617c/generic`）定制，版本代号 **0.1.0**（独立版本号，**不是**上游版本）。

后续版本均直接发布**编译好的固件**（见 [Releases](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/releases)），下载后按[安装与升级](#安装与升级)刷入即可，无需自行编译。

| 项目 | 说明 |
| :--- | :--- |
| 固件上游 | `LeoooChen/PonWRT-TYFZA1` `7655bfe`（`v0.9.5-beta`） |
| 本仓库版本 | `0.1.0`（固件内 `DISTRIB_RELEASE=0.1.0`） |
| 与上游的核心差异 | 并入作者开发的同频多 SSID 无线驱动（`rtl_ax_ap` 5 个源码文件），随固件编译；其余与上游基线一致 |
| 新增能力 | 每个 radio 最多 8 个 BSS（1 主 + 7 扩展），双频合计最多 16 个 SSID；扩展 SSID 在 LuCI 直接添加，无需另装驱动或安装包 |
| 已知问题 | 上游未修复 BUG 一并继承，见 [docs/upstream-known-issues.md](docs/upstream-known-issues.md) |
| 许可 | GPL-2.0，见 [COPYING](COPYING) 与 [NOTICE.md](NOTICE.md) |

> [!IMPORTANT]
> 本仓库是独立的社区分支，**不是** `LeoooChen/PonWRT-TYFZA1` 的官方发布。首次刷机前请在 U-Boot 中备份整片 Flash（`nand0-main.bin`），并认真阅读[已知问题与限制](docs/upstream-known-issues.md)。

## 核心特性

| 能力 | 说明 |
| :--- | :--- |
| 📡 **PON 与 IPTV** | 支持 EPON（未测试）、10G-EPON、XG-PON 与 XGS-PON 线路认证；内置多组播通道与 IGMP 侦听管理 |
| 📶 **双频 Wi-Fi 6（HE160）** | 5 GHz（RTL8852C）支持 160 MHz 频宽；2.4 GHz（RTL8192XB）支持 Wi-Fi 6；提供 AP、Client（STA）、Monitor 与 802.11s Mesh 模式 |
| 🧩 **同频多 SSID** | 本仓库新增：每 radio 最多 8 BSS、双频合计 16 SSID，主/扩展 SSID 共用信道与频宽；详见 [docs/mbssid-driver.md](docs/mbssid-driver.md) |
| 🚀 **全链路硬件加速** | 基于 RTL9617C 双 Taroko PE 核心与 NI/FE/QM 硬件转发引擎，有线与无线流量双向硬件卸载，并在 LuCI 实时展示加速状态与流表计数 |
| 🖥️ **原生 OpenWrt 生态** | 集成 LuCI 管理界面与 Argon 主题，内置 MACVLAN 与 SFTP 服务端，接入官方 APK 软件源并支持标准 `sysupgrade` 升级 |
| 📦 **本地离线 APK 源** | 每次发布附带同版本编译的 `tyfza1-apk.tar.gz`，含可选内核模块与依赖，按需 `apk add` |
| 💾 **原厂数据保留与扩容** | 自动读取本机身份、光学校准与射频校准；首次从原厂迁移时自动备份原厂数据，并释放多余系统分区扩展可写空间 |

### 支持机型

| 硬件版本 | 芯片平台 | 无线芯片 | 机身网口与系统接口 | U-Boot 启动配置 |
| :--- | :--- | :--- | :--- | :--- |
| **全千兆版** | RTL9617C（四核 A55） | RTL8852C (5 GHz) + RTL8192XB (2.4 GHz) | 4× 千兆口（`lan1`–`lan4`）+ 光口（`pon0`） | `conf-1` |
| **2.5G 口版** | RTL9617C（四核 A55） | RTL8852C (5 GHz) + RTL8192XB (2.4 GHz) | 1× 2.5G 蓝口（`lan1`）+ 3× 千兆口（`lan2`–`lan4`）+ 光口（`pon0`） | `conf-0` |

## 硬件加速架构

RTL9617C 内置两颗 MIPS32 / Taroko 包处理核心（PE），将 PCIe 无线收发直接桥接至 NI / FE / QM 硬件转发管线；5 GHz 与 2.4 GHz 共享双 PE 数据通路，ARM Cortex-A55 仅负责连接管理、密钥协商、流表下发与例外报文处理。

<p align="center">
  <img src="assets/wifi-offload-architecture.png" alt="Wi-Fi 硬件加速架构：PE0 负责上行，PE1 负责下行及发送完成回收，ARM 负责控制与例外报文" width="820">
</p>

- **上行通路（PE0）**：捕获无线 RX 报文并补充 RXBD，完成重排序与 PN/SN 校验后送入 NI；FE 按硬件流表执行 NAT / VLAN / PPPoE 改写并转发至 PON 或 LAN。
- **下行通路（PE1）**：PON / LAN 报文经 FE / NI / QM 进入无线 EPP 队列，由 PE1 选包、执行 A-MSDU 聚合，生成 WD / TXBD 并通过 PCIe 交由无线芯片发送。
- **缓冲回收**：PE1 处理 RPQ 发送完成通知并回收 BID / EQ 缓冲；PE0 依据 NI 消费进度回收上行缓冲并补充 RXBD。
- **职责分离**：无线芯片负责射频收发与加解密，FE 负责网络层硬件改写，双 PE 承担高速数据面转发。

<details>
<summary><strong>性能参考（上游 PonWRT-TYFZA1 实测数据）</strong></summary>

> 以下为**上游** `PonWRT-TYFZA1` `v0.9.0-beta` / `v0.9.1-beta` 的实机数据，本仓库未重复测试，仅供参考。
> 测试条件：Mac 通过 5 GHz Wi-Fi 6（160 MHz）连接 TYFZA1；iperf3 单流 20 秒，取接收端均值。

| 协议 | 上行 · Mac → TYFZA1（Mbps） | 下行 · TYFZA1 → Mac（Mbps） |
| :--- | ---: | ---: |
| **TCP** | **1710.6** | **1766.2** |
| **UDP** | **1920.5** | **1985.5** |

`v0.9.1-beta`：UDP 固定 CPU1 为 1,965.80 Mbps、固定 CPU2 为 1,979.01 Mbps、TCP 固定 CPU1 为 1,757.39 Mbps。
LibreSpeed 测速：下载 **1848 Mbps** · 上传 **1825 Mbps** · 延迟 **2.80 ms** · 抖动 **0.10 ms**。

<p align="center">
  <a href="assets/librespeed-0.9.0-beta.png">
    <img src="assets/librespeed-0.9.0-beta.png" width="380" alt="LibreSpeed 测速：下载 1848 Mbps，上传 1825 Mbps，延迟 2.80 ms，抖动 0.10 ms">
  </a>
</p>

</details>

## 安装与升级

### 1. 下载固件

前往 **[Releases](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/releases)** 获取最新固件：

| 文件 | 用途 |
| :--- | :--- |
| `sysupgrade.bin` | U-Boot 首次刷入，或 OpenWrt 升级（主固件） |
| `tyfza1-telnet-install.tar.gz` | 从原厂系统通过 Telnet 安装到备用槽 |
| `tyfza1-apk.tar.gz` | 本版离线 APK 源（含内核模块与配套依赖） |
| `SHA256SUMS` | 发布文件 SHA-256 校验值，刷前建议核对 |
| `PonWRT-TYFZA1-source.tar.gz` | 对应版本的完整源码快照（GPL-2.0 合规） |
| `COPYING` | GNU GPL v2 许可文本 |

下载后可在同一目录执行校验：

```sh
sha256sum -c SHA256SUMS
```

### 2. 首次刷入（U-Boot）

U-Boot 的安装与恢复方法见 [U-Boot-TYFZA1 安装指南](https://github.com/allenhuus-cyber/U-Boot-TYFZA1#安装)。

1. 断开电源，按住 Reset 再通电，待 PON 与 LOS 灯同时亮起后松开；电脑用网线接**普通千兆口**，浏览器访问 `http://192.168.0.1`。
2. **先备份**：在「备份 → 整片 Flash」保存 `nand0-main.bin`（256 MiB）。
3. 在「OpenWrt 启动配置」选择并保存机型：**全千兆版选 `conf-1`，2.5G 版选 `conf-0`**。
4. 在「刷机 → 刷写系统」上传 `sysupgrade.bin` 并刷写。
5. 完成后点击「启动系统」，浏览器访问 `http://192.168.1.1`。

> [!NOTE]
> 首次从原厂系统启动时，固件会自动将原厂配置、校准与应用数据保存为双份压缩副本，随后移除原厂系统卷并将剩余闪存分配给 OpenWrt 可写空间。需要保留原厂恢复能力时，请务必先完成第 2 步的整片备份。

### 3. 从原厂系统 Telnet 安装（可选）

适合仍运行原厂系统、且不想先更换 U-Boot 的设备。先按 [U-Boot-TYFZA1 安装指南](https://github.com/allenhuus-cyber/U-Boot-TYFZA1#安装) 开启原厂系统的 Telnet，把 `tyfza1-telnet-install.tar.gz` 传到 `/tmp` 并解压，在 Telnet 中进入解压目录执行：

```sh
sh install.sh
```

脚本会核对本机启动槽与分区布局，将固件写入**未使用的备用槽**并设置下次从该槽启动，随后重启进入 OpenWrt。该方式仅适用于未迁移的原厂备用槽；迁移完成后请统一使用 `sysupgrade` 升级。

### 4. 日常升级

- LuCI：「系统 → 备份与更新」上传 `sysupgrade.bin`。
- 或 SSH 上传后执行（保留配置）：

  ```sh
  sysupgrade /tmp/sysupgrade.bin
  ```

  需要清空配置时加 `-n`（`sysupgrade -n /tmp/sysupgrade.bin`）。

从 v0.9.3 及更早的上游版本升级时，需先过渡到 v0.9.4 或更新版本（旧升级程序对 rootfs 有 32.09 MiB 限制）。

## 基础配置

首次登录 `http://192.168.1.1` 后**先设置管理员密码**。默认热点为 `TYFZA1-5G` / `TYFZA1-2.4G`，WPA2 初始密码 `88888888`，请尽快修改。

| LuCI 入口 | 说明 |
| :--- | :--- |
| **ONU → 线路与认证** | 选择 PON 制式并填写运营商认证参数（留空沿用原厂值） |
| **ONU → 上网配置 / IPTV 与组播 / 硬件加速** | 设置 WAN（DHCP/PPPoE）、组播与 IGMP Snooping、查看硬件卸载与流表 |
| **网络 → 接口 → 设备** | 在 `pon0` 上创建 802.1Q VLAN（如 `pon0.41`）或 MACVLAN 虚拟接口 |
| **网络 → 无线** | 配置 `TYFZA1-5G` / `TYFZA1-2.4G` 的 SSID、加密、信道与频宽；添加扩展 SSID |
| **系统 → 软件包 / 挂载点** | 通过 APK 安装应用；管理 USB 存储挂载 |

- **2.4 GHz 默认 `HT20`**：为兼容旧设备，需要 Wi-Fi 6 或 40 MHz 时请手动选择 `HE20` / `HE40`。
- **5 GHz 频宽**：中国区 149/153/157/161 信道最高 80 MHz，165 信道 20 MHz；旧配置超标时 AP 会自动降频宽。
- **软件包管理**：固件内置 OpenWrt 官方 snapshot 软件源与本地离线 APK 源，可 `apk update && apk add htop iperf3`；兼容性细节见 [port/APK_COMPATIBILITY.md](port/APK_COMPATIBILITY.md)。

### 同频多 SSID（mbssid）

- 每个 radio 支持最多 8 个 BSS（1 个主 BSS + 7 个扩展 BSS），两个频段合计最多 16 个 SSID。
- 扩展 SSID 在 LuCI **「网络 → 无线」** 添加：设备选同一 radio、模式接入点、网络选 `lan`（或已建接口），填写**本机自己的 SSID、密码**和一个**本机独有的本地管理单播 MAC**。
- 同一 radio 下所有 BSS 共用信道与频宽；保守配置建议先用 WPA2-PSK / CCMP、`ieee80211w=0`。
- 不要复制其它设备的无线配置，也不要把留有多 SSID 的配置交给不支持多 BSS 的原厂驱动使用。
- 启动后可自检两个射频的 MBSSID 状态：

  ```sh
  for d in /sys/bus/pci/devices/*/radio_port; do echo "$d:"; head -1 "$d"; done
  ```

  正常时可见 `port0_ready=1`、`MBID_MAX=7`，`MBID_EN` 随启用的 BSS 数量变化（如 2 个 BSS 为 `0x0003`，3 个为 `0x0007`）。

集成说明见 [docs/mbssid-driver.md](docs/mbssid-driver.md)，完整验证方法与限制见 [docs/mbssid-testing.md](docs/mbssid-testing.md)。

## 常见问题

<details>
<summary><strong>这个仓库和上游 PonWRT-TYFZA1 是什么关系？修复了上游 BUG 吗？</strong></summary>

本仓库基于上游 `v0.9.5-beta`（`7655bfe`）定制，**只合并了同频多 SSID 无线驱动**并重写了版本与文档。上游未修复的 BUG（硬件卸载、PON 初始化、指示灯映射等）**本仓库同样存在**，完整列表见 [docs/upstream-known-issues.md](docs/upstream-known-issues.md)。
</details>

<details>
<summary><strong>首次刷机卡在恢复网页 / 启动后没有网络？</strong></summary>

确认三点：① 网线接在普通千兆 LAN 口（2.5G 版请接 LAN2–LAN4）；② 已在 U-Boot「OpenWrt 启动配置」中保存了与硬件一致的机型（全千兆 `conf-1` / 2.5G 口版 `conf-0`）；③ 电脑已重新获取 `192.168.1.x` 地址。仍无法启动时，可在 U-Boot 恢复网页重新刷入 `sysupgrade.bin` 或恢复整片备份。
</details>

<details>
<summary><strong>为什么 2.4 GHz 默认不是 Wi-Fi 6 / 40 MHz？</strong></summary>

出厂配置为保证旧手机与物联网设备能发现 SSID，2.4 GHz 默认 `HT20`。需要 Wi-Fi 6 或 40 MHz 时，在「网络 → 无线」手动把 2.4 GHz 的频宽/模式改为 `HE20` 或 `HE40` 即可。
</details>

<details>
<summary><strong>添加的扩展 SSID 搜不到或连不上？</strong></summary>

请检查：① 扩展 SSID 使用本机独有的本地管理单播 MAC，不能与主 BSS 或其他设备重复；② 同一 radio 下信道与频宽由主 BSS 决定；③ `wifi reload` 或修改安全参数后，Windows 客户端可能短时报「找不到网络」，等待约 30 秒或重试即可（非加密不兼容）。保守配置建议先用 WPA2-PSK / CCMP、`ieee80211w=0`。
</details>

<details>
<summary><strong>2.4 GHz 下行速度为什么只有 40–52 Mbps？</strong></summary>

这是多 SSID 驱动开发期已记录的限制（单流下行约 40–52 Mbps、重传偏多，原因未定位；上行约 82–84 Mbps 正常），详见[已知限制](docs/upstream-known-issues.md#三本仓库多-ssid-驱动自身的已知限制)。其余未验证项（多客户端并发、长时间稳定性、macOS/Android 客户端等）同样记录在该文档中。
</details>

<details>
<summary><strong>升级时提示镜像过大 / 升级失败？</strong></summary>

v0.9.4 之前的旧升级程序对 rootfs 有 32.09 MiB 限制，需先过渡到 v0.9.4 或更新版本。另外首次从原厂迁移完成前可用空间较小，建议完成迁移后再做大版本升级。
</details>

<details>
<summary><strong>如何安装额外的软件或内核模块？</strong></summary>

固件已预置 OpenWrt 官方 snapshot 软件源公钥，可直接 `apk update && apk add <包名>`（如 `htop`、`iperf3`）。发布包 `tyfza1-apk.tar.gz` 是与固件同一次构建的离线 APK 源，含可选内核模块与依赖；Cortex-A55 用户态也可运行官方 `aarch64_cortex-a53` 软件包。细节见 [port/APK_COMPATIBILITY.md](port/APK_COMPATIBILITY.md)。
</details>

<details>
<summary><strong>默认登录信息是什么？</strong></summary>

管理地址 `http://192.168.1.1`（首次登录后请设置密码）；默认 Wi-Fi 为 `TYFZA1-5G` 与 `TYFZA1-2.4G`，WPA2 初始密码 `88888888`，请尽快修改。U-Boot 恢复网页地址为 `http://192.168.0.1`。
</details>

## 从源码构建

### 使用 GitHub Actions（推荐）

[`.github/workflows/build-release.yml`](.github/workflows/build-release.yml) 会自动准备编译依赖、锁定版本的 OpenWrt 源码、运行时文件与 FIT 签名材料，无需本地 Linux 环境：

1. **Fork** 本仓库，并在 Fork 仓库的 **Actions** 页面启用工作流；
2. 打开 **Build TYFZA1 firmware → Run workflow**：
   - `release_tag`：发布标签（如 `v0.1.0`，必须指向所选提交）；只编译时留空并勾选 `build_only`；
   - `config_file`：可选，仓库内自定义 OpenWrt 配置文件路径；
   - `replace_release`：重建并覆盖已存在的 Release 附件；
3. 完成后在 **Releases** 或该次运行的 **Artifacts → firmware-and-build-log** 下载固件与日志。

> [!TIP]
> 工作流默认使用公开的测试用 FIT 签名私钥；在自己的 Fork 中可配置仓库 Secret `TYFZA1_FIT_SIGNING_KEY` 使用自己的密钥签名。

<details>
<summary><strong>本地 Linux 环境编译</strong></summary>

依赖与 [build-release.yml](.github/workflows/build-release.yml) 一致：LLVM/Clang 18、Rust 1.96.1（`aarch64-unknown-linux-musl` 目标）、`build-essential`、`device-tree-compiler`、`u-boot-tools`、`swig`、`python3-pyelftools` 等。准备好运行时文件与签名目录（`dev.key`）后，在仓库根目录执行：

```sh
sh port/scripts/prepare.sh sources/openwrt
TYFZA1_CARGO="$(rustup which --toolchain 1.96.1 cargo)" \
TYFZA1_RUNTIME_INPUTS=/path/to/runtime-inputs \
TYFZA1_SIGNING_KEYS=/path/to/signing \
sh port/scripts/build.sh sources/openwrt "$(nproc)"
sh scripts/package_release.sh sources/openwrt artifacts/release
```

自定义软件包：

```sh
sh port/scripts/sync-overlay.sh sources/openwrt
sh scripts/prepare_luci_feeds.sh sources/openwrt
make -C sources/openwrt menuconfig
```

也可通过环境变量 `TYFZA1_CONFIG` 指定配置文件；同步脚本会自动合并 `port/configs/tyfza1-compat.config` 中的依赖（`=y` 预装，`=m` 打包进本地源）。本地编译后的静态自检可先运行 `python3 scripts/check_repository.py`。

</details>

## 已知问题与文档

| 文档 | 内容 |
| :--- | :--- |
| [docs/upstream-known-issues.md](docs/upstream-known-issues.md) | 上游未修复 BUG、上游文档限制、多 SSID 驱动验证边界 |
| [docs/mbssid-driver.md](docs/mbssid-driver.md) | 同频多 SSID 驱动集成说明、使用方式与自检 |
| [docs/mbssid-testing.md](docs/mbssid-testing.md) | 多 SSID 验证记录（归档） |
| [docs/sta-hardware-offload.md](docs/sta-hardware-offload.md) | STA 客户端硬件加速实现与验证记录 |
| [docs/flowtable-work-lifetime-20261031.md](docs/flowtable-work-lifetime-20261031.md) | 流表 worker 生命周期与自动重启问题记录 |
| [docs/upstream-release-notes.md](docs/upstream-release-notes.md) | 上游发布记录归档（截至 `v0.9.5-beta`） |
| [port/BOARD_VARIANTS.md](port/BOARD_VARIANTS.md) | 双机型镜像与 U-Boot 启动配置 |
| [port/APK_COMPATIBILITY.md](port/APK_COMPATIBILITY.md) | A53 软件包兼容与本地 APK 源说明 |
| [RELEASE_NOTES.md](RELEASE_NOTES.md) | 本仓库版本更新日志 |

## 参与贡献

欢迎通过以下方式参与共建：

- **问题反馈**：使用 [Issue 模板](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/issues/new/choose) 提交，附固件版本、机型、复现步骤与脱敏日志；
- **代码贡献**：欢迎提交 Pull Request，流程与规范见 [CONTRIBUTING.md](CONTRIBUTING.md)；
- **使用支持**：提问前请先查看 [SUPPORT.md](SUPPORT.md) 与[常见问题](#常见问题)；
- **安全漏洞**：请勿公开提交，通过 [GitHub 私密漏洞报告](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/security/advisories/new) 反馈，详见 [SECURITY.md](SECURITY.md)；
- **社区准则**：参与本项目即表示同意遵守 [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)。

仓库自检（Python 3 + PyYAML，可选 `sh`）在每次 Push / PR 时自动运行：

```sh
python3 scripts/check_repository.py
python3 scripts/test_release_notes.py
```

## 免责声明

- 刷机存在风险（变砖、配置与数据丢失、失去原厂保修等）。请先阅读[已知问题与限制](docs/upstream-known-issues.md)并**在 U-Boot 中备份整片 Flash**，再自行决定是否刷入。
- 本项目按 [GPL-2.0](COPYING) “按现状”提供，不附带任何明示或暗示的担保；因使用、误用或无法使用本固件造成的任何直接或间接损失，由使用者自行承担。
- 本仓库是独立社区分支，不代表上游作者、Realtek 或运营商立场；固件中的第三方组件与设备原厂微码遵循其各自许可协议。

## 致谢与许可

- 感谢 [`LeoooChen/PonWRT-TYFZA1`](https://github.com/LeoooChen/PonWRT-TYFZA1) 提供 TYFZA1 原生 OpenWrt 移植与发布基础；
- 感谢 [`allenhuus-cyber/U-Boot-TYFZA1`](https://github.com/allenhuus-cyber/U-Boot-TYFZA1) 与 [`pbs05/uboot-an758x`](https://github.com/pbs05/uboot-an758x) 提供 U-Boot 安装、恢复网页与前端实现；
- 感谢 [OpenWrt](https://github.com/openwrt/openwrt) 提供开源路由器系统基础；
- 感谢 [PonWrt](https://github.com/pbs05/ponwrt) 与 [openwrt-pon-userspace](https://github.com/pbs05/openwrt-pon-userspace) 提供 PON 集成架构与开源 OMCI 协议引擎实现。

本项目采用 [GNU GPL v2](COPYING) 开源；驱动改动按 GPL-2.0-only 分发，第三方组件与设备原厂微码遵循其各自许可协议。详见 [NOTICE.md](NOTICE.md)。

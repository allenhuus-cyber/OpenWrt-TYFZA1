# 同频多 SSID（mbssid）驱动集成说明

本仓库在上游 **PonWRT-TYFZA1 v0.9.5-beta** 的基础上，并入本项目作者开发的
`rtl_ax_ap` 同频多 SSID 驱动（独立驱动仓库 `allenhuus-cyber/TYFZA1-mbssid-driver`），
由 GitHub Actions 与固件一起编译。刷入发布的 `sysupgrade.bin` 即自带多 BSS 驱动，
不需要再单独安装 `.ko` 或驱动安装包。

## 来源与基线

| 项目 | 版本 / 提交 |
| :--- | :--- |
| 固件上游 | `LeoooChen/PonWRT-TYFZA1` `7655bfe53c8e68815564b9eecadc30ee0f35d011`（`v0.9.5-beta`） |
| 驱动来源 | 本项目作者开发；独立驱动仓库 `allenhuus-cyber/TYFZA1-mbssid-driver` `d4182cf555aed76515cbbb5ecf2e41ac34878a0a`（v0.1.1） |
| 驱动路径 | `port/overlay/target/linux/rtl9617c/files-6.18/drivers/net/wireless/realtek/rtl_ax_ap/` |

驱动目录整体取自 `TYFZA1-mbssid-driver` 仓库的 `driver/rtl_ax_ap/`（74 个文件），
其中相对上游快照修改的 5 个文件为 `beacon.h`、`monitor.h`、`pci.c`、`role.h`、`port0.h`，
其余文件与上游一致；行尾统一为 LF。

> 驱动仓库中的 `patches/rtl_ax_ap_multibss_final.diff` 将 `port0.h` 作为新文件处理，
> 与仓库内最终驱动目录（含 port 0 MBID 初始化 4 行）不一致，因此本仓库以 `driver/rtl_ax_ap/` 为准。

## 功能范围

- 每个 radio 支持最多 8 个 BSS（1 个主 BSS + 7 个扩展 BSS），两个频段合计最多 16 个 SSID。
- 驱动增加了扩展 BSS 状态、MBID / self-role 映射、每 BSS 的 beacon 模板与 BSSID CAM 处理、
  组播密钥与 TX 路由、接口生命周期处理，以及 port-0 MBSSID 寄存器初始化
  （`0xC568` 最大 MBID 与使能位随 BSS 启停更新）。

## 使用方式

刷入本仓库固件后，默认仍只有每个 radio 的主 SSID。扩展 SSID 在 LuCI
**网络 → 无线** 中添加：设备选同一 radio、模式接入点、网络选 `lan`（或已建接口），
填写本机自己的 SSID、密码和一个本机独有的本地管理单播 MAC。

- 保守配置建议先用 WPA2-PSK / CCMP、`ieee80211w=0`；WPA3-SAE、PMF 与 WPA2/WPA3 混合也已在驱动项目验证。
- 同一 radio 下的所有 BSS 共用同一信道与频宽。
- 不要复制其他设备的无线配置；不要把留有多 SSID 的配置交给不支持多 BSS 的原厂驱动使用。

## 硬件初始化与自检

启动后可以查看两个射频的 MBSSID 状态：

```sh
for d in /sys/bus/pci/devices/*/radio_port; do echo "$d:"; head -1 "$d"; done
```

多 BSS 正常工作时可见 `port0_ready=1`、`MBID_MAX=7`，`MBID_EN` 随当前启用的 BSS 数量变化
（例如每 radio 2 个 BSS 为 `0x0003`，临时增加第 3 个 BSS 后变为 `0x0007`，删除后恢复 `0x0003`）。

## 验证状态

来自驱动项目的验证以及本仓库 v0.1.0 构建的实机复核：

- 作者的驱动项目验证：2.4 GHz / 5 GHz 各主 + 扩展 SSID 冷启动通过；WPA2/WPA3/PMF 组合 13/13 通过；
  每 radio 8 BSS（全机 16 SSID）可建立；30 分钟连续压力无 Oops/WARNING；吞吐与限制见下。
- 本仓库 v0.1.0：在 TYFZA1 上刷入并冷启动，两个 radio 各 2 个 BSS 自动上线，
  `MBID_MAX=7 MBID_EN=0x0003`；临时添加 `phy0-ap2` 后 `MBID_EN=0x0007`、dmesg 出现
  `extra AP BSS mbid=2 ... ready/started`，删除后恢复；全程无 Oops/BUG/WARNING。

未验证项与已知限制（2.4 GHz 下行重传偏多原因未定位、多客户端并发、长稳、其它客户端系统等）
统一记录在 [有限验证范围](upstream-known-issues.md#三本仓库多-ssid-驱动自身的已知限制)。

## 许可

驱动与修改沿用 `GPL-2.0-only`，与上游仓库及驱动项目一致；
详见 [COPYING](../COPYING) 与驱动项目
[NOTICE.md](https://github.com/allenhuus-cyber/TYFZA1-mbssid-driver/blob/main/NOTICE.md)。

## v0.1.0

首个版本，基于上游 `PonWRT-TYFZA1 v0.9.5-beta`（`7655bfe`，OpenWrt `r0-79bc56c`，Linux `6.18.55`）。

### 新增

- 同频多 SSID（mbssid）支持：并入 `rtl_ax_ap` 无线驱动改动（`beacon.h`、`monitor.h`、`pci.c`、`role.h`、`port0.h`），随固件一起编译，无需另行安装驱动模块或安装包。
- 每 radio 最多 8 个 BSS（1 主 + 7 扩展），双频合计最多 16 个 SSID；扩展 SSID 可在 LuCI「网络 → 无线」中为同一 radio 添加扩展 AP 直接使用。

### 固件与发布

- 固件版本代号 `0.1.0`（`DISTRIB_RELEASE=0.1.0`）。
- 发布附件：`sysupgrade.bin`、`tyfza1-telnet-install.tar.gz`、`tyfza1-apk.tar.gz`、`SHA256SUMS`、`COPYING`、`PonWRT-TYFZA1-source.tar.gz`（对应版本的完整源码快照）。
- 刷机步骤与基础配置见 [README](README.md)，多 SSID 使用与自检见 [docs/mbssid-driver.md](docs/mbssid-driver.md)。

### 已知限制

- 上游 `v0.9.5-beta` 未修复的问题一并继承，见 [docs/upstream-known-issues.md](docs/upstream-known-issues.md)。
- 多 SSID 驱动的验证边界（2.4 GHz 下行吞吐偏低、多客户端并发与长时间稳定性未验证等）同样记录于该文档。

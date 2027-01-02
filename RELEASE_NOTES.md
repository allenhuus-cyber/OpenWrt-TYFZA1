## v0.1.1

PON 用户态控制面 Rust 化重构，功能与对外接口保持兼容。

### 改进

- `tyfza1-pon-control` 的 `pon-oamd`、`pon-omcid`、`pon-identity` 由 C 改写为 Rust（同一 Cargo workspace，含 `omci`、`config`、`support`、`oam`、`oamd`、`omcid`、`identity` 七个包），构建产物为静态链接的 aarch64 musl 可执行文件。
- 去掉对 `libuci`、`libgcc` 与 C 交叉编译器的构建依赖；UCI 读取由只读解析器完成，OMCI 引擎保留原有 C ABI 与 `libtyfza1_omci.a` 供主机测试使用。
- 原 C 单元测试断言迁移为 45 个 Rust 单元测试，并加入仓库检查工作流。

### 固件与发布

- 固件版本代号 `0.1.1`（`DISTRIB_RELEASE=0.1.1`）。
- 发布附件与 `0.1.0` 相同：`sysupgrade.bin`、`tyfza1-telnet-install.tar.gz`、`tyfza1-apk.tar.gz`、`SHA256SUMS`、`COPYING`、`PonWRT-TYFZA1-source.tar.gz`。
- 守护进程接口兼容性说明见 [port/packages/tyfza1-pon-control/README.md](port/packages/tyfza1-pon-control/README.md)。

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

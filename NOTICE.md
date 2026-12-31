# NOTICE

本仓库是一个独立的社区定制固件项目，**不是 `LeoooChen/PonWRT-TYFZA1` 的官方发布**，
也不代表上游作者或 Realtek 的认可。

## 上游来源

- 固件上游：`LeoooChen/PonWRT-TYFZA1` — 天翼 TYFZA1（Realtek RTL9617C）原生 OpenWrt 移植
  - 仓库：<https://github.com/LeoooChen/PonWRT-TYFZA1>
  - 基线提交：`7655bfe53c8e68815564b9eecadc30ee0f35d011`（`v0.9.5-beta`）
- 驱动来源：本项目作者开发的 rtl_ax_ap 同频多 SSID 驱动（本项目作者维护的独立驱动仓库）
  - 仓库：<https://github.com/allenhuus-cyber/TYFZA1-mbssid-driver>
  - 来源提交：`d4182cf555aed76515cbbb5ecf2e41ac34878a0a`（v0.1.1）
  - 修改内容：`drivers/net/wireless/realtek/rtl_ax_ap` 下 5 个源码文件（`beacon.h`、`monitor.h`、`pci.c`、`role.h`、`port0.h`）

## 与上游的差异

- 无线驱动：并入本项目作者开发的同频多 SSID 驱动改动，随固件编译。
- 版本标识：本仓库独立版本号 `0.1.0`（`VERSION`）；`v0.1.0` Release 复用已验证构建，固件内 `DISTRIB_RELEASE` 仍显示 `0.9.5-mbssid-beta`。
- 文档：README、RELEASE_NOTES 与 docs 由本仓库重写；上游发布记录归档在 `docs/upstream-release-notes.md`。
- 除上述内容外，固件其余代码与上游基线提交一致；上游未修复的问题一并继承，见 `docs/upstream-known-issues.md`。

## 许可

固件源码沿用上游的 **GPL-2.0**（见 `COPYING`）；驱动改动按 **GPL-2.0-only** 分发，
包括上游快照中未带 SPDX 标记的自动生成文件 `pe-tx-code.h`。
第三方组件与设备原厂微码遵循其各自许可协议。

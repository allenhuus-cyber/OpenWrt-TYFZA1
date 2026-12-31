## v0.1.0

- 首个版本，基于上游 `PonWRT-TYFZA1 v0.9.5-beta`（`7655bfe`）。
- 新增同频多 SSID 支持：合入作者开发的 `rtl_ax_ap` 多 BSS 驱动（来源提交 `d4182cf`）并随固件一起编译，每 radio 最多 8 个 BSS（1 主 + 7 扩展），双频合计最多 16 个 SSID。
- 扩展 SSID 可在 LuCI「网络 → 无线」中为同一 radio 添加扩展 AP 直接使用，无需另行安装驱动模块或安装包。
- 版本代号 `0.1.0`；固件二进制复用已验证构建，固件内 `DISTRIB_RELEASE` 仍显示 `0.9.5-mbssid-beta`。

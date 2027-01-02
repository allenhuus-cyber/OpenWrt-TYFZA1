# 获取支持

感谢使用 **OpenWrt-TYFZA1**！在提问前，建议按以下顺序自助排查，大多数问题都能在文档中找到答案。

## 1. 先看文档

- [README](README.md)：刷机步骤、基础配置、同频多 SSID 使用方法与[常见问题](README.md#常见问题)；
- [已知问题与限制](docs/upstream-known-issues.md)：上游 `PonWRT-TYFZA1` 未修复的 BUG，以及多 SSID 驱动自身的验证边界；
- [docs/mbssid-driver.md](docs/mbssid-driver.md) 与 [docs/mbssid-testing.md](docs/mbssid-testing.md)：多 SSID 配置、自检与归档验证记录。

## 2. 再搜 Issue

在 [Issues](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/issues?q=is%3Aissue) 中搜索关键字，确认是否已有相同问题或临时解决办法。

## 3. 提交问题

通过 [Issue 模板](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/issues/new/choose) 提交，并尽量附上：

- 硬件版本（全千兆版 `conf-1` / 2.5G 口版 `conf-0`）与刷机方式；
- 固件版本（`cat /etc/openwrt_release`）与 U-Boot 版本；
- 复现步骤、预期结果、实际结果；
- `dmesg | tail -100`、`logread | tail -100` 等脱敏日志。

## 4. 用对渠道

| 问题类型 | 建议渠道 |
| :--- | :--- |
| 本仓库固件、多 SSID、文档与构建 | [本仓库 Issues](https://github.com/allenhuus-cyber/OpenWrt-TYFZA1/issues) |
| 与非多 SSID 相关的上游固件问题 | [LeoooChen/PonWRT-TYFZA1 Issues](https://github.com/LeoooChen/PonWRT-TYFZA1/issues)（欢迎同时反馈给上游） |
| U-Boot 安装、恢复网页与启动配置 | [allenhuus-cyber/U-Boot-TYFZA1 Issues](https://github.com/allenhuus-cyber/U-Boot-TYFZA1/issues) |
| 安全漏洞 | 请勿公开提交，按 [SECURITY.md](SECURITY.md) 私下报告 |
| 参与开发 | 见 [CONTRIBUTING.md](CONTRIBUTING.md) |

## 支持范围

仅对当前 `main` 分支与最新 Release（`0.1.x`）提供支持；上游未修复的问题本仓库不承诺修复，详见[已知问题与限制](docs/upstream-known-issues.md)。

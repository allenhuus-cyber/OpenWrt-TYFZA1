## v0.1.0

首个版本：基于上游 `PonWRT-TYFZA1 v0.9.5-beta`（`7655bfe`），集成作者开发的 `TYFZA1-mbssid-driver`（`d4182cf`）同频多 SSID 无线驱动，随固件一起编译。

### 同频多 SSID

- `rtl_ax_ap` 无线驱动为每个 radio 增加扩展 BSS 支持：最多 1 个主 BSS + 7 个扩展 BSS（每 radio 8 个，双频合计最多 16 个 SSID）。
- 扩展 BSS 拥有独立 MBID、self-role MACID、beacon 模板、BSSID CAM 表项与组播密钥/peer 映射；port 0 硬件 MBSSID 初始化（`0xC568` 最大 MBID 与使能位）随 BSS 启停更新。
- 在 LuCI「网络 → 无线」为同一 radio 添加扩展 AP 即可使用，无需再单独安装驱动模块或安装包。

### 上游来源（固件基础）

- 固件源码：`LeoooChen/PonWRT-TYFZA1` 提交 `7655bfe53c8e68815564b9eecadc30ee0f35d011`（`v0.9.5-beta`，OpenWrt `r0-79bc56c`，Linux `6.18.55`，`rtl9617c/generic`）。
- 上游的全部功能与本版本继承的上游问题说明见 [README](README.md) 与 [上游已知问题](docs/upstream-known-issues.md)。

### 版本与产物说明

- 本 Release 的固件二进制**复用同一源码树**（上游 `7655bfe` + 驱动 `d4182cf`）此前经 GitHub Actions 构建并通过实机验证的产物，未重新编译；因此固件内 `DISTRIB_RELEASE` 仍显示 `0.9.5-mbssid-beta`，仓库与 Release 版本代号为 `0.1.0`。
- `sysupgrade.bin`、`tyfza1-apk.tar.gz`、`tyfza1-telnet-install.tar.gz` 与 `SHA256SUMS` 为上述已验证构建的原产物；`PonWRT-TYFZA1-source.tar.gz` 为当前 `main` 分支归档。

### 已知问题与限制

- 上游固件存在多个未修复 BUG（如 5 GHz WCPU SER L1 挂死、硬件卸载路径下的丢包/转发降速等），本版本不包含对这些问题的修复，详见 [上游已知问题](docs/upstream-known-issues.md)。
- 2.4 GHz 下行吞吐偏低、发送重传偏多的现象已记录但原因未定位。
- 多客户端并发、超过 30 分钟的长稳、UDP/QoS/漫游等未验证。

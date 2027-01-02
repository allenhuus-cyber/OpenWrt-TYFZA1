# 贡献指南

感谢你愿意改进 **OpenWrt-TYFZA1**！无论是问题反馈、文档修正、测试验证还是代码提交都非常欢迎。

本仓库是 [`LeoooChen/PonWRT-TYFZA1`](https://github.com/LeoooChen/PonWRT-TYFZA1) `v0.9.5-beta` 的社区分支，
相对上游的核心改动是并入同频多 SSID（mbssid）无线驱动，详见 [NOTICE.md](NOTICE.md) 与 [docs/mbssid-driver.md](docs/mbssid-driver.md)。

## 反馈问题

- 提交 Issue 前请先搜索是否已有相同问题，并查看 [已知问题与限制](docs/upstream-known-issues.md)（上游未修复 BUG 不在本仓库修复范围内）。
- 请使用对应的 Issue 模板，并尽量附上：
  - 硬件版本（全千兆版 `conf-1` / 2.5G 口版 `conf-0`）
  - 固件版本（`cat /etc/openwrt_release`）与刷机方式（U-Boot / sysupgrade / Telnet）
  - 复现步骤、预期结果与实际结果
  - 相关日志（`dmesg | tail -100`、`logread | tail -100`，注意去掉 SN、MAC、账号密码、Wi-Fi 密码等敏感信息）
- 与多 SSID 无关的上游固件问题，建议同时反馈到 [上游 Issues](https://github.com/LeoooChen/PonWRT-TYFZA1/issues)；
  U-Boot 相关问题请前往 [U-Boot-TYFZA1](https://github.com/allenhuus-cyber/U-Boot-TYFZA1/issues)。

## 开发与构建

主要目录：

| 路径 | 说明 |
| :--- | :--- |
| `port/overlay/` | 目标平台 overlay：内核驱动源码、DTS、base-files、默认配置 |
| `port/host-patches/`、`port/luci-patches/`、`port/openwrt-patches/` | 宿主机 / LuCI / OpenWrt 补丁 |
| `port/pe/` | RTL9617C 双 PE 无线固件源码 |
| `port/scripts/`、`scripts/`、`tools/` | 构建、打包、测试与校验脚本 |
| `docs/` | 多 SSID 说明、验证记录、上游已知问题与发布记录 |
| `.github/workflows/` | 固件构建发布与回归检查 CI |

本地 Linux 编译环境要求与步骤见 [README · 从源码构建](README.md#从源码构建)，
完整依赖以 [build-release.yml](.github/workflows/build-release.yml) 为准。

## 提交代码

1. Fork 本仓库并基于 `main` 创建分支；
2. 修改内容：
   - 内核、驱动、overlay 改动放在 `port/` 下，补丁保持 `port/**/*.patch` 的 unified diff 格式与行尾 LF；
   - 不要提交原厂私有数据、校准文件、签名私钥或真实设备标识；
   - 涉及版本或功能变化时同步更新 `RELEASE_NOTES.md`（标题格式 `## vX.Y.Z`，与 `VERSION` 对应）；
3. 运行仓库自检并确保通过（需要 Python 3；CI 中还会安装 PyYAML 校验工作流）：

   ```sh
   python3 scripts/check_repository.py
   python3 scripts/test_release_notes.py
   ```

   改动涉及的专项回归脚本位于 `scripts/test_*.py`、`tools/test_*.py`，可单独运行，例如：

   ```sh
   python3 scripts/test_ubi_storage.py
   python3 scripts/test_sysupgrade_board.py
   ```

4. 涉及固件代码或配置的改动，请在 Fork 仓库的 **Actions → Build TYFZA1 firmware → Run workflow** 中勾选 `build_only` 编译验证，并把运行链接写入 PR；
5. 提交 Pull Request，说明改动原因、验证方式与实机机型（如适用）。

## 提交规范

- 提交信息使用简洁的英文祈使句，可带作用域，例如 `wifi: limit MBSSID extra BSS to 7 per radio`、`docs: ...`、`ci: ...`；
- 一次提交聚焦一件事，避免混入无关格式化；
- 不要提交 SN、MAC、密码、私钥、真实网络配置等敏感信息。

## 许可

本项目采用 [GNU GPL v2](COPYING) 许可。提交贡献即表示你同意以 GPL-2.0 发布你的修改，并确认你拥有相应代码的版权或已获得授权。
驱动部分按 GPL-2.0-only 分发，详见 [NOTICE.md](NOTICE.md)。

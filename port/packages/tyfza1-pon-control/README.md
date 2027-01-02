# tyfza1-pon-control

天翼 TYFZA1（RTL9617C）的 PON 身份、EPON OAM 与 ITU OMCI 用户态控制面。
三个常驻/一次性程序 `pon-oamd`、`pon-omcid`、`pon-identity` 由同一个 Cargo
workspace 构建，产物是静态链接的 aarch64 musl 可执行文件。

## 目录结构

| 路径 | 包 | 说明 |
| :--- | :--- | :--- |
| `omci/` | `tyfza1-omci` | 上游 OMCI 协议/MIB 引擎（GPL-2.0-only，来源见 `omci/UPSTREAM`）。同时保留 `extern "C"` 导出符号与 `staticlib` 产物，供 `scripts/test_omci_*.c`、`scripts/test_omci_kernel_commit.py`、`scripts/test_leds.py` 等主机侧 C 测试链接。 |
| `config/` | `tyfza1-config` | 只读 UCI 子集解析：读取 `<dir>/pon` 的命名节 `pon`，并以 `/var/run/tyfza1-factory/pon_factory` 作为空值/缺省回退。替代原 `libuci` 依赖。 |
| `support/` | `tyfza1-support` | 共享系统助手：errno 常量、`strerror`、单调/启动时钟、`/proc/self/stat` 启动时间、原子状态文件写入、`syslog`、Linux `AF_PACKET` 套接字。 |
| `oam/` | `tyfza1-oam` | IEEE802.3ah 发现/CTC LOID 认证/变量编解码与 CTC 参数后端（`epon_sla`、`epon_holdover`、`epon_key`、`fec`、光功率、端口状态）。 |
| `oamd/` | `tyfza1-oamd` | 生成 `pon-oamd`：每 LLID 一个进程，轮询 MPCP 状态、发 Information OAM、发布 `/var/run/pon-oam/llid-N.json`。 |
| `omcid/` | `tyfza1-omcid` | 生成 `pon-omcid`：`pon-omci` 接口上的 OMCI 传输、业务路径下发与 `/var/run/pon-omci` 状态。 |
| `identity/` | `tyfza1-identity` | 生成 `pon-identity`：把 `serial_number` 与 PLOAM password / registration ID 写入 `gpon_identity` 或 `xgpon_identity`。 |
| `src/pon-omci.h` | — | Rust `tyfza1-omci` 的 C ABI 头文件（仅测试使用）。 |
| `files/` | — | `factory.uc` 工厂数据导入与 `leds.uc` 指示灯策略（未改动）。 |

## 对外契约（保持不变）

- 命令行：`pon-oamd [--interface pon-oamN] [--llid-index N] [--config-dir DIR] [--mpcp-status FILE] [--state-dir DIR] [--check-config]`；
  `pon-identity <sysfs-identity-file>`；`pon-omcid` 无参数。
- 状态文件：`/var/run/pon-oam/llid-N.json` 的 JSON 键与取值格式、`/var/run/pon-omci`
  的 `key=value` 行格式与 `updated_ms` 使用 `CLOCK_BOOTTIME`，逐字段与旧实现一致。
- sysfs 交互：`<pon>/fec`、`transceiver`、`llid_count`、`epon_sla`、`epon_holdover`、`epon_key`、
  `serdes`、`data_path`、`itu_paths`、`omci_broadcast`、`omci_msk`、`active_serial_number`。
- 端口状态通过 `lan1..lan4` 的 `SIOCGIFFLAGS` 与 `ETHTOOL_GSET` 只读查询；远程
  Set（重启/发控/自协商/Pause/告警/PM）继续返回 `0x87` 拒绝。

## 构建

OpenWrt 包通过 `Makefile` 调用固定工具链（CI 使用 rustc 1.96.1）：

```sh
TYFZA1_FIRMWARE_VERSION=0.1.0 cargo build --release --locked \
    --target aarch64-unknown-linux-musl
```

`.cargo/config.toml` 指定 `rust-lld`，配合 `rust-std` 自带的 musl
自包含库即可完成静态链接，不需要 C 交叉编译器或 `libuci`。固件版本通过编译期
环境变量 `TYFZA1_FIRMWARE_VERSION` 传入，对应旧 `-DPON_FIRMWARE_VERSION`。

## 测试

主机侧单元测试（跨平台，无需 root 或真机）：

```sh
TYFZA1_FIRMWARE_VERSION="$(tr -d '\r\n' < VERSION)" cargo test --locked --workspace
```

覆盖原 C 测试的全部断言：`pon-oam` 线格式与状态机、CTC LOID/Blank 密码、
`openwrt scope` 拒绝清单、三种 EPON 模式 churning key、Holdover/SLA 线格式、
FEC Get/Set 读回、OMCI 身份配置、`data_path` 解析、`itu_paths` 下发判定、
`registered` 解析与两份状态文档格式（共 45 个测试）。

Linux 实机/命名空间测试：

- `port/scripts/check-pon-userspace.sh <new-output-dir>` 交叉构建 `pon-oamd` 后运行 `scripts/test_oam_daemon.py`。
- `scripts/test_omci_compatibility.py` 调用 `cargo test -p tyfza1-omcid omci_compatibility` 并保留 LuCI 选项检查。
- `tools/check_epon_management.py` 保留内核 Holdover/TX 测试，用户态部分由 `cargo test -p tyfza1-oam` 覆盖。
- `tools/check_epon_native_parameters.py` 通过 `oam/examples/oam_native.rs` 探针在命名空间中验证端口只读状态。

# 上游未修复 BUG 与已知限制

本页记录 **上游固件 `LeoooChen/PonWRT-TYFZA1` 中尚未修复的问题**，以及本仓库多 SSID 驱动自身的验证边界。
本仓库只做了一件事：把同频多 SSID 驱动并入固件编译；**不包含对下列上游问题的修复**，刷入后这些问题仍然存在。

> 统计时间：2026-12-31。上游 issue 状态来自 GitHub 仓库 Issues 页面（`state=open`），
> 上游作者若在之后修复，请以原 issue 为准。

## 一、上游固件未修复的 BUG（上游 open issue，本版本未修复）

| 编号 | 问题 | 现象 / 影响 | 上游状态 |
| :--- | :--- | :--- | :--- |
| [#55](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/55) | **5 GHz RTL8852C WCPU SER L1 挂死** | 5 GHz 芯片出现 `WCPU SER L1 halt`（`R_AX_HALT_C2H=0x00001000`、`DMAC_error=0x20`），缺少 SER L1 恢复流程，5 GHz 射频卡死，需重启恢复 | open，未修复 |
| [#53](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/53) | **XG-PON + PPPoE 经 LAN 外接 AP 下载偏慢** | 同一出口下经 LAN 转发到外接 AP，全部走硬件流表约 345 Mbps，绕过流表约 603 Mbps；直连光猫自带 5G 可达约 1200 Mbps | open，未修复 |
| [#51](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/51) | 2.5G LAN 外接 AP（PPPoE/VLAN 下行）吞吐偏低 | 与 #53 同类现象：外接 AP 下行仅约 380–410 Mbps | open，未定位 |
| [#52](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/52) | **0.9.1 / 0.9.4 部分线路光口初始化异常** | 相同线路配置在 0.9.0 正常，0.9.1 起出现 `-110` 错误、`serdes sync_result=0` 等 PON 初始化失败 | open，未修复 |
| [#50](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/50) | **部分 2.5G 批次 LED 灯位错位 / 拔线灯不灭** | `11DXF30001` 等批次面板 LAN/电源/电话灯与丝印不对应；`LED_EPHY` 拔线后 netdev 灯状态不熄灭 | open，未修复（上游 0.9.4 只修复了部分批次） |
| [#39](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/39)、[#45](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/45) | **硬件卸载开启时 LAN RX 丢包持续增加** | LAN 接口 RX drop 计数持续增长，游戏/直播等场景有实际丢包体感；关闭硬件卸载时旧版不复现。同一 issue 还报告防火墙按特定 IP（如 `224.0.0.0/4`）放行不生效 | open，未修复 |
| [#25](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/25)、[#19](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/19) | **硬件卸载下稳定性问题** | 大流量并发时转发卡死 / 看门狗复位；软重启后 PPPoE 协商失败；另有周期性断网、无相关日志、负载异常升高并重启的报告 | open，未修复 |
| [#22](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/22) | **IGMP Snooping 下 IPTV 异常** | 开启组播侦听 + IPTV（`pon0.42` + PPPoE）时画面花屏/卡顿，疑似组播风暴；关闭 Snooping 或改防火墙未能解决 | open，未修复 |
| [#57](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/57) | **10G-EPON MAC 认证线路状态显示不准** | OLT 采用 ONU MAC 认证、不发起 OAM LOID 认证时，业务正常但 LuCI 与 LLID 详情长期显示「已注册 · 等待认证」 | open，未修复（业务可用，主要是状态判定问题） |
| [#21](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/21)、[#23](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/23)、[#26](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/26) | **无线中继 / 吞吐 / 稳定性旧报告** | 无线 Client（中继）模式无法启动或连接；部分机型 2.5G 口 Wi-Fi 6 速度不达预期；特定环境千兆测速仅约 700 Mbps | open，未修复/未确认 |
| [#54](https://github.com/LeoooChen/PonWRT-TYFZA1/issues/54) | **LuCI 版本落后于 snapshot 软件源** | 固件内 LuCI 为 `26.280.51432`，从 snapshot 源安装的新版 LuCI 插件（如 `luci-app-usteer`）因接口变化无法正常显示 | open，未修复 |

> 说明：以上为上游 issue 列表中的问题汇总，具体复现条件、受影响批次与讨论过程请点击编号查看原 issue。
> 其中多数与硬件卸载（FE/流表）、PON 初始化、指示灯映射和无线固件恢复有关，属于上游固件层面，与本仓库合入的多 SSID 驱动改动无关。

## 二、上游文档已标注的限制（非 bug，但使用前需了解）

- **EPON 未测试**：上游支持 EPON、10G-EPON、XG-PON、XGS-PON 认证，但 EPON 标注为未测试。
- **中国区 5 GHz 频宽限制**：149 / 153 / 157 / 161 信道最高 80 MHz，165 信道 20 MHz；旧配置超标时 AP 自动降频宽。
- **2.4 GHz 默认 `HT20`**：出厂配置为保证旧设备兼容默认 `HT20`，需要 `HE20` / `HE40` 时手工在无线设置中选择。
- **单镜像双机型**：全千兆版与 2.5G 版共用同一镜像，首次刷机前必须在 U-Boot 恢复网页选择对应「OpenWrt 启动配置」并保存。
- **旧版升级大小限制**：v0.9.4-beta 之前的升级程序会拒绝超过 32.09 MiB 的 rootfs；从更早版本升级需先过渡到较新版本。
- **首次从原厂迁移**：首次启动会备份原厂数据并移除原厂系统卷；需保留原厂恢复能力时，刷机前先在 U-Boot 备份整片 `nand0-main.bin`。

## 三、本仓库多 SSID 驱动自身的已知限制

以下来自本项目作者在驱动开发期的验证记录（`d4182cf`，原驱动仓库已并入本仓库），**不是上游 BUG，也没有在本次集成中额外修复**：

- **2.4 GHz 下行吞吐偏低、重传偏多**：单流下行约 40–52 Mbps，重传 51–218 次（上行约 82–84 Mbps、重传 0），原因未定位。
- **多客户端并发未验证**：全部无线验证仅使用单台 Intel AX201（Windows 11）客户端；同一客户端的 2/4 条 TCP 流不等同于多客户端并发。
- **长时间稳定性未验证**：只做了 30 分钟连续压力（双向各 15 分钟），无 24 小时/多日、温升、反复重启压力数据。
- **8 BSS/radio 只验证到接口建立与抽样连接**：两频段各 8 个 BSS 可同时启动、最高索引 `ap7` 可连接；未验证 16 个 BSS 同时各接客户端或高负载。
- **其它客户端 / 网卡 / 系统未验证**：WPA3-SAE、PMF、WPA2/WPA3 混合仅验证了 Windows 11 + Intel AX201；Android、iOS、macOS、Linux 未测。
- **未验证项**：UDP、QoS、漫游（802.11r/k/v）、OFDMA/MU-MIMO、信道切换、WAN 侧转发性能。
- **`wifi reload` 后客户端扫描缓存**：修改安全参数或 `wifi reload` 后，Windows 客户端可能短时报「找不到网络」，等待约 30 秒或重试即可连接，非加密不兼容。
- **配置要求**：扩展 SSID 必须使用本机独有的本地管理单播 MAC，同一 radio 下共用信道与频宽；不要复制其它设备的无线配置；不要把扩展 SSID 配置留给无多 BSS 能力的原厂驱动使用。

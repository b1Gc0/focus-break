# Changelog

All notable changes to FocusBreak will be documented in this file.

## [1.1.0] - 2026-12-18

### Added
- **Amazfit T-Rex 2 原生 Rust BLE 驱动（`Trex2BleNotifier`）**：
  - 纯 Rust 实现 Zepp OS 2021 协议（NIST B-163 ECDH、`chunked2021` AES-128-ECB 分片加密、服务/能力查询与来电文字震动通道）。
  - 支持自动扫描匹配设备与读取真实电量、固件版本；支持在「手表设备」页配置 Zepp Auth Key 与震动持续时间（2–15 秒）。
  - 引入保持已认证热连接、后台心跳/ACK 响应与异步挂断机制，已连接状态下实测发送延迟约 3 ms。
- **可开关全屏休息提醒与自定义背景图库**：
  - 在「偏好设置」新增全屏休息开关、预览入口及多图上传/勾选/删除（PNG / JPG / WebP，单张上限 15 MB），按选定列表顺序轮播，未选图时回退浅色渐变。
  - 全屏窗口内置图片预解码、无全屏模糊遮罩与进出场过渡动画，随时按 `Esc` 退出。
- **统一托盘右键 Liquid Glass 菜单与双击打开主窗口**：
  - 新增 `tray_menu` 无边框液态玻璃右键菜单窗口，并支持左键双击直接打开主窗口。
- **26 周中国节假日热力图**：
  - 区分工作日（蓝）、周六日（橙）与 2026 年中国法定放假日（红），补全星期与月份完整标签。

### Changed
- 倒计时圆环升级为 `requestAnimationFrame` 60/120fps 连续平滑插值，并新增逐位等宽数字滑动切换组件 `AnimatedClock`。
- 移除内置音频提示音及对应配置项，精简页面标题。

## [1.0.0] - 2026-12-18

### Added
- 首个基于 **Tauri v2 + Rust + React** 的 Windows Portable 发行版。
- 浅色 Apple Liquid Glass 双窗口架构（独立主窗口 + 系统托盘迷你浮窗）。
- 默认 45 分钟专注 / 10 分钟短休 / 20 分钟长休节律，支持自定义时长与历史每日统计持久化。
- 支持 `portable.flag` 便携模式数据目录（`./data/`）与抽象 `WatchNotifier`（Mock 模拟器）。

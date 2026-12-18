# FocusBreak v1.0.0

轻量级桌面专注与休息伴侣应用（**Tauri v2 + Rust + React**），采用浅色苹果 Liquid Glass 质感、系统托盘迷你浮窗与独立主窗口，并为 **Amazfit T-Rex 2** BLE 手表提醒预留了可扩展驱动接口。

## v1.0.0 主要特性

- **双窗口与系统托盘**
  - **独立主窗口（`816×576`）**：无边框浅色 Liquid Glass 界面，右上角最小化/隐藏至托盘，后台持续计时。
  - **系统托盘迷你浮窗（`312×392`）**：左键点击托盘图标在任务栏附近弹出、失焦或按 `Esc` 收起；右键提供快捷控制菜单。
- **专注节律与交互**
  - 默认 **45 分钟深度专注 / 10 分钟短休 / 20 分钟长休（3 轮循环）**，另内置经典节律（25/5）与短程冲刺（15/3）。
  - 点击中央圆形表盘或进入「偏好设置」均可切换预设与修改默认时长，配置自动持久化保存。
- **每日统计与节假日热力图**
  - 记录今日专注分钟数与轮次，展示近 **26 周** GitHub 风格专注热力图，并按颜色区分 **工作日（蓝） / 周六日（橙） / 2026 年中国法定放假日（红）**。
- **手表提醒抽象通道**
  - 当前内置 `MockWatchNotifier` 用于验证连接与提醒链路，预留 `Trex2StubNotifier` 供后续接入实机 BLE 协议。

## Portable 便携模式

当可执行文件同级目录存在 `portable.flag` 时，软件会将配置与每日记录保存在同级 `./data/` 目录（`focus_config.json` 与 `focus_history.json`）；删除 `portable.flag` 则自动切回系统 `%APPDATA%` 目录。

## 目录结构

```text
focus_break/
├─ src/                     # React + TypeScript + Tailwind v4 + Framer Motion 前端
├─ src-tauri/               # Rust 后端（状态机、定时器、托盘、持久化）
├─ releases/                # 构建产出的 Portable 发行包（git 忽略）
└─ research/                # 前期 Python BLE 研究脚本、参考与脱敏归档日志
```

## 本地开发与发布构建

```powershell
# 安装依赖
npm install

# 开发模式运行
npm run tauri dev

# 代码检查与测试
npm run build
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml

# 编译 Release 单文件（不生成安装器）
npx tauri build --no-bundle
```

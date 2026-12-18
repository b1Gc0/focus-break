<div align="center">

<img src="src-tauri/icons/128x128.png" width="84" height="84" alt="FocusBreak Icon" />

# FocusBreak

**轻盈克制的桌面专注与休息伴侣 —— Apple Liquid Glass 质感 · 全屏自定义图库提醒 · 直连 Amazfit T-Rex 2 震动弹窗**

[![Release](https://img.shields.io/badge/Release-v1.1.0-007aff?style=flat-square)](https://github.com/b1Gc0/focus-break/releases)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8DB?style=flat-square&logo=tauri&logoColor=white)](https://v2.tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-Backend-dea584?style=flat-square&logo=rust&logoColor=black)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React-19-61dafb?style=flat-square&logo=react&logoColor=black)](https://react.dev/)
[![Platform](https://img.shields.io/badge/Platform-Windows%2010%2F11-0078D6?style=flat-square)](https://github.com/b1Gc0/focus-break/releases)
[![License](https://img.shields.io/badge/License-MIT-30d158?style=flat-square)](LICENSE)

[核心特性](#-核心特性) • [界面预览](#-界面预览) • [快速开始](#-快速开始) • [手表联动指南](#-amazfit-t-rex-2-手表联动指南) • [本地开发](#-本地开发与构建)

<br />

<img src="docs/screenshots/hero-focus.png" width="760" alt="FocusBreak 主窗口预览" />

</div>

---

## ✨ 核心特性

- **Apple Liquid Glass 浅色美学**：无边框半透明磨砂材质与物理弹簧动效，60/120fps 顺滑圆环进度与逐位跳动等宽数字时钟（`tabular-nums`）；可点击中央圆盘切换节律预设与微调时长（默认 **45 分钟专注 / 10 分钟短休 / 20 分钟长休**）。
- **四窗协同与系统托盘**：
  - **独立主窗口**：关闭自动隐入托盘，后台 1 秒时钟源不中断。
  - **托盘左键迷你浮窗**：在任务栏附近弹出紧凑倒计时卡片，失焦或按 `Esc` 收起。
  - **托盘右键液态玻璃菜单**：与主界面视觉完全统一，支持双击图标直达主窗口。
- **全屏休息强制提醒（可开关）**：专注到点后自动覆盖全屏，支持自由上传多张本地图片（PNG / JPG / WebP）并按选定列表**顺序轮播**，未选图时优雅回退浅色渐变，按 `Esc` 随时退出。
- **直连 Amazfit T-Rex 2 手表提醒（免手机 App）**：基于 Rust 原生移植 Zepp OS 2021 加密协议（B-163 ECDH + AES-128-ECB），自动扫描发现手表、读取真实电量，通过来电提醒通道推送中文屏幕弹窗与强震动；保持已认证热连接后**发送延迟约 3 ms**，并内置 Mock 模拟器供无手表调试。
- **GitHub 风格专注热力图**：展示近 **26 周** 专注次数与时长分布，用蓝色、暖橙与珊瑚红清晰区分**工作日、周六日与 2026 年中国法定放假日（含调休上班标注）**。
- **单文件便携运行**：Release 仅单个 `FocusBreak.exe`（无外部 DLL 依赖），同级携带 `portable.flag` 时所有配置、统计与背景图自动保存在 `./data/` 目录。

---

## 🖼️ 界面预览

<table>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/hero-focus.png" alt="专注倒计时" /><br />
      <sub><b>专注主视图</b> · 点击圆形表盘调整节律与时长</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/activity-heatmap.png" alt="今日记录与热力图" /><br />
      <sub><b>今日记录与 26 周热力图</b> · 区分工作日 / 周末 / 法定假日</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <img src="docs/screenshots/watch-trex2.png" alt="Amazfit T-Rex 2 BLE 设备页" /><br />
      <sub><b>手表设备面板</b> · 真实电量展示、3 ms 热连接推送日志</sub>
    </td>
    <td align="center" width="50%">
      <img src="docs/screenshots/break-fullscreen.png" alt="全屏休息提醒" /><br />
      <sub><b>全屏休息提醒</b> · 支持自定义多图顺序轮播与快捷控制</sub>
    </td>
  </tr>
</table>

---

## 🚀 快速开始

### 方式一：下载 Portable 便携版（推荐）

1. 前往 [Releases](https://github.com/b1Gc0/focus-break/releases) 下载最新 `FocusBreak-v1.1.0-windows-portable.zip`。
2. 解压至任意目录，双击 **`FocusBreak.exe`** 即可运行（Windows 10/11 需系统内置 Microsoft Edge WebView2 Runtime）。
3. **数据存储规则**：
   - 默认携带 `portable.flag`：配置（`focus_config.json`）、每日历史（`focus_history.json`）与全屏背景图库（`backgrounds/`）均保存在同级 **`./data/`** 文件夹内，整包带走不留系统残留。
   - 删除 `portable.flag`：自动切换至系统 `%APPDATA%` 目录存储。

### 方式二：系统托盘操作指南

| 操作 | 效果 |
| --- | --- |
| **左键单击** 托盘图标 | 弹出 / 收起迷你倒计时浮窗（按 `Esc` 或点击外部自动隐藏） |
| **左键双击** 托盘图标 | 立即打开并聚焦主窗口 |
| **右键单击** 托盘图标 | 打开 Liquid Glass 快捷菜单（开始/暂停、跳过、预览全屏、测试手表提醒、退出） |

---

## ⌚ Amazfit T-Rex 2 手表联动指南

1. **获取 32 位 Auth Key**：可通过开源工具（如 [`argrento/huami-token`](https://codeberg.org/argrento/huami-token) 或 `HuaFetch`）获取你手表的 16 字节（32 位十六进制）Auth Key。**请勿将真实密钥提交到公共仓库。**
2. **断开手机占用**：T-Rex 2 在已连接手机蓝牙时不会对外广播 BLE。如电脑扫描不到手表，请在手机「系统设置 → 蓝牙」暂时关闭蓝牙开关（无需在 Zepp App 中解绑）。
3. **配对与测试**：
   - 打开 FocusBreak → 左侧 **「手表设备」** → 顶部选择 **`T-Rex 2 BLE`**；
   - 填入 `Zepp Auth Key` 并点击 **「连接」**，软件会自动扫描匹配名称/服务 UUID 并完成 B-163 双向认证；
   - 连接成功后会保持轻量加密热连接并自动回应心跳，之后每次触发提醒或点击「发送」仅需数毫秒即可让手表震动并显示“休息一下”。

---

## 🏗️ 项目架构

```text
focus_break/
├─ src/                             # React 19 + TypeScript + Tailwind v4 + Framer Motion
│  ├─ windows/
│  │  ├─ main/                      # 独立主窗口（专注 / 手表设备 / 今日记录 / 偏好设置）
│  │  ├─ tray/                      # 托盘左键迷你浮窗 & 右键液态玻璃菜单
│  │  └─ break/                     # 全屏休息提醒弹窗（图片预解码 & 顺序轮播）
│  └─ shared/                       # IPC 封装、中国节假日分类、平滑进度 Hook、基础组件
├─ src-tauri/                       # Rust + Tauri v2 后端
│  └─ src/
│     ├─ state.rs                   # 计时状态机、预设与配置持久化结构
│     ├─ timer.rs                   # 后台 1s 时钟源、便携路径解析与历史落盘
│     ├─ backgrounds.rs             # 全屏图片校验、存储与 Base64 编解码
│     ├─ windows.rs & tray.rs       # 4 窗口调度、托盘双击/防抖与位置锚定
│     └─ notifier/
│        ├─ mock.rs                 # Mock 模拟器（支持延迟/失败模拟）
│        ├─ trex2.rs                # btleplug 自动扫描、热连接与后台异步挂断
│        └─ zepp/                   # 纯 Rust Zepp OS 2021 协议（B-163 ECDH / AES-ECB / 分片）
├─ docs/screenshots/                # README 展示截图
└─ research/                        # 前期 Python BLE 实验脚本与脱敏参考资料
```

---

## 🛠️ 本地开发与构建

前置环境：Node.js 20+、Rust 工具链（1.80+）、Windows 10/11 WebView2（或 macOS Xcode Command Line Tools）。

```powershell
# 1. 安装前端与 Tauri CLI 依赖
npm install

# 2. 启动开发模式（支持主窗口、托盘双浮窗与全屏提醒实时热重载）
npm run tauri dev

# 3. 前端类型检查与生产构建
npm run build

# 4. Rust 静态检查与单元测试（含 Gadgetbridge B-163 向量对拍）
cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml

# 5. 构建便携单文件（输出至 src-tauri/target/release/focus-break.exe）
npx tauri build --no-bundle
```

> 开发者本地调试可在根目录放置 `.env`（参考 `.env.example`，已配置 `.gitignore`），应用启动时若尚未配置 `watch_auth_key` 会自动读取其中的 `TREX2_AUTH_KEY` 方便本机实测。

---

## 🙏 致谢

- [Gadgetbridge](https://codeberg.org/Freeyourgadget/Gadgetbridge) — Zepp OS 2021 认证、分片加密与通知协议的权威开源参考。
- [Tauri](https://v2.tauri.app/) & [btleplug](https://github.com/deviceplug/btleplug) — 轻量桌面壳体与跨平台 BLE 通信能力支持。

## 📄 License

本项目基于 [MIT License](LICENSE) 开源。

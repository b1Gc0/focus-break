# FocusBreak — T-Rex 2 BLE 研究（第一阶段）

## 本阶段目的

验证 Windows + Python 能否发现、连接并读取 T-Rex 2 的 BLE/GATT 信息。
这是**只读 smoke test**：不实现 Zepp OS 认证，不向手表写入任何数据，
不触发振动或通知，不修改 Windows 已有的蓝牙配对状态。

## 环境准备

要求：Windows 10/11、Python 3.11 或 3.12、PowerShell。

```powershell
cd D:\Projects\focus_break
python -m venv .venv
.\.venv\Scripts\Activate.ps1
python -m pip install --upgrade pip
pip install -r requirements.txt
```

## 运行

```powershell
python ble_lab/01_scan.py
python ble_lab/02_gatt_dump.py
```

* `01_scan.py`：扫描 15 秒，列出附近 BLE 设备（name / address / RSSI /
  service UUIDs），标记名称含 T-Rex / Amazfit / Zepp 的疑似设备，
  结果保存到 `logs/ble_scan_<时间戳>.log`。只扫描，不连接。
* `02_gatt_dump.py`：自动列出疑似设备供选择（或手动输入 address）→
  连接 → 枚举全部 GATT service / characteristic / descriptor →
  高亮 Zepp 认证目标 UUID → 正常断开。结果保存到
  `logs/gatt_dump_<时间戳>.log`。

## 注意

如果手机上的 Zepp App 正占着手表的 BLE 连接（手表同一时间通常只能被
一台设备连接），可以临时关闭手机蓝牙后重试；**不要**在 Zepp 中解绑手表。

本阶段不会向手表写入任何数据（不调用 `write_gatt_char()`，不订阅
notification，不做 Zepp/Huami 认证）。

## 第二阶段：Zepp OS 认证 smoke test（ble_lab/03_auth.py）

本阶段只实现 Zepp OS 2021 认证握手，验证 auth key 能否通过手表认证：
不实现通知、振动、GUI、计时器，不写认证以外的任何数据，认证失败立即退出。
协议实现忠实移植 Gadgetbridge 当前源码（`InitOperation2021`、
`Huami2021ChunkedEncoder/Decoder`、`HuamiService` 常量）。

### 配置 .env

在项目根目录创建 `.env`（参考 `.env.example`，已被 git 忽略）：

```env
TREX2_ADDRESS=AA:BB:CC:DD:EE:FF
TREX2_AUTH_KEY=0123456789abcdef0123456789abcdef
```

* `TREX2_ADDRESS`：T-Rex 2 当前 BLE 地址（手表使用可解析随机地址，
  每次可能变化，请先运行 `01_scan.py` 获取最新值）。
* `TREX2_AUTH_KEY`：32 位十六进制（16 字节），可带 `0x` 前缀。

### 运行

```powershell
python ble_lab/03_auth.py
```

正常流程的状态输出：

```text
BLE connected
2021 characteristics found
RX notification enabled
authentication started
authentication result: PASS   （或 FAIL）
clean disconnect
```

完整日志保存到 `logs/auth_<时间戳>.log`。日志不会包含 auth key、
session key，含密钥派生的 TX 数据会脱敏。

### 本地协议自检（无需手表）

```powershell
python ble_lab/tests/test_protocol_local.py
```

## 第三阶段：最小测试通知（ble_lab/04_notify.py）

认证通过后向 T-Rex 2 发送一条固定测试通知并验证显示：

* Title: `FocusBreak`
* Body: `Bluetooth notification test`

协议路径（依据 Gadgetbridge `ZeppOsNotificationService` /
`ZeppOsServicesService`）：认证成功后先向 endpoint `0x0000` 请求服务列表
（手表上报各 endpoint 是否加密），再向 endpoint `0x001e` 请求通知
capabilities，最后发送 `CMD_SEND 0x03` 通知报文。通知无 ack；振动由
手表自身的通知设置决定，脚本不发送振动命令、不修改任何设置。

```powershell
python ble_lab/04_notify.py
```

终端状态输出：

```text
BLE connected
authentication: PASS
notification prepared
notification sent
notification result: PASS   （仅表示 BLE/协议层发送成功）
clean disconnect
```

“notification result: PASS”不等于手表已显示——请在手表上确认是否出现
FocusBreak 通知，并记录是否振动。完整日志保存到
`logs/notify_<时间戳>.log`（不包含 auth key / session key）。

capabilities 响应按 Gadgetbridge 的容错行为解析：手表响应缺少
version>=5 的附加字段时，缺失标志按默认值（无图片、无通知 key）处理并
继续发送，日志中会记录收到的原始 payload 便于核对。

手表收到通知后可能请求应用图标（`ICON_REQUEST 0x10`）。脚本会按
Gadgetbridge 格式回复 `ICON_REQUEST_ACK 0x11`（**不传输图标文件**，
文件传输超出本阶段范围），并保持连接 30 秒观察手表是否显示通知。
若仍不显示，说明手表强制要求图标文件，需在后续阶段实现文件传输。

说明：`03_auth.py` 与 `04_notify.py` 共用 `zepp_protocol/session.py`
中的认证会话实现；改版后请先重跑一次 `03_auth.py` 确认认证仍为 PASS。

## 第四阶段：通知 + 图标文件传输闭环（ble_lab/05_notify_with_icon.py）

阶段 3 已证明通知报文会被 T-Rex 2 接收并触发 `ICON_REQUEST`，但手表
强制要求图标文件才显示通知。本脚本实现最小闭环：发送固定测试通知后，
  按 Gadgetbridge `ZeppOsFileTransferService` 流程（endpoint `0x000d`，
  v1/v2/v3）上传一张固定纯色 TGA RGB565 图标（80×80，TGA ID "SOMHP"），
  每块等待对应 ACK（v1/v2 为 `DATA_ACK 0x11`；v3 为 `DATA_V3_ACK 0x13`，
  走 0x0023 characteristic），完成后发送通知服务最终 `0x11` ACK。
  T-Rex 2 实际上报文件传输版本 3（chunkSize=8192，压缩块大小=8192）。

```powershell
python ble_lab/05_notify_with_icon.py
```

终端状态输出：

```text
BLE connected
authentication: PASS
services initialized
notification sent
ICON_REQUEST received
icon prepared
file transfer capabilities: ...
transfer request accepted
icon transfer started
chunk x/y ACK
icon transfer completed
final ACK sent
notification result: ...
clean disconnect
```

成功标准：除上述流程全部 PASS 外，T-Rex 2 屏幕必须**实际显示**
FocusBreak 通知（第 8 项必要条件），并记录通知出现时是否振动。
完整日志保存到 `logs/notify_icon_<时间戳>.log`。

缓存测试：第一次完全成功后，再次运行同一脚本（package/图标/内容不变），
对比两次日志中是否都出现 `ICON_REQUEST received`，即可判断手表是否
缓存了应用图标。

诊断提示：如果手表曾收到过一次（可能损坏的）图标，之后同一 package
的通知可能不再触发 `ICON_REQUEST`。可在 `.env` 临时设置
`TREX2_PACKAGE` 为新值重跑（新 package 必然重新请求图标），用于区分
“缓存了损坏图标”与“通知链路问题”，测完请改回固定值。

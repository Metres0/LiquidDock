# LiquidDock · Windows 液态玻璃 Dock

一个用 **纯 Rust + 手写 Win32** 实现的 macOS 风格 Windows Dock。

没有 Electron、没有 WebView、没有 D3D 渲染器：玻璃面板由 `tiny-skia` 软件光栅化，
通过分层窗口 `UpdateLayeredWindow` 提交逐像素预乘 alpha，空闲工作集可以压到几 MB。

液态玻璃效果参考 [zzyoxml/md3Music](https://github.com/zzyoxml/md3Music) 的
`prism_ui/liquid_glass.frag`：磨砂环境采样、边缘折射、红蓝色散、饱和度/对比分级、
玻璃底色、外圈暗线、上下镜面高光与颗粒。

**玻璃面板完全静止**：鼠标划过时只有图标放大、气泡提示、`+` 按钮轻微放大，
面板形状、颜色和高光不随悬停变化。

![Dock 悬停与 CPU/内存气泡](docs/dock-hover.png)

## 下载

从 [Releases](../../releases) 下载最新 `LiquidDock-1.0.0-win64.zip`，解压后运行
`LiquidDock.exe` 即可，**无需安装、无需管理员权限**。

系统要求：

- Windows 10 1809+ / Windows 11
- 64 位
- 不需要 .NET、WebView2 或额外运行库

## 功能亮点

### 液态玻璃
- 圆角胶囊 SDF + bevel 折射（凸透镜位移）、边缘红/蓝分离（色散）；
- 高饱和 / 轻对比分级、主题色、暗色 hairline、上下镜面高光、颗粒、虹彩描边；
- 环境采样取自 Dock 上方与左右两侧桌面，合成后磨砂；
- 面板与阴影烘焙缓存，悬停时只合成图标/气泡，不重绘玻璃。

### Dock 交互
- 苹果式高斯衰减放大、悬停气泡、点击回弹、运行状态发光圆点；
- 添加应用：`+` 按钮或菜单；文件选择器运行在短命助手进程中，不把 Shell 扩展内存带进 Dock；
- 重复添加会提示「已在 Dock 中」；移除后可从菜单撤销；
- 拖拽排序，`.lnk` 优先读取自定义图标位置和图标索引；
- 点击运行中应用，优先聚焦已有窗口，而不是重复启动；
- 菜单支持 `↑/↓/Enter/Esc` 键盘操作；设置面板支持方向键选择和调整；
- 自动隐藏（屏幕底边热区）；全屏应用自动隐藏，退出全屏后恢复；
- 四种主题：极光 / 日落 / 翡翠 / 单色。

### 资源监控
- Dock 上方常驻系统 CPU / 内存玻璃气泡，约 1.2 秒刷新；
- 悬停正在运行的应用时，气泡切换为该应用的 CPU / 内存（工作集）；
- 气泡内带最近 26 次采样的迷你趋势线；
- 颜色阈值：绿色 `<50%`、琥珀色 `50–80%`、红色 `≥80%`；
- 菜单第一行显示 Dock 自身「运行占用：内存 x MB · CPU x%」；
- 菜单支持「按内存占用排序」。

### 多显示器与高 DPI
- Dock 会跟随鼠标所在显示器（设置项 `follow_cursor_monitor` 可关闭）；
- 显示器切换后重新计算工作区，并按目标屏幕 DPI 重建布局；
- 按缩放级别自动选择 128 / 192 / 256 px 图标源。

### 设置与反馈
- 玻璃设置面板：图标大小、放大倍率、主题、自动隐藏、跟随鼠标屏幕、
  资源气泡、悬停提示、运行圆点、开机启动、底边距，修改实时生效；
- 添加/重复添加/移除/开机启动失败都有 Toast 提示；
- 菜单「撤销移除」可恢复上一次删除。

![设置面板](docs/settings.png)

![右键菜单](docs/menu.png)

## 权限与安全

- 内嵌 `asInvoker` 清单，启动不触发 UAC，不请求管理员权限；
- 开机启动只写 HKCU，不需要管理员；写入后读回校验；
  被组策略/安全软件阻止时回退到 Startup 文件夹启动项；
- 启动时校验开机启动路径，exe 移动后自动改写；
- 所有配置在 `%APPDATA%\LiquidDock`，没有网络请求、没有后台服务；
- 开机启动失败会保持未勾选并写入日志，不会尝试提权。

## 快速上手

- 右键 Dock 空白处：菜单（运行占用、添加、自动隐藏、开机启动、资源气泡、排序、设置、退出）；
- 右键图标：打开 / 打开文件所在位置 / 从 Dock 移除；
- 拖动图标：重新排序；
- 点击 `+`：添加应用；
- 菜单「设置…」：打开玻璃设置面板；
- 菜单「退出 Dock」：退出进程。

首次运行会自动扫描常见应用作为初始图标。

## 从源码构建

要求：

- Windows 10 1809+ / Windows 11
- Rust stable（MSVC 工具链）
- Visual Studio Build Tools，安装「使用 C++ 的桌面开发」（提供 `link.exe`）

```powershell
cargo build --release
# 或：
.\build.cmd
```

`build.cmd` 会把 exe 复制到 `dist\LiquidDock\`。创建桌面快捷方式：

```powershell
.\tools\install-shortcut.cmd
```

> 如果 PowerShell 禁止运行脚本，请使用 `.cmd` 包装脚本，或执行
> `Set-ExecutionPolicy -Scope CurrentUser RemoteSigned`。

## 配置文件

位置：`%APPDATA%\LiquidDock\config.json`。菜单「重新加载配置」可即时生效；
设置面板修改后自动保存。

| 字段 | 说明 | 默认 |
| --- | --- | --- |
| `apps` | `{ "path": ..., "name": ..., "args": ... }` 列表 | 首次自动填充 |
| `icon_size` | 图标尺寸（逻辑像素） | 46 |
| `magnification` | 悬停最大放大倍率 | 1.65 |
| `auto_hide` | 自动隐藏 | false |
| `live_blur` | 环境磨砂 | true |
| `theme` | aurora / sunset / emerald / mono | aurora |
| `show_tooltips` | 悬停提示 | true |
| `show_running_indicators` | 运行圆点 | true |
| `show_monitor` | CPU/内存气泡 | true |
| `start_with_windows` | 开机启动 | false |
| `bottom_margin` | 距工作区底边（逻辑像素） | 10 |
| `follow_cursor_monitor` | Dock 跟随鼠标所在显示器 | true |

配置损坏时会备份为 `config.json.broken` 并重建默认配置。

## 性能实测

测试机：Windows 10 22H2、Intel i5-14400F、1920×1080、release 构建。

| 指标 | 数值 |
| --- | --- |
| 可执行文件 | **982 KB** |
| 工作集（空闲，修剪后） | **1–4.5 MB**（任务管理器“内存”列） |
| 私有提交（空闲） | 约 **9.3–10.0 MB** |
| 添加/移除应用后 | 工作集约 9 MB，私有约 9.3–9.7 MB |
| 设置/菜单弹出时 | 私有短暂上浮约 1–2 MB，关闭后释放并回落 |
| 空闲 CPU | 约 **0.4%** 单核 |
| 连续划过图标 CPU | 约 **6.5%** 单核 |
| 额外服务/后台进程 | 0（添加文件时短暂出现选择器助手进程） |

实现方式：玻璃/面板缓存、图标仅动画时重绘、菜单/设置关闭后释放位图与文字缓存、
`HeapCompact + SetProcessWorkingSetSize` 修剪工作集、文件选择器移出常驻进程。

## 实现说明

- **窗口**：`WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE` popup，
  `UpdateLayeredWindow` 提交预乘 alpha。
- **绘制**：`tiny-skia` 软件光栅化；玻璃面板 + 阴影烘焙缓存；图标/气泡/提示逐帧合成。
- **玻璃合成器**：SDF → 折射位移 → 色散采样 → 分级/主题色 → 暗线/高光/颗粒 → 虹彩描边。
- **环境采样**：上方/左侧/右侧三路 `BitBlt` → 降采样模糊 → 合成。
- **系统监控**：`GetSystemTimes` + `GlobalMemoryStatusEx` + `K32GetProcessMemoryInfo`；
  应用级 CPU 使用 `GetProcessTimes` 差值采样。
- **运行状态**：Toolhelp 快照按 exe 名匹配；点击时枚举顶层窗口并聚焦。
- **设置/菜单**：独立分层窗口，状态与渲染自包含，关闭即释放内存。
- **Win32 绑定**：`src/win.rs` 手写最小 FFI，不引入大型 wrapper crate。

## 目录结构

```text
.
├─ src/
│  ├─ main.rs          入口、单实例、消息循环
│  ├─ window.rs        Dock 窗口、布局、动画、输入、命令
│  ├─ render.rs        玻璃合成、图标/气泡/趋势线绘制
│  ├─ settings.rs      玻璃设置面板
│  ├─ menu.rs          自定义玻璃右键菜单
│  ├─ sysmon.rs        系统/进程 CPU、内存采样
│  ├─ perf.rs          自身资源统计、工作集修剪
│  ├─ icons.rs         Shell 图标 / 快捷方式解析
│  ├─ picker.rs        独立文件选择器助手
│  ├─ text.rs          GDI 文字 mask
│  ├─ surface.rs       UpdateLayeredWindow 表面
│  ├─ config.rs        JSON 配置、开机启动
│  ├─ util.rs          杂项
│  └─ win.rs           手写 Win32 FFI
├─ assets/             图标、清单、图标生成脚本
├─ docs/               截图
├─ tools/              桌面快捷方式安装脚本
├─ build.ps1 / build.cmd
└─ Cargo.toml
```

## 路线图

当前版本已可日用，但仍有一些明确的限制：

- **每屏独立 Dock**：目前是单个 Dock 跟随鼠标所在屏幕，不是每个显示器常驻一个；
- **UWP / Store 应用**：尚未接入 AUMID 启动和包运行状态识别；
- **真正的正后方 DWM Acrylic/Mica 模糊**：当前分层窗口不支持系统 backdrop，
  需要 DirectComposition / 非分层窗口重写；
- **多语言 / 高对比度**：界面目前只有中文，未做系统高对比度适配；
- **屏幕阅读器无障碍**；
- **安装包、代码签名、自动更新**。

## 已知限制

- 单个 Dock 跟随鼠标所在屏幕，不是每屏一个；
- 磨砂环境取自上方/左右（分层窗口遮挡正后方）；
- 运行状态按 exe 名匹配，多开会合并成一个圆点；
- 开机启动写 HKCU；策略拦截时回退 Startup `.cmd`，仍可能被安全软件阻止；
- 菜单/设置未支持屏幕阅读器。

## 致谢

- 液态玻璃着色器参考：[zzyoxml/md3Music](https://github.com/zzyoxml/md3Music)
- 软件光栅化：[tiny-skia](https://github.com/RazrFalcon/tiny-skia)
- Win32 绑定为手写最小 FFI，没有使用 `windows` crate。

## License

MIT，见 [LICENSE](LICENSE)。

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

## 路线图与优化方向

当前版本已经可以日用。下面按“影响 / 风险 / 工作量”整理后续优化，不是模糊的 TODO 列表。

### 当前性能基线

| 指标 | 数值 |
| --- | --- |
| exe | 约 982 KB |
| 空闲工作集 | 约 1–4.5 MB（修剪后） |
| 空闲私有提交 | 约 9.3–10.0 MB |
| 空闲 CPU | 约 0.4% 单核 |
| 连续划过图标 CPU | 约 6.5% 单核 |
| 托盘/后台服务 | 无 |

### 高优先级：真实内存与长期稳定性

1. **给文字 mask 缓存加上限**  
   [`src/text.rs`](src/text.rs) 的 `TextEngine` 目前用 `HashMap<Key, TextMask>` 永久缓存
   所有文字。气泡文字是动态的（`CPU 6%`、`CPU 7%`、`内存 44%`…），运行数小时会不断积累
   新 key。建议改为 LRU 或简单上限（例如 300 条），菜单/设置关闭时继续清空自己的缓存。
   这是低风险、最值得先做的内存修复。

2. **玻璃缓存完成后释放 backdrop**  
   [`src/window.rs`](src/window.rs) 的环境采样 `Backdrop` 在生成玻璃纹理后仍然保留。
   可以只保留 `backdrop_rev` 作为缓存 key，玻璃纹理生成后释放像素，布局/主题/DPI 变化时再重建。
   预计能减少数百 KB 的真实私有内存。

3. **区分“工作集数字”和真实内存**  
   现在 `HeapCompact + SetProcessWorkingSetSize` 把任务管理器“内存”压到 1–4 MB，但私有提交
   仍在 9–10 MB。下一步应减少常驻缓存（文字 mask、backdrop、图标源），并避免每次 1.2 秒的
   系统气泡刷新都触碰整个 Dock 位图。

4. **减少整窗 60fps 合成**  
   悬停时每帧都重绘整个 483×168 窗口（玻璃缓存命中，但图标/文字/气泡仍逐帧合成）。
   可以把资源气泡/趋势线拆到独立小分层窗口，避免系统监控刷新触发主 Dock 重绘；
   也可以评估 `UpdateLayeredWindowIndirect` 的 dirty rect 或自适应帧率。

### 中优先级：体验与正确性

5. **文件选择器对话框没有 owner**  
   [`src/picker.rs`](src/picker.rs) 的助手进程调用 `GetOpenFileNameW` 时没有传入 Dock 的 HWND，
   对话框可能被其他窗口盖住，Alt+Tab 中也会出现独立助手窗口。建议把 Dock HWND 通过命令行
   传给助手作为 `hwndOwner`，或做一个轻量“路径输入 + 最近使用”弹窗。

6. **开机启动回退改用 `.lnk`**  
   [`src/config.rs`](src/config.rs) 在 HKCU Run 被拦截时写 Startup 文件夹 `.cmd`，登录时会闪
   一下控制台。建议用 `IShellLinkW + IPersistFile::Save` 创建 `.lnk`；现有 ShellLink COM 基础
   可以直接扩展。

7. **设置行改用枚举**  
   [`src/settings.rs`](src/settings.rs) 的键盘操作通过中文字符串 `match label { ... }` 映射动作。
   以后做多语言或改文案会静默失效。建议改成 `SettingRow` 枚举，渲染和键盘共用一份定义。

8. **细化全屏检测**  
   当前前台窗口“覆盖整个显示器”也会被判为全屏，某些无边框最大化工具可能触发隐藏。
   建议优先使用 `SHQueryUserNotificationState`，矩形兜底时排除 shell 类，并提供
   “全屏时隐藏 / 只取消置顶 / 不处理”的设置。

9. **运行状态与窗口管理**  
   - 运行状态按 exe basename 匹配，多开进程会合并；
   - 点击运行中应用只聚焦第一个顶层窗口，不能循环窗口；
   - 只支持拖拽排序，不支持从 Explorer 拖入添加；
   - 没有最小化窗口列表/窗口预览。

### 工程化与发布

10. **CI 自动化**  
    仓库目前没有 `.github/workflows`。建议加：
    - push/PR 执行 `cargo check` + `cargo build --release`；
    - tag `v*` 自动构建并上传 Release 资产；
    - 构建产物生成 SHA256。

11. **安装包、代码签名、自动更新**  
    目前是便携 exe + 手动 zip。安装包（Inno Setup/MSIX）可以管理快捷方式、开机启动和卸载；
    代码签名减少 SmartScreen 拦截；自动更新可以基于 GitHub Releases 检查。

12. **配置、日志与崩溃处理**  
    - 配置增加 `version` 字段，便于未来迁移；
    - 日志加大小上限/轮转；
    - `panic=abort` 下增加崩溃捕获或 dump 提示。

13. **无障碍与本地化**  
    - 自定义绘制窗口目前没有 UIA/屏幕阅读器语义；
    - 界面只有中文，未做系统高对比度适配；
    - 设置行枚举化后，可以基于同一份资源做多语言。

### 功能 Backlog

- 每屏独立 Dock（当前为单个 Dock 跟随鼠标所在屏幕）；
- UWP / Store 应用 AUMID 启动和运行识别；
- 真正的正后方 DWM Acrylic/Mica 模糊（需 DirectComposition / 非分层窗口重写）；
- 每 App 资源趋势图、按 CPU 排序；
- Dock 放左侧/右侧；
- 托盘图标（目前退出只能右键 Dock）；
- 拖入 Explorer 文件添加、窗口预览、最小化窗口管理。

### 建议实施顺序

1. 文字 mask 缓存上限 + 玻璃缓存后释放 backdrop；
2. 资源气泡独立小窗口 + 自适应轮询；
3. 文件选择器 owner、开机启动 `.lnk`、设置行枚举；
4. CI + 安装包/签名/自动更新；
5. 每屏独立 Dock、UWP、真正的 DWM 模糊（每一项都是独立里程碑）。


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

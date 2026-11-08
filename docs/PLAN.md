# LineGuard — 局域网文件存储服务 · 详细计划

> 产品版本 0.1.0 · 计划 v0.1 · 2026-11-08 · 状态：待评审

## 1. 产品定义

在 Windows 主机上运行的一款 **WinUI 3 桌面应用**，进程内托管一套局域网文件服务：

- 局域网内任意设备（Windows / macOS / 手机 / 平板）用浏览器访问 `http://<主机IP>:<端口>`，**无需登录**即可浏览、预览、下载文件，以及上传文件到公开目录。
- **删除、重命名、移动、新建目录、回收站、审计日志**等破坏性/管理性操作，必须**管理员在 Web 端登录**后才可执行。
- 桌面端只负责运行控制：服务开关、访问地址与二维码、运行设置、托盘。

一句话：**一台电脑 = 一个免登录可读可传、受控可管的私有 NAS。**

### 1.1 典型场景

| 角色 | 场景 |
| --- | --- |
| 访客（同事/家人） | 手机扫桌面端二维码 → 网页里拖拽上传照片/文档 → 下载共享资料 |
| 管理员（本机用户） | 桌面端查看在线情况、改端口、启停服务；浏览器登录后整理目录、清空回收站、查上传记录 |

### 1.2 命名约定

| 对象 | 名称 |
| --- | --- |
| 产品名 / 窗口标题 / 网页标题 | **LineGuard** |
| 可执行文件 / 单文件产物 | `LineGuard.exe` |
| 解决方案 / 根命名空间 | `LineGuard.sln` / `LineGuard` |
| 程序集 | `LineGuard.App`、`LineGuard.Server`、`LineGuard.Core` |
| 产品版本 | `0.1.0`（SemVer；`FileVersion` 0.1.0.0，写入 EXE 属性与“关于”页） |
| 配置目录（含密钥） | `%LOCALAPPDATA%\LineGuard\` |
| 默认存储根 | `%USERPROFILE%\LineGuard\Storage\` |
| 日志文件 | `lineguard-*.log` |
| 托盘 / 服务显示名 | LineGuard |
| Cookie / 请求头 | `lg_session`、`X-LG-CSRF` |

写法统一：界面与文件用 `LineGuard`（PascalCase）；URL、日志文件名、Cookie 用全小写 `lineguard` / `lg`。

## 2. 版本范围

### v1 包含
- 单管理员账号，首次启动引导设置密码（登录入口在 Web 端）。
- 匿名：浏览公开区、预览、下载、可上传到**任意公开目录**（可整体关闭）。
- 管理员：**仅 Web 端**登录管理（新建目录 / 改名 / 移动 / 删除 / 回收站 / 审计日志）。
- 桌面端只负责服务启停与运行设置（端口、存储根、上传限制、托盘、自启）。
- **发布为单个 `LineGuard.exe`**（自包含、免安装、免运行库），直接复制运行。
- 目录列表、搜索、排序、面包屑、网格/列表视图。
- 上传：多文件、拖拽、进度、并发 3、大小限制、重名自动改名、匿名上传限流。
- 下载：单文件、多选流式 ZIP、媒体 Range 请求（视频拖动进度条）、图片/文本/PDF 预览。
- 软删除到回收站（保留 N 天）+ 恢复 + 清空。
- 审计日志（JSONL）+ Web 管理端查看 + 导出 CSV。
- 桌面端：仪表盘、二维码、托盘、开机自启、端口冲突处理、防火墙规则提示。
- 明暗主题（跟随系统）、简体中文。

### v1 不包含（后续版本再议）
- 私有区 / 仅管理员可见区域。
- 多用户/角色/每个用户独立空间。
- 分享链接（有效期、提取码）、外网穿透、DDNS。
- 分片断点续传（超大文件弱网续传）、SMB/WebDAV 协议、移动端原生 App。
- 文件加密存储、OCR/缩略图服务端生成、版本历史、协同编辑。
- 多存储根目录聚合（虚拟盘符）。

## 3. 权限模型

| 能力 | 匿名 | 管理员 |
| --- | :---: | :---: |
| 浏览 / 预览 / 下载公开区 | ✅ | ✅ |
| 上传到公开区任意目录 | ✅（可整体关闭） | ✅ |
| 新建目录 / 重命名 / 移动 / 删除 | ❌ | ✅（Web 登录后） |
| 回收站 / 审计日志 / 文件管理 | ❌ | ✅（Web 登录后） |
| 系统设置 / 服务开关 / 端口 | ❌ | 仅桌面端本机 |

默认策略：**匿名可读公开区、可写入公开区任意已存在目录，但不能新建/改名/移动/删除；所有文件管理动作只在 Web 管理员登录后发生。**

## 4. 技术选型

| 层 | 方案 | 说明 |
| --- | --- | --- |
| 桌面 UI | **WinUI 3 + Windows App SDK**（非打包 / WindowsPackageType=None） | Fluent 控件、Mica（Win11）/ Acrylic 回退（Win10） |
| HTTP 服务 | **ASP.NET Core Kestrel（进程内托管）** | Minimal API，不额外起服务进程，生命周期随 UI |
| 前端门户 | **纯静态 ES Module SPA + Fluent 设计令牌 CSS** | 无 Node 构建链，零外部 CDN，编译为嵌入资源随单文件打包 |
| 存储 | 本地文件系统 + 原子写入 | 不引入数据库；审计用 JSONL，配置用 JSON |
| 认证 | PBKDF2-SHA256（210k 次）+ 随机令牌 + HttpOnly Cookie | 无第三方身份库 |
| 托盘 | `H.NotifyIcon.WinUI`（或 Win32 `Shell_NotifyIcon` 互操作） | WinUI 3 无原生托盘 |
| 二维码 | `QRCoder`（生成 PNG/矢量） | 手机扫码进门户 |
| 测试 | xUnit + `Microsoft.AspNetCore.Mvc.Testing` | 路径安全/认证/上传/下载重点覆盖 |
| 发布 | **单文件 EXE**：`PublishSingleFile` + 自包含 + `WindowsAppSDKSelfContained` | 一个 `LineGuard.exe`，免安装、免运行库；依赖首次启动解压到临时目录 |

### 4.1 本机环境实测结论

| 项 | 结果 |
| --- | --- |
| OS | Windows 10 IoT Enterprise LTSC 2021（10.0.19044，x64） |
| .NET SDK | 10.0.403（另有 .NET 8.0.33 运行时；无 .NET 8 SDK） |
| Visual Studio | **未安装**（vswhere 无记录） |
| Windows SDK / MSBuild | 未装独立 Windows SDK；`msbuild` 不在 PATH，`dotnet msbuild` 可用 |
| NuGet | 可用；全局缓存 `D:\NuGetCache\packages` |
| CLI 编译 | ✅ 实测通过：`dotnet build` 编译 WinUI 3（`net10.0-windows10.0.19041.0` + WinAppSDK 1.8.260921001） |
| 单文件发布 | ✅ 实测通过：产出单个 EXE，236.6 MB（含 ASP.NET Core） |
| 内嵌 Kestrel | ✅ 实测通过：WinUI 窗口 + 进程内 Kestrel，`/api/system/health` 返回 `{"status":"ok"}` |
| 端口 / 网络 | 8109 空闲；本机 IPv4 `192.168.100.3`（WLAN） |
| 管理员权限 | 当前会话非管理员；仅防火墙入站规则需要提权确认 |

结论：核心链路（CLI 编译 → 单文件 EXE → WinUI 窗口 → 进程内 Kestrel）已在临时工程验证通过，**无需安装 Visual Studio、Windows SDK、Node.js 或额外 .NET SDK**。M0 剩余项：托盘图标、应用图标与清单、单文件首次启动体验。

## 5. 系统架构

```
┌──────────────────────────── 单进程 LineGuard.exe ────────────────────────────┐
│                                                                              │
│  ┌──────────────────────┐        ┌───────────────────────────────────────┐   │
│  │   WinUI 3 桌面外壳    │  直接调用 │        ASP.NET Core Kestrel 主机        │   │
│  │  · 仪表盘 / 文件管理   │ ──────▶ │  · /api/files  · /api/auth             │   │
│  │  · 设置 / 日志 / 托盘  │ ◀────── │  · /api/admin  · 静态 wwwroot          │   │
│  └──────────────────────┘  事件/状态 └───────────────┬───────────────────────┘   │
│           │                                        │                          │
│           └──────────────┬─────────────────────────┘                          │
│                          ▼                                                    │
│           ┌──────────────────────────────────────────────┐                    │
│           │  领域服务层                                    │                    │
│           │  StorageService（路径校验/原子写/软删除/ZIP）    │                    │
│           │  AuthService（密码/会话/防爆破）                 │                    │
│           │  AuditService（JSONL 追加）· StatsService（SSE）  │                    │
│           └───────────────┬──────────────────────────────┘                    │
│                           ▼                                                    │
│           ┌──────────────────────────────────────────────┐                    │
│           │  存储根 \共享 \.lineguard                      │                    │
│           └──────────────────────────────────────────────┘                    │
└──────────────────────────────────────────────────────────────────────────────┘
        ▲ HTTP (局域网)                      ▲ HTTP
   ┌────┴─────┐                      ┌──────┴──────┐
   │ 手机浏览器 │                      │ PC 浏览器    │
   └──────────┘                      └─────────────┘
```

要点：
- **单进程**：不装 Windows 服务，避免管理员权限与服务账户的文件权限问题；关闭窗口默认缩到托盘继续服务。
- 服务监听 `0.0.0.0:Port`（IPv4，必要时双栈），启动/停止由 UI 控制，失败原因回显到仪表盘。
- 配置与密钥放 `%LOCALAPPDATA%\LineGuard\`，**不放存储根**，避免被匿名下载。
- 单实例互斥（Mutex），重复启动时唤起已有窗口。

## 6. 仓库结构

```
LineGuard/
├─ LineGuard.sln
├─ Directory.Build.props              # 统一 TFM / 版本 / 语言版本
├─ src/
│  ├─ LineGuard.App/                  # WinUI 3 外壳（exe）
│  │   ├─ App.xaml(.cs)
│  │   ├─ Views/  DashboardPage, FilesPage, TrashPage, LogsPage, SettingsPage
│  │   ├─ Controls/ Fluent 卡片、用量环图、二维码控件
│  │   ├─ Services/ HostController, TrayService, ThemeService, NavigationService
│  │   └─ Assets/
│  ├─ LineGuard.Server/               # Kestrel + API + 静态站点（类库）
│  │   ├─ Hosting/ LineGuardHost, EndpointMapping, Middleware
│  │   ├─ Endpoints/ Files, Upload, Auth, Admin, System
│  │   ├─ Services/ Storage, Auth, Audit, Stats, Settings
│  │   └─ wwwroot/  index.html, css/, js/（ES Module 模块化）
│  └─ LineGuard.Core/                 # 与宿主无关的模型/工具（安全路径、MIME、格式化）
├─ tests/LineGuard.Tests/
└─ docs/PLAN.md
```

依赖方向：`App → Server → Core`，`Core` 不依赖 ASP.NET Core，便于单元测试。

## 7. 存储模型

```
<存储根>/                      # 默认 %USERPROFILE%\LineGuard\Storage
├─ 共享/                       # 公开区：匿名可浏览/下载，可上传到任意子目录
│  ├─ 上传/                    # 默认上传落点（首次启动创建，只是默认值）
│  └─ <管理员创建的目录>         # 匿名可写入，但不能新建/改名/删除
└─ .lineguard/                 # 内部元数据（HTTP 层永远不可访问）
   ├─ trash/<yyyyMMdd-HHmmss>/ # 软删除，保留 N 天后自动清理
   ├─ audit/                   # 审计 JSONL
   └─ tmp/                     # 上传临时 .part 文件
```

规则：
- 匿名上传限定在 `共享/` 下**已存在**的目录；新建目录、改名、移动、删除一律需 Web 管理员。
- 所有路径走 `Path.GetFullPath` 归一化后校验 `StartsWith(publicRoot + separator)`；拒绝 `..`、绝对路径、驱动器号、ADS（`:`）、保留名（CON/PRN/AUX/NUL/COM1-9/LPT1-9）、结尾点/空格、非法字符、超长路径。
- 跳过/拒绝重解析点（符号链接、junction），避免越界。
- 上传先写 `.part`，完成后同卷 `File.Move` 原子落位；重名默认追加 ` (1)`。
- 访问 `.lineguard` 与以 `.` 开头的隐藏项一律 403/404。

## 8. API 设计（v1）

| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/api/system/info` | 匿名 | 名称、版本、匿名上传开关、容量统计、服务时间 |
| GET | `/api/system/health` | 匿名 | 存活探测（客户端/脚本用） |
| GET | `/api/auth/me` | 匿名 | 当前身份、是否需要初始化、CSRF Token |
| POST | `/api/auth/login` | 匿名（限流） | 密码登录 → 下发 HttpOnly 会话 Cookie |
| POST | `/api/auth/logout` | 管理员 | 注销当前会话 |
| GET | `/api/files?path=&sort=&q=` | 匿名 / 管理员 | 公开区目录列表：名称、大小、mtime、类型、是否可预览 |
| GET | `/api/files/download?path=` | 匿名 / 管理员 | 下载；支持 `Range`、`ETag`、`304` |
| GET | `/api/files/preview?path=` | 匿名 / 管理员 | 内联预览（图片/文本/PDF/音视频流） |
| POST | `/api/files/upload` | 匿名 / 管理员 | `multipart/form-data` 流式上传（匿名仅限公开区已存在目录） |
| POST | `/api/files/folder` | 管理员 | 新建目录 |
| POST | `/api/files/rename` | 管理员 | 重命名 |
| POST | `/api/files/move` | 管理员 | 移动/批量移动 |
| POST | `/api/files/delete` | 管理员 | 批量软删除 → 回收站 |
| GET | `/api/files/zip?paths=` | 匿名/管理员 | 流式 ZIP（不落临时文件） |
| GET | `/api/trash` | 管理员 | 回收站列表 |
| POST | `/api/trash/restore` | 管理员 | 恢复 |
| POST | `/api/trash/purge` | 管理员 | 清空/彻底删除 |
| GET | `/api/admin/audit?from=&to=&action=&page=` | 管理员 | 审计分页 |

统一错误体：`{ "code": "path_forbidden", "message": "…", "traceId": "…" }`，HTTP 状态码语义化。

## 9. 认证与会话

- **首次运行**：桌面端引导设置管理员密码（≥8 位），存 PBKDF2-SHA256（salt 16B / 210k 次）哈希，配置目录 ACL 仅当前用户可读。
- **会话**：登录成功生成 32B 随机令牌，`lg_session` Cookie 设置 `HttpOnly; SameSite=Strict; Path=/`（HTTPS 时加 `Secure`）；令牌仅存内存，服务重启即失效。
- **CSRF**：`GET /api/auth/me` 下发 CSRF Token；所有写操作要求请求头 `X-LG-CSRF` 与令牌匹配，并校验 `Origin/Host` 一致。
- **防爆破**：按 IP 滑窗限流（5 次/分钟），连续失败递增锁定（最长 15 分钟）；失败与锁定均记审计。
- **超时**：默认 480 分钟无操作失效（可配）；改密码/停服立即失效全部会话。
- **管理入口**：管理能力只在 Web 端开放；桌面端运行设置由本机进程直接读写，不提供管理 API 镜像。
- **运行设置**：端口、存储根、上传限制等仅能在桌面端修改（本机 OS 用户即管理员）。

## 10. 上传与下载

| 主题 | 设计 |
| --- | --- |
| 上传 | `multipart` 边读边写 `.part`；`MultipartBodyLengthLimit` 与业务上限双控；预检磁盘剩余空间；完成后原子改名；超限返回 413 并清理临时文件 |
| 进度 | 前端用 `XMLHttpRequest.upload.onprogress`（`fetch` 不支持上传进度）；并发 3，失败可单文件重试 |
| 冲突 | 同名自动 `名称 (1).扩展名`；服务端统一处理，避免竞态 |
| 下载 | 支持 `Range`/`If-Range`/`ETag`/`Last-Modified`；视频可拖动；大文件全程 `FileStream` 流式，零整文件内存 |
| 预览 | 图片/文本（截断 1MB）/PDF/音视频内联；Office 等一律 `Content-Disposition: attachment` |
| ZIP | `System.IO.Compression` 直接写响应流，边压边传；文件名按 RFC 5987 编码 |
| 客户端能力 | 断点续传（分片）列为 v1.1，v1 用浏览器原生重试 |

## 11. 安全设计

1. **路径穿越**：集中式 `StoragePath.Resolve(root, userPath)`，单测覆盖 30+ 恶意样本。
2. **不可访问区**：`.lineguard` 与 `.` 开头的隐藏项，HTTP 层永不可达。
3. **响应头**：`Content-Security-Policy: default-src 'self'; img-src 'self' data:; media-src 'self'; object-src 'none'; frame-ancestors 'none'`、`X-Content-Type-Options: nosniff`、`Referrer-Policy: no-referrer`。
4. **XSS**：文件名全部文本节点渲染，禁 `innerHTML`；上传文件名同样转义后再展示。
5. **限流**：登录限流、上传并发/速率限制、单 IP 连接上限，防内网误伤与脚本刷流量。
6. **审计**：时间、IP、UA、动作、目标路径、字节数、结果，全部落 JSONL（按天滚动，保留 90 天）。
7. **可选 IP 白名单/黑名单**：CIDR 匹配，仅对管理接口或全局生效（可配）。
8. **HTTPS（可选）**：内置自签证书生成（`CertificateRequest`），首次访问浏览器需手动信任；默认 HTTP，页面明确提示“仅限可信局域网”。
9. **匿名上传治理**：允许写入任意公开目录后，启用每 IP 上传限流（默认 60 次/分钟）、全局存储配额、审计可追溯；管理端可一键清空上传目录。

## 12. 桌面端界面（WinUI 3）

| 页面 | 内容 |
| --- | --- |
| 仪表盘 | 服务开关（大号 ToggleSwitch）、状态徽标、访问地址列表（多网卡）、二维码、在线设备数、今日上传/下载量、存储用量环图、错误提示条 |
| 运行设置 | 存储根目录（选择器）、端口、绑定地址、匿名上传开关与限流、上传上限、存储配额、回收站保留天数、会话时长、IP 白名单、HTTPS、开机自启、关闭即托盘 |
| 关于 | 版本、开源许可、诊断信息（复制到剪贴板） |

文件管理、回收站、审计日志**不在桌面端**，统一在 Web 管理员登录后完成；桌面端不镜像这些能力。

视觉规范：
- `NavigationView` 左导航 + 自定义标题栏（`ExtendsContentIntoTitleBar`）。
- Win11 用 Mica；Win10（本机 19044）自动回退 Acrylic/纯色。
- 字体 `Segoe UI Variable`（回退 `Segoe UI`），圆角 8，间距 4/8/12/16/24，主题跟随系统。
- 托盘菜单：打开门户、复制地址、启动/停止服务、退出。

## 13. Web 门户界面

- 顶部：站点名、搜索、视图切换、主题切换、管理员登录/退出。
- 主体：面包屑 + 文件区（列表/网格双态，图标按 MIME 分类），支持多选与底部操作条。
- 管理员登录后：新建目录、重命名、移动、批量删除、回收站（恢复/清空）、审计日志，均可视化分页。
- 运行设置不在 Web 端，页脚仅显示“设置请在本机桌面端修改”。
- 手机端：底部固定操作栏（上传/下载/删除），大点击区，`100dvh` 布局，禁用文本选择误触。
- 上传面板：拖拽区 + 队列（进度、速度、剩余时间、取消/重试）+ 汇总。
- 登录弹层：密码输入、错误提示、限流倒计时。
- 视觉：Fluent 令牌（中性色阶、`#0067C0` 主色、8px 圆角、32/40px 控件、毛玻璃层），明暗双主题；纯 CSS 变量实现，不依赖框架。
- 空态/加载态/错误态/无权限态全部设计到位。

## 14. 日志与审计

- 运行日志：`%LOCALAPPDATA%\LineGuard\logs\app-*.log`（Serilog 文件 sink，按天滚动，7 天）。
- 审计：`<存储根>/.lineguard/audit/yyyyMM.jsonl`（结构化，便于后续导入 Excel）。
- 事件：`service.start/stop`、`auth.login.success/fail`、`file.upload/download/delete/rename/move/folder`、`trash.restore/purge`、`settings.update`。
- 隐私：不记录文件内容，只记录路径与大小。

## 15. 配置项（默认值）

| 键 | 默认 | 范围/说明 |
| --- | --- | --- |
| `storageRoot` | `%USERPROFILE%\LineGuard\Storage` | 必须可写、非系统盘根目录 |
| `port` | `8109` | 1–65535；被占用时提示并可自动 +1 试探 |
| `bindAddress` | `0.0.0.0` | 可指定单网卡 IP |
| `publicFolder` | `共享` | 公开区目录名（相对存储根） |
| `defaultUploadFolder` | `共享/上传` | 仅作为 Web 上传的默认落点 |
| `anonymousUpload` | `true` | 关闭后匿名只能读 |
| `anonymousUploadRatePerMinute` | `60` | 每 IP 每分钟上传次数 |
| `maxUploadBytes` | `10 GB` | 单文件 |
| `storageQuotaBytes` | `0`（不限） | 超过后拒绝匿名上传 |
| `trashRetentionDays` | `30` | 0 = 不自动清理 |
| `sessionTimeoutMinutes` | `480` | |
| `ipWhitelist` | `[]` | CIDR |
| `httpsEnabled` | `false` | 自签证书 |
| `startWithWindows` | `false` | HKCU Run |
| `minimizeToTray` | `true` | |
| `theme` / `language` | `system` / `zh-CN` | |

## 16. 运行、部署与发布

- 开发：`dotnet build`；`dotnet run --project src/LineGuard.App`。
- 发布（**单个 EXE**，非打包、自包含、含 Windows App SDK）：
  ```
  dotnet publish src/LineGuard.App -c Release -r win-x64 `
    -p:WindowsPackageType=None `
    -p:SelfContained=true `
    -p:WindowsAppSDKSelfContained=true `
    -p:PublishSingleFile=true `
    -p:IncludeNativeLibrariesForSelfExtract=true `
    -p:EnableCompressionInSingleFile=true
  ```
- 产物：`publish/LineGuard.exe`（启用单文件压缩后约 97.7 MB，内含 .NET 运行时、Windows App SDK、Kestrel 与前端静态资源）。
- 代码签名：`tools/Sign-LineGuard.ps1`（自签名 `CN=LineGuard` 证书 + signtool；`-InstallRoot` 导入本机信任）。正式发布应替换为受信 CA 证书。
- 限制：单文件发布**必须自包含**（框架依赖型不支持 `PublishSingleFile`）；首次启动会把原生依赖解压到临时目录，故首启稍慢、可能被杀软扫描，之后复用缓存。
- 静态站点以嵌入资源打包（`ManifestEmbeddedFileProvider`），不依赖外部 `wwwroot` 文件。
- 首次启动：检测防火墙 → 引导添加入站规则（需管理员确认，失败则给出 netsh 命令）。
- 开机自启：HKCU `Run` 注册表项（无需管理员）。
- 端口冲突：启动失败 → 仪表盘红条 + 一键换端口；已在用则提示实际地址。
- 关闭行为：默认最小化到托盘继续服务；托盘“退出”才真正停服。
- 分发：直接复制 `LineGuard.exe` 即可使用；附一份简短使用说明（局域网访问、防火墙、二维码）。

## 17. 里程碑

| 阶段 | 交付物 | 通过标准 |
| --- | --- | --- |
| **M0 技术验证** | 最小 WinUI 3 窗口 + 内嵌 Kestrel `/api/system/health` + 托盘图标 + **单文件 EXE 发布** | 编译/发布/宿主链路**已实测通过**；剩余托盘与图标；单文件 exe 可启动且局域网可访问 |
| **M1 服务骨架** | 配置读写、存储路径安全、认证与会话、审计、静态站点骨架、错误中间件 | 单测通过；恶意路径全部拒绝；首次设置密码流程可用 |
| **M2 浏览与下载** | 目录列表、Range 下载、预览、ZIP、Web 列表页 | 手机/PC 均能浏览下载；4GB 视频拖动播放；ZIP 无临时文件 |
| **M3 上传** | 流式上传、限制、落点限制、重名处理、进度 UI | 匿名只能写入公开区已存在目录；超限 413 且无残留；并发 3 稳定 |
| **M4 管理员操作** | Web 登录、增删改移、回收站、批量、审计页 | 匿名调用管理 API 全部 403；软删除可恢复；CSRF 校验生效 |
| **M5 桌面壳与托盘** | 仪表盘/二维码/运行设置/托盘/自启/防火墙提示 | 桌面端可启停与改配置；关窗后服务仍可用；桌面端无文件管理入口 |
| **M6 打磨发布** | 兼容性矩阵测试、性能与内存、可访问性、单个 EXE 与说明 | 验收清单全绿；空载内存 < 150MB；**单文件 EXE 在干净 Win10 可跑** |

## 18. 验收标准

1. 局域网内 PC、Android、iOS 三种浏览器访问 `http://IP:8109`，首屏 < 2s（千兆内网）。
2. 匿名用户：可浏览、预览、下载、上传到公开区任意已存在目录；**任何新建目录/改名/移动/删除请求均 403**。
3. 管理员仅在 Web 端登录后：删除进回收站、可恢复；重命名/移动/新建目录正常；桌面端无文件管理入口。
4. 100 个文件、5GB 总量：上传中断不产生脏文件；超限返回 413；同名自动改名。
5. 4GB MP4 下载支持断点拖拽（206）；多选 ZIP 边压边传。
6. 服务重启后会话失效；错误密码 6 次/分钟后被限流并记录审计。
7. 关闭窗口后托盘常驻、服务可用；开机自启生效；端口冲突有明确提示。
8. 审计日志能查到“谁、何时、从哪个 IP、做了什么”。
9. 单个 `LineGuard.exe` 复制到未安装 .NET / Windows App SDK 的干净 Win10，双击即可启动并正常提供网页访问。

## 19. 风险与备选

| 风险 | 影响 | 应对 |
| --- | --- | --- |
| 无 VS，WinUI 3 CLI 编译失败 | 阻塞 UI | M0 立即验证；备选 A：安装 VS Build Tools；备选 B：**WPF + WPF-UI/Fluent 主题**，其余架构完全复用 |
| .NET 10 与 WindowsAppSDK 不兼容 | 阻塞构建 | 目标框架降为 `net8.0-windows10.0.19041.0`（SDK 10 可编译） |
| Win10 无 Mica | 观感下降 | 自动回退 Acrylic/纯色，功能不受影响 |
| 防火墙/端口被占 | 外部不可访问 | 引导添加规则 + 端口占用检测 + 一键改端口 |
| 大文件/多并发内存膨胀 | OOM、卡顿 | 全程流式；限制并发；显式配置 Kestrel 连接数与请求体上限 |
| 杀毒软件拦截内置 HTTP 监听 | 服务起不来 | 提示加入白名单；不注入系统、不写敏感目录 |
| 单文件 EXE 体积大、首启解压慢 | 分发/启动体验 | 接受百 MB 级体积；首启提示“正在初始化”；仍保留目录版发布作为备选 |
| 匿名上传被滥用（内网投毒） | 存储被占满 | 公开区隔离 + 配额 + 速率限制 + 文件大小限制 + 审计可追溯 |

## 20. 待确认决策

| # | 决策 | 结论 |
| --- | --- | --- |
| D1 | 匿名上传范围 | **已定：任意公开目录可上传**（任意已存在目录，不含新建） |
| D2 | 管理员入口 | **已定：仅 Web 端**（桌面端只做启停与运行设置） |
| D3 | 私有区 | **已定：不做** |
| D4 | 默认端口 | **已定：8109**（可改） |
| D5 | 分片断点续传 | 不做，v1.1 再加 |
| D6 | 发布形态 | **已定：单个 `LineGuard.exe`**（自包含、免安装） |

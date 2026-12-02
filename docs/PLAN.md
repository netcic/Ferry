# 萤火虫 Lumin — 局域网文件服务 · 详细计划

> 产品版本 0.2.7 · 计划 v0.2 · 2026-11-16 · 状态：HTTP / WebDAV / SMB 三协议已实现

## 1. 产品定义

在 Windows 主机上运行的一款 **Tauri 2 + Vue 3 桌面应用**，进程内托管一套局域网文件服务：

- **HTTP 网页**：局域网内任意设备用浏览器访问 `http://<主机IP>:<端口>`，无需安装客户端即可浏览、预览、下载、上传。
- **WebDAV**：挂载在 `http://<主机IP>:<端口>/dav`，Windows 资源管理器 / macOS Finder 可映射为网络驱动器。
- **SMB**：SMB2/3 共享，Windows 资源管理器输入 `\\<主机IP>\<共享名>` 即可匿名读写，默认端口 445。
- 桌面端只负责运行控制：服务开关、访问地址与二维码、运行设置、托盘。

一句话：**一台电脑 = 一个网页可读可传、可挂载为网络驱动器的私有 NAS。**

### 1.1 命名约定

| 对象 | 名称 |
| --- | --- |
| 产品名 | **萤火虫 Lumin** |
| 窗口标题 | 萤火虫 Lumin |
| 可执行文件 | `lumin-desktop.exe` |
| 安装包 / 便携包 | `Lumin-Setup-0.2.7.exe` / `Lumin-Portable-0.2.7.zip` |
| crate | `lumin-desktop`、`lumin-server` |
| 产品版本 | `0.2.7` |
| 配置目录 | `%LOCALAPPDATA%\Lumin\` |
| 默认存储根 | `%USERPROFILE%\Lumin\Storage\` |
| 托盘 / 服务显示名 | 萤火虫 Lumin |

## 2. 版本范围

### v0.2.3 包含
- 单管理员账号，首次启动引导设置密码（登录入口在 Web 端）。
- 匿名：浏览公开区、预览、下载、可上传到**任意公开目录**（可整体关闭）。
- 管理员：**仅 Web 端**登录管理（新建目录 / 改名 / 移动 / 删除 / 回收站 / 审计日志）。
- **HTTP 文件服务**：目录列表、搜索、排序、面包屑、网格/列表视图、范围下载、媒体预览、流式 ZIP。
- **WebDAV 文件服务**：`/dav` 下支持 PROPFIND / GET / HEAD / PUT / DELETE / MKCOL / MOVE / COPY / LOCK，共享整个存储目录。
- **SMB2/3 文件服务**：公开读写共享，共享名与端口可配置，绑定失败时在界面明确提示。
- 桌面端：**无标题栏自绘窗口**（拖动区 + 最小化 + 隐藏到托盘）、单页“文件服务”面板、二维码、托盘菜单、开机自启。
- **已移除**：网络扫描服务、网络打印（IPP）服务。
- 明暗主题（跟随系统）、简体中文。

## 3. 权限模型

| 能力 | 匿名 | 管理员 |
| --- | :---: | :---: |
| 浏览 / 预览 / 下载公开区 | ✅ | ✅ |
| 上传到公开区任意目录 | ✅（可整体关闭） | ✅ |
| 新建目录 / 重命名 / 移动 / 删除 | ❌ | ✅（Web 登录后） |
| 回收站 / 审计日志 / 文件管理 | ❌ | ✅（Web 登录后） |
| 系统设置 / 服务开关 / 端口 | ❌ | 仅桌面端本机 |
| WebDAV / SMB 读写 | ✅（局域网内） | ✅ |

## 4. 技术选型

| 层 | 方案 | 说明 |
| --- | --- | --- |
| 桌面 UI | **Tauri 2 + Vue 3 + Naive UI** | 系统 WebView2 渲染；无边框窗口、托盘、命令由 Rust 侧负责 |
| HTTP / WebDAV | **axum 0.8（进程内托管）** | WebDAV 以 `/dav` 嵌套路由实现，与网页共用端口 |
| SMB | **smb-server 0.10（进程内托管）** | SMB2/3 服务端，公开读写共享，445 端口需管理员权限 |
| 前端门户 | Vue 3 + Vite 静态站点 | 构建产物作为嵌入资源由文件服务下发，零外部 CDN |
| 存储 | 本地文件系统 + 原子写入 | 不引入数据库；审计用 JSONL，配置用 JSON |
| 认证 | PBKDF2-SHA256 + 随机令牌 + HttpOnly Cookie | 无第三方身份库 |
| 托盘 | Tauri `tray-icon` + 单实例插件 | 关闭窗口隐藏到托盘继续服务 |
| 二维码 | `qrcode` crate | 生成 PNG / data URL |
| 测试 | Rust 单元/集成测试（`cargo test`） | 87 项：路径安全 / 认证 / 限流 / 存储 / ZIP / 二维码 |
| 发布 | **MSVC 单文件 EXE + NSIS 安装包** | 静态链接 WebView2Loader，仅依赖系统 DLL |

### 4.1 本机环境实测结论

| 项 | 结果 |
| --- | --- |
| OS | Windows 10 IoT Enterprise LTSC 2021（10.0.19044，x64） |
| Rust | 1.99.1 `stable-x86_64-pc-windows-msvc`，由 `desktop/rust-toolchain.toml` 固定 |
| MSVC / SDK | VS Community 2026 的 MSVC 14.51 + Windows SDK 10.0.26100 |
| 前端 | Node + Vite 6 + Vue 3.5 + Naive UI 2.41 |
| 打包 | Scoop 安装的 NSIS 3.11；`tools/Sign-Lumin.ps1` 自签名 |
| 测试 | ✅ 87 项通过（lumin-server） |
| 端口 / 网络 | HTTP 8109；SMB 445（需管理员） |

## 5. 系统架构

```
┌──────────────────── 单进程 lumin-desktop.exe ─────────────────────────┐
│  ┌──────────────────────┐  invoke/事件  ┌────────────────────────────┐ │
│  │  Tauri 2 桌面外壳     │ ───────────▶ │  axum 文件服务（进程内）     │ │
│  │  · 无边框单页         │ ◀─────────── │  · /api/*（网页与 API）     │ │
│  │  · 托盘 / 设置        │              │  · /dav/*（WebDAV）         │ │
│  └──────────────────────┘              └──────────────┬─────────────┘ │
│           │                                          │               │
│           │                              ┌───────────▼─────────────┐ │
│           │                              │ smb-server（0.0.0.0:445）│ │
│           │                              └───────────┬─────────────┘ │
│           └──────────────────────────┬───────────────┘               │
│                                      ▼                                │
│                    存储根 \共享 / .lumin（内部元数据）                 │
└───────────────────────────────────────────────────────────────────────┘
        ▲ HTTP / WebDAV                      ▲ SMB
   ┌────┴─────┐                      ┌──────┴──────┐
   │ 手机/PC 浏览器 │                  │ 资源管理器 / Finder │
   └──────────┘                      └─────────────┘
```

要点：
- **单进程**：不装 Windows 服务；关闭窗口默认缩到托盘继续服务。
- WebDAV 与网页共用 HTTP 端口，开关在设置中控制，关闭后 `/dav` 返回 404。
- SMB 独立端口（默认 445），非管理员运行时绑定失败，错误回显在 SMB 卡片。
- 配置与密钥放 `%LOCALAPPDATA%\Lumin\`，**不放存储根**，避免被匿名下载。
- 单实例由 `tauri-plugin-single-instance` 保证，重复启动时唤起已有窗口。

## 6. 仓库结构

```
Lumin/
├─ desktop/
│  ├─ src/                        # Vue 3 前端（单页文件服务面板 + 自绘标题栏）
│  ├─ src-tauri/                  # Tauri 2 桌面壳（无边框窗口、托盘、命令注册）
│  ├─ lumin-server/               # axum 文件服务 + WebDAV + SMB 宿主
│  ├─ artifacts/                  # 安装包与便携包产物
│  ├─ rust-toolchain.toml         # 固定 MSVC 工具链
│  └─ package.json / vite.config.js
├─ tools/Sign-Lumin.ps1       # 自签名脚本（默认签 artifacts 下 exe）
└─ docs/PLAN.md
```

依赖方向：`lumin-desktop → lumin-server`。

## 7. 存储模型

```
<存储根>/                      # 默认 %USERPROFILE%\Lumin\Storage
├─ 共享/                       # 公开区：匿名可浏览/下载，可上传到任意子目录
│  ├─ 上传/                    # 默认上传落点
│  └─ <管理员创建的目录>
└─ .lumin/                     # 内部元数据（HTTP / WebDAV / SMB 均不可访问）
   ├─ trash/<yyyyMMdd-HHmmss>/
   ├─ audit/
   └─ tmp/
```

规则：
- 匿名上传限定在 `共享/` 下**已存在**的目录；新建目录、改名、移动、删除一律需 Web 管理员。
- 所有路径归一化后校验必须位于根目录内；拒绝 `..`、绝对路径、驱动器号、ADS、保留名、结尾点/空格、非法字符、超长路径。
- 跳过/拒绝重解析点（符号链接、junction），避免越界；WebDAV 与 SMB 同样跳过符号链接。
- 上传先写 `.part`，完成后同卷 `File.Move` 原子落位；重名默认追加 ` (1)`。
- 访问 `.lumin` 与以 `.` 开头的隐藏项一律 403/404。

## 8. API 设计

| 方法 | 路径 | 权限 | 说明 |
| --- | --- | --- | --- |
| GET | `/api/system/info` | 匿名 | 名称、版本、匿名上传开关、容量统计、服务时间 |
| GET | `/api/system/health` | 匿名 | 存活探测 |
| GET | `/api/auth/me` | 匿名 | 当前身份、是否需要初始化、CSRF Token |
| POST | `/api/auth/login` | 匿名（限流） | 密码登录 → 下发 HttpOnly 会话 Cookie |
| POST | `/api/auth/logout` | 管理员 | 注销当前会话 |
| GET | `/api/files?path=&sort=&q=` | 匿名 / 管理员 | 目录列表 |
| GET | `/api/files/download?path=` | 匿名 / 管理员 | 下载；支持 `Range`、`ETag`、`304` |
| GET | `/api/files/preview?path=` | 匿名 / 管理员 | 内联预览 |
| POST | `/api/files/upload` | 匿名 / 管理员 | 流式上传 |
| POST | `/api/files/folder` | 管理员 | 新建目录 |
| POST | `/api/files/rename` | 管理员 | 重命名 |
| POST | `/api/files/move` | 管理员 | 移动 |
| POST | `/api/files/delete` | 管理员 | 批量软删除 |
| GET | `/api/files/zip?paths=` | 匿名 / 管理员 | 流式 ZIP |
| GET | `/api/trash` | 管理员 | 回收站列表 |
| POST | `/api/trash/restore` | 管理员 | 恢复 |
| POST | `/api/trash/purge` | 管理员 | 清空 |
| GET | `/api/admin/audit?...` | 管理员 | 审计分页 |
| OPTIONS / PROPFIND / GET / HEAD / PUT / DELETE / MKCOL / MOVE / COPY / LOCK / UNLOCK | `/dav/*` | 局域网 | WebDAV 文件服务 |

## 9. 桌面端界面

**无标题栏单页布局**：

| 区域 | 内容 |
| --- | --- |
| 自绘标题栏（46px） | 拖动区（`data-tauri-drag-region`）、品牌“萤火虫 Lumin”、最小化、隐藏到托盘；双击拖动区最大化 |
| 协议卡片（3 列） | HTTP 网页（启停/重启/健康检查/局域网地址/二维码切换）、WebDAV（地址/复制/开关）、SMB（共享地址/端口/共享名/启停/错误提示） |
| 存储空间 | 已用 / 磁盘剩余 / 存储目录 / 共享根目录 / 打开目录 |
| 扫码访问 | 当前 URL 二维码，点击局域网地址可切换 |
| 当前策略 | 匿名上传、限流、回收站保留、登录会话、单文件上限、空间配额 |
| 设置弹窗 | 站点名、端口、绑定地址、存储与公开目录、匿名上传、限流、单文件上限、配额、回收站、会话时长、**WebDAV 开关**、**SMB 开关/端口/共享名**、主题、开机自启、关闭即托盘 |

文件管理、回收站、审计日志**不在桌面端**，统一在 Web 管理员登录后完成。

视觉规范：
- 中性极简：背景 `#FAFAFA`、卡片 `#FFFFFF` + `1px #E4E4E7` 边框 + 极轻阴影，文字三级灰阶 `#18181B / #3F3F46 / #71717A`。
- 彩色只用于 CTA（`#4F46E5` 靛蓝）与焦点环；状态胶囊、标签、提示条全部灰度。
- 字体 `Inter`（回退 `Segoe UI` / `Microsoft YaHei UI`），圆角 14（卡片）/10（控件），内容区 `max-width 1120`、卡片间距 20。
- 托盘菜单：显示主界面、打开网页、退出。

## 10. Web 门户界面

- 顶部：站点名、搜索、视图切换、主题切换、管理员登录/退出。
- 主体：面包屑 + 文件区（列表/网格双态），支持多选与底部操作条。
- 管理员登录后：新建目录、重命名、移动、批量删除、回收站、审计日志。
- 手机端：底部固定操作栏，`100dvh` 布局。
- 上传面板：拖拽区 + 队列（进度、速度、剩余时间、取消/重试）。
- 视觉：中性灰阶 + `#4F46E5` CTA，明暗双主题，纯 CSS 变量。

## 11. 日志与审计

- 运行日志：`%LOCALAPPDATA%\Lumin\logs\app-*.log`（按天滚动，7 天）。
- 审计：`<存储根>/.lumin/audit/yyyyMM.jsonl`。
- 事件：`service.start/stop`、`smb.start/stop`、`auth.login.success/fail`、`file.upload/download/delete/rename/move/folder`、`trash.restore/purge`、`settings.update`。
- 隐私：不记录文件内容，只记录路径与大小。

## 12. 配置项（默认值）

| 键 | 默认 | 范围/说明 |
| --- | --- | --- |
| `storageRoot` | `%USERPROFILE%\Lumin\Storage` | 必须可写、非系统盘根目录 |
| `port` | `8109` | 1–65535 |
| `bindAddress` | `0.0.0.0` | 可指定单网卡 IP |
| `publicFolder` | `共享` | 公开区目录名 |
| `defaultUploadFolder` | `共享/上传` | Web 上传默认落点 |
| `anonymousUpload` | `true` | 关闭后匿名只能读 |
| `anonymousUploadRatePerMinute` | `60` | 每 IP 每分钟上传次数 |
| `maxUploadBytes` | `10 GB` | 单文件 |
| `storageQuotaBytes` | `0`（不限） | 超过后拒绝匿名上传 |
| `trashRetentionDays` | `30` | |
| `sessionTimeoutMinutes` | `480` | |
| `webdavEnabled` | `true` | 关闭后 `/dav` 返回 404 |
| `smbEnabled` | `true` | 关闭后不启动 SMB |
| `smbPort` | `445` | 非管理员运行时绑定失败 |
| `smbShareName` | `Lumin` | 资源管理器中的共享名 |
| `startWithWindows` | `false` | HKCU Run |
| `minimizeToTray` | `true` | |
| `theme` | `system` | |

## 13. 运行、部署与发布

- 开发：`cd desktop && npm install && npm run tauri dev`；只调前端可单独跑 `npm run dev`。
- 构建：
  ```
  cd desktop
  npm run build
  cargo build --release --features custom-protocol --manifest-path src-tauri/Cargo.toml
  ```
  （`desktop/rust-toolchain.toml` 固定 `stable-x86_64-pc-windows-msvc`；`custom-protocol` 必须显式开启，否则 Tauri 按 dev 模式加载 `devUrl`。）
- 产物：`desktop/src-tauri/target/release/lumin-desktop.exe`。
- 安装包：`makensis desktop/artifacts/installer.nsi` → `Lumin-Setup-0.2.7.exe`；便携包 `Lumin-Portable-0.2.7.zip`。
- 代码签名：`tools/Sign-Lumin.ps1`（自签名 `CN=Lumin` 证书 + signtool + RFC3161 时间戳；`-InstallRoot` 导入本机信任）。顺序：先签 exe → 打安装包 → 再签安装包。
- 首次启动：检测防火墙 → 引导添加入站规则（HTTP 8109；SMB 445 需管理员）。
- 关闭行为：默认隐藏到托盘继续服务；托盘“退出”才真正停服。
- 分发：安装包或便携 exe 二选一，附一份简短使用说明（局域网访问、WebDAV 挂载、SMB 共享、防火墙、二维码）。

## 14. 验收标准

1. 局域网内 PC、Android、iOS 浏览器访问 `http://IP:8109`，浏览、预览、下载、上传正常。
2. 匿名用户新建目录/改名/移动/删除请求一律 403；管理员 Web 登录后正常。
3. Windows 资源管理器可将 `http://IP:8109/dav` 映射为网络驱动器，并能新建、写入、删除文件。
4. 资源管理器访问 `\\IP\Lumin`（需管理员权限与 445 端口可用）可读写共享目录。
5. 关闭窗口后托盘常驻、服务可用；托盘“退出”后 HTTP、WebDAV、SMB 全部停止。
6. 主界面无系统标题栏，拖动区可移动窗口，最小化与隐藏按钮生效。
7. 单个 `lumin-desktop.exe` 复制到干净 Win10 双击即可启动并正常提供服务。
8. `cargo test` 87 项全部通过。

## 15. 风险与备选

| 风险 | 影响 | 应对 |
| --- | --- | --- |
| SMB 445 端口需管理员权限 | 非管理员启动时共享不可用 | 界面明确提示；可改端口；建议以管理员身份运行或安装后提权 |
| 445 被系统 SMB 服务占用 | 绑定失败 | 错误提示端口占用，引导关闭 Windows 自带 SMB 服务 |
| WebDAV 客户端兼容性 | 部分客户端需要 LOCK | 已实现 LOCK/UNLOCK 占位与 `MS-Author-Via: DAV` |
| 防火墙拦截 8109/445 | 外部不可访问 | 引导添加规则 + 界面提示 |
| 大文件/多并发内存膨胀 | OOM、卡顿 | 全程流式；限制并发；显式配置 axum 请求体上限 |
| 杀毒软件拦截内置监听 | 服务起不来 | 提示加入白名单；不注入系统、不写敏感目录 |
| 自签名证书不被信任 | 安装时 SmartScreen 提示 | `-InstallRoot` 导入本机信任；正式分发换受信 CA |
| 匿名上传/共享被滥用 | 存储被占满 | 公开区隔离 + 配额 + 速率限制 + 审计可追溯 |

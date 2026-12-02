# 萤火虫 Lumin

> 一台电脑 = 一个网页可读可传、可挂载为网络驱动器的私有局域网文件服务。

萤火虫（Lumin）是一款运行在 Windows 上的**局域网文件服务桌面应用**。它把本机的一个目录变成整网可访问的文件中心：浏览器直接打开网页门户上传/下载/预览，WebDAV 挂载为网络驱动器，SMB 在资源管理器里匿名读写。桌面端只负责服务的开关、访问地址、二维码、运行设置与托盘，进程内嵌 HTTP / WebDAV / SMB 三套服务，不依赖外部程序。

当前版本：**0.2.9**（2026-12-03）

---

## 功能特性

- **三路投递，同一份文件**
  - **HTTP 网页门户**：局域网内任意设备用浏览器访问 `http://<主机IP>:8109`，无需安装客户端即可浏览、搜索、预览、上传、下载、打包 ZIP。
  - **WebDAV**：`http://<主机IP>:8109/dav`，Windows 资源管理器 / macOS Finder 可映射为网络驱动器。
  - **SMB2/3**：资源管理器输入 `\\<主机IP>\Lumin`，默认端口 445，匿名读写。
- **扫码连接**：桌面端生成二维码，手机扫一下直达门户，不用手敲地址。
- **用户与私有区**（0.2.5+）：管理员 + 自助注册用户，每人一个 `私有/<用户名>/` 目录，上传/下载/预览/建目录/重命名/移动/删除/回收站能力与公共区一致，仅限本人；管理员可在「用户」页管理所有账号。
- **权限与安全**：公共区写操作仅管理员；失败登录锁定、会话超时、匿名上传限流、PBKDF2-SHA256 密码、HttpOnly Cookie、路径穿越双重防护、审计日志（含 actor）。
- **桌面控制台**：无边框自绘窗口、玻璃质感、托盘常驻（关闭窗口隐藏到托盘继续服务）、开机自启、单实例、系统目录选择器。
- **双主题**：浅色 / 深色，遵循系统 `prefers-color-scheme`，正文对比度 ≥ 4.5:1。
- **零外部依赖**：前端静态资源内嵌进 EXE，运行时只需系统 WebView2；不引入数据库（配置 JSON、审计 JSONL）。

---

## 快速开始

### 直接使用（推荐）

到 [Releases](../../releases) 下载对应版本，二选一：

| 产物 | 说明 |
| --- | --- |
| `Lumin-Setup-0.2.9.exe` | NSIS 安装包，一路下一步即可，可注册开机自启 |
| `Lumin-Portable-0.2.9.zip` | 便携版，解压后运行 `lumin-desktop.exe` |

启动后桌面上会出现控制台窗口，「网页投递」卡片会显示访问地址与二维码；同一局域网内的设备打开该地址即可。

- 端口：`8109`（HTTP/WebDAV 共用），`445`（SMB），均可在「服务设置」中修改。
- 默认存储根目录：`%USERPROFILE%\Lumin\Storage\`
- 配置文件：`%LOCALAPPDATA%\Lumin\`（JSON，camelCase）
- 用户数据：`存储根/.Lumin/users.json`（切换存储根不会自动迁移，需手动拷贝）
- 局域网访问：确保 Windows 防火墙放行相应端口；SMB 445 需要管理员权限绑定。

### 从源码构建

环境要求：Windows、Node.js 18+、Rust（MSVC toolchain）、WebView2 Runtime。

```bash
cd desktop
npm ci                      # 安装前端依赖
npm run typecheck           # 类型检查
npm run build               # 桌面 + 门户前端构建
```

构建带内嵌前端资源的生产 EXE（**必须用 Tauri CLI，不能只跑 cargo build**，否则产物会退化成连开发端口 1420 的开发模式）：

```bash
cd desktop
npx tauri build --no-bundle
```

产物位于 `desktop/src-tauri/target/release/lumin-desktop.exe`。

打包发布包（在 `desktop/artifacts/` 目录下）：

```bash
makensis installer.nsi
Compress-Archive -Path lumin-desktop.exe -DestinationPath Lumin-Portable-0.2.9.zip
```

开发模式（前端热更新）：`npm run dev`（桌面，端口 1420）与 `npm run dev:portal`（门户，端口 1421）。

---

## 访问方式

| 方式 | 地址 | 用途 |
| --- | --- | --- |
| 网页门户 | `http://<主机IP>:8109` | 浏览器浏览 / 上传 / 下载 / 预览 / 用户管理 |
| WebDAV | `http://<主机IP>:8109/dav` | 映射为网络驱动器 |
| SMB | `\\<主机IP>\Lumin` | 资源管理器匿名读写（默认 445） |

WebDAV 与 SMB 的共享根只指向**公共区**，不会暴露任何用户私有目录。

---

## 技术架构

| 层 | 技术 |
| --- | --- |
| 桌面壳 | Tauri 2（Rust）+ `tauri-plugin-single-instance` + `tray-icon` |
| 桌面 UI | React 18 + TypeScript + Semi UI + Vite 6 |
| 门户 UI | React 18 + Semi UI，Vite 独立构建产物，由服务进程内嵌下发 |
| HTTP / WebDAV | axum 0.8（Rust 进程内托管，`/dav` 嵌套路由共用端口） |
| SMB | `smb-server` 0.10（Rust 进程内托管，SMB2/3） |
| 认证 | PBKDF2-SHA256 + HMAC + 随机令牌 + HttpOnly Cookie |
| 二维码 | `qrcode` crate |
| 存储 | 本地文件系统 + 原子写入；配置 JSON、审计 JSONL |
| 发布 | MSVC 单文件 EXE + NSIS 安装包 |

### 目录结构

```
Lumin/
├── desktop/
│   ├── src/
│   │   ├── desktop/        # 桌面控制台（React）
│   │   ├── portal/         # 网页门户（React）
│   │   ├── lib/            # 共享类型与 mock
│   │   ├── lumin-theme.css # 萤火虫暖黄设计令牌与覆盖层
│   │   └── styles.css      # 主样式
│   ├── src-tauri/          # Tauri 桌面壳与主进程命令
│   │   ├── src/main.rs
│   │   ├── src/commands.rs
│   │   ├── tauri.conf.json
│   │   └── Cargo.toml
│   ├── lumin-server/       # 文件服务核心（axum / WebDAV / SMB / 认证 / 存储）
│   ├── artifacts/          # 构建产物与安装包脚本（.gitignore）
│   ├── package.json
│   └── vite.config.ts
├── docs/                   # 计划与设计文档
├── tools/                  # 签名等辅助脚本
└── CHANGELOG.md
```

### 服务启动与退出

桌面主进程（`desktop/src-tauri/src/main.rs`）在启动时加载配置、注册 Tauri 单实例与托盘，并按设置拉起 HTTP/WebDAV 与 SMB 服务；关闭窗口按 `minimizeToTray` 决定隐藏到托盘还是退出，退出前会停止所有服务并清理托盘图标。SMB 只共享公共区目录，从设计上避免匿名挂载泄露私有文件。

---

## 设计体系

沿用「萤火虫暖黄」令牌（`desktop/src/lumin-theme.css`）：暖黄主色 `#FFC53D`、深蓝夜空墨色、浅色面 `#FFFFFF` / 暖白柔和面、深墨玻璃质感；浅/深两套令牌各自保证文字对比度 ≥ 4.5:1。界面改色请优先改令牌文件，避免在组件里写死色值；历史冷灰 / 天青 / 薄荷青规则已清理。

---

## 常见问题

- **打开 EXE 报「无法访问此页面 / ERR_CONNECTION_REFUSED」**：说明拿到的是开发模式产物（直接 `cargo build --release` 生成，没内嵌前端资源）。请用 `npx tauri build --no-bundle` 重新构建。
- **局域网设备访问不到**：检查防火墙是否放行 8109；确认手机/电脑在同一网段；桌面端「网页投递」卡片显示的 LAN 地址是否正确，必要时在「服务设置」里指定「管理网卡」。
- **WebDAV / SMB 无法挂载**：确认对应开关已启用；SMB 445 绑定失败通常是权限不足，界面会显示明确错误。
- **切换存储根后用户账号不见了**：`users.json` 不随存储根迁移，需从旧根的 `.Lumin/users.json` 手动拷贝到新根。
- **忘记管理员密码**：删除配置目录下的 `users.json` 会丢失所有账号；如仍需保留数据，请从备份恢复该文件。

---

## 文档

- [更新日志](CHANGELOG.md)
- [详细计划](docs/PLAN.md)
- [半朴素 Token 映射](docs/semi-naive-token-mapping.md)

---

## 许可

本项目为私有/内部使用项目，未附开源许可证。详见仓库说明。

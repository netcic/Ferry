# 萤火虫（Lumin）设计系统 · 落地说明

本项目已把原「极简冷灰 / 天空蓝白科技」皮肤替换为 **萤火虫（Lumin）** 视觉体系：以暖黄光点与深蓝夜空为隐喻，形成温暖、轻盈、有科技感的一致视觉。

## 1. 改动文件

| 文件 | 作用 |
|---|---|
| `desktop/src/lumin-theme.css`（新增） | Lumin 设计令牌 + 语义化覆盖层；在 `styles.css` 之后加载，用相同/更高特异性覆盖旧色，不改动任何布局规则 |
| `desktop/src/desktop/main.tsx` | 桌面端入口：`import '../lumin-theme.css'` |
| `desktop/src/portal/main.tsx` | Web 门户入口：`import '../lumin-theme.css'` |
| `desktop/src/theme.ts` | `ThemePreference` 扩展为 `'light' \| 'dark'`；`applyTheme(preference)` 默认亮色，body 上设 `theme-mode="dark"` 可切到深蓝夜空 |

> 构建产物：`dist/`（桌面）、`.portal-build/` + `lumin-server/assets`（门户）。Rust 端 `include_str!` 无需改动，重新 `cargo build` 即可生效。

## 2. 设计令牌（核心）

| 类别 | 令牌 | 值 |
|---|---|---|
| 品牌主色 | `--lumin-primary` | `#FFC53D`（暗色 `#FFD666`） |
| 品牌基底 | `--lumin-deep` | `#1A1F36` |
| 高光 | `--lumin-glow` | `#FFE58F` |
| 光晕 | `--lumin-shadow-glow` | `0 0 24px rgba(255,197,61,.35)` |
| 成功 / 警告 / 错误 / 信息 | `--lumin-success/warning/error/info` | `#52C41A / #FAAD14 / #FF4D4F / #1890FF` |
| 页面 / 卡片 | `--lumin-canvas / --lumin-surface` | `#F7F8FA / #FFFFFF`（暗色 `#12162A / #1A1F36`） |
| 文字 | `--lumin-ink / -soft / -muted` | `#1F2937 / #4B5563 / #9CA3AF` |
| 边框 | `--lumin-line` | `#E8EAED`（暗色 `#2A3150`） |
| 圆角 | `--lumin-radius-sm/md/lg/xl/full` | `4 / 8 / 12 / 20 / 999px` |
| 阴影 | `--lumin-shadow-sm/md/lg` | 基于 `rgba(16,24,40,…)` |
| 间距 | `--sp-1..7` | `4 / 8 / 12 / 16 / 24 / 32 / 48px` |
| 动效 | `--lumin-t-fast/base/slow` | `150 / 200 / 300ms` |

旧令牌 `--paper-*`、`--ls-*`、`--glass-*`、`--semi-color-*`、`--btn-primary-*` 全部桥接到 Lumin 令牌，避免逐屏硬编码。

## 3. 视觉映射

- **主按钮**：暖黄品牌渐变 `linear-gradient(135deg,#FFC53D,#FFE58F)`，深蓝字 `#1A1F36`，Hover 叠加 `24px` 光晕；Danger 沿用语义红。
- **侧栏指示器**：暖黄渐变 + `0 0 16px` 暖黄光晕，替代原来高饱和天青 `#00A0E9`。
- **协议卡 / 面板**：白底、12px 圆角、轻阴影；Hover 上移 2px + 暖黄边框；标题字距 `-0.02em`。
- **状态胶囊**：`on` 态品牌暖黄光晕；HTTP/DAV/SMB 服务态用 Lumin Success 绿，保留语义区分。
- **表格**：表头浅灰、行高 48、Hover 暖黄微光 `#FFFDF5`、选中行左侧 3px 暖黄描边。
- **输入框**：40px 高、8px 圆角，Focus 暖黄描边 + `0 0 0 3px rgba(255,197,61,.24)` 外发光。
- **二维码 / 进度条 / 文件图标 / 标签**：统一暖黄 / 墨色体系，暗色下自动切换为更亮的黄。
- **弹窗**：20px 大圆角，遮罩 `rgba(26,31,54,.45)` + 4px 模糊；Toast 顶部居中距顶 24px。
- **字体**：`Inter, "PingFang SC", "Microsoft YaHei", sans-serif`，代码用等宽字体；标题 `600/700` + 负字距。

## 4. 动效与可访问性

- 按钮 Hover 150ms ease-out，卡片 Hover 200ms ease，弹窗 250ms smooth，页面 300ms ease-in-out；加载光点 `1.2s linear infinite`。
- `prefers-reduced-motion: reduce` 时关闭全部动画与位移。
- `:focus-visible` 统一 2px 暖黄描边 + 2px 偏移；语义色不单独承载状态（胶囊同时有文字/圆点）。
- 暗色模式采用 `#12162A` 夜空底色而非纯黑，主色调亮至 `#FFD666`，光晕更明显。

## 5. 验证结果

```
npm run build
  typecheck       ✓ tsc --noEmit
  build:desktop   ✓ 3879 modules，CSS 56.75 kB
  build:portal    ✓ app.css 266.96 kB，app.js 775.86 kB
  → lumin-server/assets 已同步（index.html / app.js / app.css）
```

仅有 Vite 对 portal bundle >500kB 的体积警告，不影响功能。

## 6. 切换暗色模式

`applyTheme` 已支持暗色；在应用初始化处（或设置页）调用：

```ts
import { applyTheme } from './theme'
applyTheme('dark')   // body[theme-mode='dark'] → 深蓝夜空配色
```

或在浏览器/容器里直接设置 `document.body.setAttribute('theme-mode', 'dark')`，令牌会自动切换。

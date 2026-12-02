# Naive UI 与 Semi Design 设计 Token 映射表

> 用途：方案 A 落地参考 —— 萤火虫保留 Naive UI 技术栈，按 Semi Design 设计语言校准视觉。
> 数据来源：Semi 官方 `@douyinfe/semi-theme-default`（global.scss / _palette.scss / variables.scss）与 semi.design 文档；Naive UI `naive-ui@2.41.0` 官方主题产物。所有默认值均为浅色模式。

## 1. 功能色（Brand / Functional）

| 语义 | Semi token | Semi 默认值 | Naive UI override 键 | Naive 默认值 | 萤火虫当前值 | 映射建议 |
|---|---|---|---|---|---|---|
| 主要色 | `--semi-color-primary` | `#0064FA`（blue-5） | `common.primaryColor` | `#18a058` | `#4F46E5` | 保持品牌靛蓝，或切 Semi 亮蓝 |
| 主要色-悬浮 | `--semi-color-primary-hover` | `#0062D6`（blue-6） | `common.primaryColorHover` | `#36ad6a` | `#4338CA` | 按品牌色梯度下移一档 |
| 主要色-按下 | `--semi-color-primary-active` | `#004FB3`（blue-7） | `common.primaryColorPressed` | `#0c7a43` | `#3730A3` | 同上 |
| 主要色-禁用 | `--semi-color-primary-disabled` | `#98CDFD`（blue-2） | —（Naive 用 `opacityDisabled: 0.5`） | 透明度过渡 | — | Semi 用浅色实色，Naive 用透明度，观感接近 |
| 主要色-浅底 | `--semi-color-primary-light-default` | `#EAF5FF`（blue-0） | —（Naive 无对应全局键，组件内如 `Tag`/`Alert` 自带浅色算法） | — | — | 需浅底主色时按品牌色 8% 透明度自算 |
| 成功 | `--semi-color-success` | `#3BB346`（green-5） | `common.successColor` | `#18a058` | 未覆盖 | `#3BB346` |
| 成功-悬浮 | `--semi-color-success-hover` | `#30953B`（green-6） | `common.successColorHover` | `#36ad6a` | 未覆盖 | `#30953B` |
| 成功-按下 | `--semi-color-success-active` | `#25772F`（green-7） | `common.successColorPressed` | `#0c7a43` | 未覆盖 | `#25772F` |
| 警告 | `--semi-color-warning` | `#FC8800`（orange-5） | `common.warningColor` | `#f0a020` | 未覆盖 | `#FC8800` |
| 警告-悬浮 | `--semi-color-warning-hover` | `#D26700`（orange-6） | `common.warningColorHover` | `#fcb040` | 未覆盖 | `#D26700`（注意：Semi 悬浮变深，Naive 默认变浅） |
| 警告-按下 | `--semi-color-warning-active` | `#A84A00`（orange-7） | `common.warningColorPressed` | `#c97c10` | 未覆盖 | `#A84A00` |
| 危险 | `--semi-color-danger` | `#F93920`（red-5） | `common.errorColor` | `#d03050` | 未覆盖 | `#F93920` |
| 危险-悬浮 | `--semi-color-danger-hover` | `#D52515`（red-6） | `common.errorColorHover` | `#de576d` | 未覆盖 | `#D52515`（同样注意深浅方向相反） |
| 危险-按下 | `--semi-color-danger-active` | `#B2140C`（red-7） | `common.errorColorPressed` | `#ab1f3f` | 未覆盖 | `#B2140C` |
| 信息 | `--semi-color-info` | `#0064FA`（blue-5） | `common.infoColor` | `#2080f0` | 未覆盖 | `#0064FA` 或跟随主色 |
| 链接 | `--semi-color-link` | `#0064FA`（blue-5） | —（`Typography.a` 或全局 CSS） | — | — | 跟随主色 |

关键差异：Semi 的功能色交互态**统一向深色方向偏移**（5→6→7）；Naive 默认主题中 primary/success 同向（深），但 info/warning/error 悬浮态**变浅**。对齐 Semi 时统一为「悬浮加深一档、按下加深两档」。

## 2. 文本颜色

| 语义 | Semi token | Semi 默认值 | Naive UI override 键 | Naive 默认值 | 萤火虫当前值 |
|---|---|---|---|---|---|
| 主要文本/图标 | `--semi-color-text-0` | `rgba(28,31,35,1)` | `common.textColorBase` / `textColor1` | `#000` / `rgb(31,34,37)` | `#18181B` |
| 次主要文本 | `--semi-color-text-1` | `rgba(28,31,35,.8)` | `common.textColor2` | `rgb(51,54,57)` | `#3F3F46` |
| 次要文本 | `--semi-color-text-2` | `rgba(28,31,35,.62)` | `common.textColor3` | `rgb(118,124,130)` | `#71717A` |
| 最次要/占位 | `--semi-color-text-3` | `rgba(28,31,35,.35)` | `common.placeholderColor`（≈textColor3 区域） | 合成灰 | `var(--lg-subtle)` `#A1A1AA` |
| 禁用文本 | `--semi-color-disabled-text` | `rgba(28,31,35,.35)` | `common.textColorDisabled` | 合成灰（α.24） | — |

关键差异：Semi 用「同一墨色 + 不透明度阶梯」表达文本层级（0/1/2/3 同源），Naive 用「预设实色阶梯」。对齐 Semi 的做法是把 `textColor1/2/3` 设为同色相不同透明度（如 `rgba(24,24,27,1/.8/.6/.38)`），Naive 接受 rgba 值。

## 3. 背景与填充

| 语义 | Semi token | Semi 默认值 | Naive UI override 键 | Naive 默认值 | 萤火虫当前值 |
|---|---|---|---|---|---|
| 底层页面背景 | `--semi-color-bg-0` | `#FFFFFF` | `common.bodyColor` | `#fff` | `#FAFAFA` |
| 提升层背景（卡片等） | `--semi-color-bg-1` | `#FFFFFF` | `common.cardColor` | `#fff` | `#FFFFFF` |
| 中间层（模态） | `--semi-color-bg-2` | `#FFFFFF` | `common.modalColor` | `#fff` | `#FFFFFF` |
| 通知/Toast 层 | `--semi-color-bg-3` | `#FFFFFF` | `common.popoverColor` | `#fff` | `#FFFFFF` |
| 填充-默认 | `--semi-color-fill-0` | `rgba(46,50,56,.05)` | `common.actionColor` / `buttonColor2` | `rgb(250,250,252)` / `rgba(46,51,56,.05)` | `#F4F4F5`（hoverColor） |
| 填充-悬浮 | `--semi-color-fill-1` | `rgba(46,51,56,.09)` | `common.hoverColor` / `buttonColor2Hover` | `rgb(243,243,245)` / `.09` | `#F4F4F5` |
| 填充-按下 | `--semi-color-fill-2` | `rgba(46,51,56,.13)` | `common.pressedColor` / `buttonColor2Pressed` | `rgb(237,237,239)` / `.13` | — |
| 表头底 | —（组件级 token） | — | `common.tableHeaderColor` | `rgb(250,250,252)` | `#FAFAFA` |
| 蒙层 | `--semi-color-overlay-bg` | `rgba(22,22,26,.6)` | —（Modal 组件内 `color` 遮罩） | — | — |

注：Semi 的 fill 三级与 Naive 的 `buttonColor2*` 三级取值几乎一致（同源 rgba 阶梯），映射最直接。

## 4. 边框与分割线

| 语义 | Semi token | Semi 默认值 | Naive UI override 键 | Naive 默认值 | 萤火虫当前值 |
|---|---|---|---|---|---|
| 默认描边 | `--semi-color-border` | `rgba(28,31,35,.08)` | `common.borderColor` | `rgb(224,224,230)` | `#E4E4E7` |
| 分割线 | —（组件级） | — | `common.dividerColor` | `rgb(239,239,245)` | `#F1F1F3` |
| 焦点描边 | `--semi-color-focus-border` | `#0064FA`（blue-5） | —（各组件 `borderFocus` + `boxShadowFocus`） | 跟随主色 | `#A1A1AA`（中性焦环） |
| 禁用描边/底 | `--semi-color-disabled-border/bg` | `#E6E8EA`（grey-1） | `common.inputColorDisabled` 等 | `rgb(250,250,252)` | — |
| 描边宽度 | `$border-thickness-control` | `1px` | —（Naive 固定 1px） | 1px | 1px |

## 5. 圆角

| 语义 | Semi token | Semi 默认值 | Naive UI override 键 | Naive 默认值 | 萤火虫当前值 |
|---|---|---|---|---|---|
| 超小（checkbox 内圆角） | `--semi-border-radius-extra-small` | `3px` | `common.borderRadiusSmall` | `2px` | `8px` |
| 小（button/tag/tabs 等大多数） | `--semi-border-radius-small` | `3px` | `common.borderRadius` | `3px` | `10px` |
| 中（dropdown/菜单类） | `--semi-border-radius-medium` | `6px` | —（Naive 组件级，如 Popover 用 borderRadius） | — | `9px`（Button/Input） |
| 大（modal） | `--semi-border-radius-large` | `12px` | `Modal.borderRadius` | 组件默认 | `16px` |
| 胶囊 | `--semi-border-radius-full` | `9999px` | —（手写） | — | `999px`（chip） |
| 圆形 | `--semi-border-radius-circle` | `50%` | — | — | `50%` |

关键差异：**Semi 默认圆角远小于萤火虫当前值**（3/6/12 vs 8~16）。若严格对齐 Semi 观感，需将 `common.borderRadius` 降至 `6px`、`Card` 降至 `8~12px`；若保留现有大圆角则属于偏离 Semi 规范的品牌化选择，建议至少统一回 8/10/14 三档。

## 6. 阴影

| 语义 | Semi token | Semi 默认值 | Naive UI override 键 | Naive 默认值 |
|---|---|---|---|---|
| 模拟描边 | `--semi-color-shadow` | `rgba(0,0,0,.04)` | — | — |
| 提升层（toast/modal/popover） | `--semi-shadow-elevated` | `0 0 1px rgba(0,0,0,.3), 0 4px 14px rgba(0,0,0,.1)` | `common.boxShadow2` | `0 3px 6px -4px .12, 0 6px 16px 0 .08, 0 9px 28px 8px .05` |
| 低层级 | — | — | `common.boxShadow1` | `0 1px 2px -2px .08, 0 3px 6px 0 .06, 0 5px 12px 4px .04` |
| 高层级 | — | — | `common.boxShadow3` | `0 6px 16px -9px .08, 0 9px 28px 0 .05, 0 12px 48px 16px .03` |

关键差异：Semi 浅色模式阴影收敛（1 个提升阴影 + 1px 模拟描边），Naive 是三段式弥散阴影。萤火虫当前用自绘 `--lg-shadow`（极轻），更接近 Semi 气质。对齐建议：`boxShadow2` 直接替换为 `0 0 1px rgba(0,0,0,.08), 0 4px 14px rgba(0,0,0,.08)`（柔化 Semi 原值的黑色描边项）。

## 7. 字体排版

| 语义 | Semi token | Semi 默认值 | Naive UI override 键 | Naive 默认值 | 萤火虫当前值 |
|---|---|---|---|---|---|
| 字族 | `--semi-font-family`（全局） | `Inter, -apple-system, PingFang SC, Microsoft YaHei, Segoe UI, ...` | `common.fontFamily` | `v-sans, system-ui, ...` | `Inter, Segoe UI, Microsoft YaHei UI, ...`（高度一致） |
| 小字号 | `$font-size-small` | `12px` | `common.fontSizeMini/Tiny` | `12px` | hint 12px |
| 常规字号 | `$font-size-regular` | `14px` | `common.fontSize*` | `14px` | 13~14px |
| 标题6 | `$font-size-header-6` | `16px` | `common.fontSizeHuge` | `16px` | Card 标题 15px |
| 标题5 | `$font-size-header-5` | `18px` | —（NText/NH* 组件级） | — | — |
| 标题4 | `$font-size-header-4` | `20px` | — | — | 页面标题 20px |
| 标题3 | `$font-size-header-3` | `24px` | — | — | 大数字 24px |
| 标题2 | `$font-size-header-2` | `28px` | — | — | — |
| 标题1 | `$font-size-header-1` | `32px` | — | — | — |
| 字重-轻 | `$font-weight-light` | `200` | — | — | — |
| 字重-常规 | `$font-weight-regular` | `400` | `common.fontWeight` | `400` | 400 |
| 字重-加粗 | `$font-weight-bold` | `600` | `common.fontWeightStrong` | `500` | 600 |
| 行高 | —（组件级） | 约 1.43（20/14） | `common.lineHeight` | `1.6` | 1.6~1.65 |

关键差异：① Semi 强字重是 600，Naive 默认 500——萤火虫已按 600 使用，与 Semi 一致；② Semi 行高更紧凑（14px 字配 20px 行 ≈1.43），Naive 全局 1.6 偏松，紧凑信息密集页可将 `lineHeight` 降至 1.5。

## 8. 控件高度与图标

| 语义 | Semi token | Semi 默认值 | Naive UI override 键 | Naive 默认值 |
|---|---|---|---|---|
| 控件高-小 | `$height-control-small` | `24px` | `common.heightSmall` | `28px` |
| 控件高度-默认 | `$height-control-default` | `32px` | `common.heightMedium` | `34px` |
| 控件高度-大 | `$height-control-large` | `40px` | `common.heightLarge` | `40px` |
| 图标-超小 | `$width-icon-extra-small` | `8px` | — | — |
| 图标-小 | `$width-icon-small` | `12px` | — | — |
| 图标-中 | `$width-icon-medium` | `16px` | — | — |
| 图标-大 | `$width-icon-large` | `20px` | — | — |
| 图标-超大 | `$width-icon-extra-large` | `24px` | — | — |

关键差异：Semi 控件整体更矮（24/32/40 vs 28/34/40）。若对齐，`heightSmall` 设 `28px→24px` 需评估表单密度；折中方案是只把 medium 从 34 降到 32。

## 9. 间距

| Semi token | 值 | Naive UI 对应 | 说明 |
|---|---|---|---|
| `$spacing-none` | 0 | — | Naive 无全局间距 token，间距在组件级（NSpace size、Card padding 等） |
| `$spacing-super-tight` | 2px | — | |
| `$spacing-extra-tight` | 4px | — | |
| `$spacing-tight` | 8px | NSpace `size="small"` 区域 | |
| `$spacing-base-tight` | 12px | — | |
| `$spacing-base` | 16px | NSpace 默认 `size="medium"` ≈ 12~16 | |
| `$spacing-base-loose` | 20px | — | |
| `$spacing-loose` | 24px | NSpace `size="large"` | |
| `$spacing-extra-loose` | `32px` | — | |
| `$spacing-super-loose` | 40px | — | |

萤火虫现状：卡片内边距 `22px 24px 24px`、栅格间距 20px、页面 padding `28px 32px`，整体落在 Semi 的 base-loose/loose 区间，密度观感接近，无需大改。

## 10. 层级 z-index

| 组件 | Semi | Naive UI |
|---|---|---|
| Portal | 1 | — |
| Affix / BackTop / Badge | 10 | 组件内固定值 |
| Table 固定列 | 101 | — |
| Modal（含遮罩） | 1000 | 2000 起（zindexManager 自增） |
| Toast / Notification | 1010 | 同上体系 |
| Popover | 1030 | 同上 |
| Dropdown | 1050 | 同上 |
| Tooltip | 1060 | 同上 |

关键差异：Naive 用运行时 zindexManager 自增分配（避免冲突），Semi 用静态档位。二者不冲突，无需映射，仅需知道 Semi 弹层基线 1000、Naive 基线 2000，混排第三方浮层时注意。

## 11. 动效

| 语义 | Semi token | Semi 启用值 | Naive UI override 键 | Naive 默认值 |
|---|---|---|---|---|
| 时长-最快 | `--semi-transition_duration-fastest` | `50ms` | — | — |
| 时长-较快 | `--semi-transition_duration-faster` | `100ms` | — | — |
| 时长-快 | `--semi-transition_duration-fast` | `200ms` | — | — |
| 时长-常规 | `--semi-transition_duration-normal` | `500ms` | — | — |
| 缓动 | `--semi-transition_function-ease*` | `ease / ease-in / ease-out / ease-in-out` | `common.cubicBezierEaseInOut` | `cubic-bezier(.4,0,.2,1)`（Material） |
| 缓出 | 同上 | ease-out | `common.cubicBezierEaseOut` | `cubic-bezier(0,0,.2,1)` |
| 缓入 | 同上 | ease-in | `common.cubicBezierEaseIn` | `cubic-bezier(.4,0,1,1)` |

注：Semi 源码中 duration 档位在「has animation」构建开启（fast 200ms 为主交互时长）。萤火虫当前过渡 `0.14s~0.18s ease`，落在 Semi 的 faster~fast 区间，无需调整。

## 12. 萤火虫组件级落地清单

基于 `desktop/src/App.vue` 的 `themeOverrides`，按 Semi 语言校准的最小改动集：

| 组件 | 改动 | 目标值 |
|---|---|---|
| common | `successColor/Hover/Pressed` | `#3BB346 / #30953B / #25772F` |
| common | `warningColor/Hover/Pressed` | `#FC8800 / #D26700 / #A84A00` |
| common | `errorColor/Hover/Pressed` | `#F93920 / #D52515 / #B2140C` |
| common | `infoColor` 系列 | `#0064FA` 或跟随主色 `#4F46E5` |
| common | `textColor2/3` 改透明度阶梯 | `rgba(24,24,27,.8)` / `rgba(24,24,27,.6)` |
| common | `borderRadius` / `borderRadiusSmall` | `6px` / `4px`（严格 Semi）或维持现状（品牌化） |
| common | `boxShadow2` | `0 0 1px rgba(0,0,0,.08), 0 4px 14px rgba(0,0,0,.08)` |
| Card | `borderRadius` | `14px → 12px`（对齐 Semi large） |
| Modal | `borderRadius` | `16px → 12px`（对齐 Semi large） |
| Button/Input | `borderRadiusMedium` | `9px → 6px`（严格 Semi） |

圆角与行高属于「严格对齐 Semi」与「保留萤火虫品牌感」之间的取舍项，建议优先落功能色、文本阶梯、阴影这三类观感收益最大、风险最低的改动。

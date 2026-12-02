export type ThemePreference = 'light' | 'dark'

// 萤火虫（Lumin）主题：亮色为默认，暗色为深蓝夜空（可在系统/设置中切换）。
// applyTheme 保持兼容旧调用；如需暗色，在 body 上设置 theme-mode="dark"。
export function applyTheme(preference: ThemePreference = 'light'): void {
  const mode: 'light' | 'dark' = preference === 'dark' ? 'dark' : 'light'
  document.body.setAttribute('theme-mode', mode)
  document.documentElement.dataset.theme = mode
  document.documentElement.style.colorScheme = mode
}

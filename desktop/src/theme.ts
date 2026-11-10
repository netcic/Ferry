export type ThemePreference = 'system' | 'light' | 'dark'

// 沿用原版 Web 门户的 localStorage key，老用户的主题偏好可直接继承。
const STORAGE_KEY = 'lg-theme'

export function getThemePreference(): ThemePreference {
  try {
    const stored = window.localStorage.getItem(STORAGE_KEY)
    if (stored === 'light' || stored === 'dark' || stored === 'system') return stored
  } catch {
    // 隐私模式下 localStorage 不可用，按系统主题处理。
  }
  return 'system'
}

export function resolveTheme(preference: ThemePreference): 'light' | 'dark' {
  if (preference === 'light' || preference === 'dark') return preference
  return window.matchMedia?.('(prefers-color-scheme: dark)').matches ? 'dark' : 'light'
}

export function applyTheme(preference: ThemePreference): void {
  const resolved = resolveTheme(preference)
  // Semi Design 用 body[theme-mode] 切换暗色；dataset.theme 兼容原门户样式。
  document.body.setAttribute('theme-mode', resolved)
  document.documentElement.dataset.theme = resolved
  document.documentElement.style.colorScheme = resolved
  try {
    if (preference === 'system') window.localStorage.removeItem(STORAGE_KEY)
    else window.localStorage.setItem(STORAGE_KEY, preference)
  } catch {
    // 忽略存储失败。
  }
}

export function toggleTheme(): ThemePreference {
  const next: ThemePreference = resolveTheme(getThemePreference()) === 'dark' ? 'light' : 'dark'
  applyTheme(next)
  return next
}

export function watchSystemTheme(): () => void {
  const media = window.matchMedia?.('(prefers-color-scheme: dark)')
  if (!media) return () => undefined
  const handler = () => {
    if (getThemePreference() === 'system') applyTheme('system')
  }
  media.addEventListener('change', handler)
  return () => media.removeEventListener('change', handler)
}

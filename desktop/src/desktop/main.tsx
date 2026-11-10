import React from 'react'
import { createRoot } from 'react-dom/client'
import DesktopConsole from './DesktopConsole'
import { api } from '../lib/api'
import { applyTheme, watchSystemTheme } from '../theme'
import '../styles.css'

// 桌面端由 Tauri 加载；先渲染，再按设置里的主题偏好覆盖。
applyTheme('system')
watchSystemTheme()

createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <DesktopConsole />
  </React.StrictMode>
)

void api
  .settingsGet()
  .then((settings) => applyTheme(settings.theme || 'system'))
  .catch(() => undefined)

import React from 'react'
import { createRoot } from 'react-dom/client'
import DesktopConsole from './DesktopConsole'
import { applyTheme } from '../theme'
import '../styles.css'
import '../lumin-theme.css'

// 桌面端由 Tauri 加载；萤火虫（Lumin）暖黄体系，默认浅色。
applyTheme()

createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <DesktopConsole />
  </React.StrictMode>
)


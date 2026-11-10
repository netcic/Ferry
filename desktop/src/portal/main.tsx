import React from 'react'
import { createRoot } from 'react-dom/client'
import WebPortal from './WebPortal'
import { applyTheme, getThemePreference, watchSystemTheme } from '../theme'
import '../styles.css'

// Web 门户由 Rust 文件服务的 /index.html 提供，静态资源固定为 /app.css 与 /app.js。
applyTheme(getThemePreference())
watchSystemTheme()

createRoot(document.getElementById('root') as HTMLElement).render(
  <React.StrictMode>
    <WebPortal />
  </React.StrictMode>
)

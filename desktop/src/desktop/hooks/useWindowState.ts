import { useCallback, useEffect, useRef, useState } from 'react'
import { api } from '../../lib/api'

/**
 * 同步主窗口的最大化状态，并提供无边框窗口的常用操作。
 *
 * 最大化、还原、贴边等系统操作都会让 WebView 尺寸变化并触发 resize，
 * 因此用 resize 作为“窗口状态可能已变化”的信号，再向 Tauri 查询真实状态；
 * 按钮或双击切换后直接用命令返回值纠正图标，避免异步延迟造成闪烁。
 */
export function useWindowState() {
  const [maximized, setMaximized] = useState(false)
  const timer = useRef(0)

  const sync = useCallback(async () => {
    try {
      setMaximized(await api.windowIsMaximized())
    } catch {
      // 命令不可用（浏览器预览）时保持当前状态。
    }
  }, [])

  useEffect(() => {
    void sync()
    const onResize = () => {
      window.clearTimeout(timer.current)
      // 稍等系统完成窗口尺寸变更再查询，避免读到过渡中的状态。
      timer.current = window.setTimeout(() => void sync(), 60)
    }
    window.addEventListener('resize', onResize)
    return () => {
      window.clearTimeout(timer.current)
      window.removeEventListener('resize', onResize)
    }
  }, [sync])

  const toggleMaximize = useCallback(async () => {
    try {
      setMaximized(await api.windowToggleMaximize())
    } catch {
      return
    }
    void sync()
  }, [sync])

  return {
    maximized,
    sync,
    toggleMaximize,
    minimize: () => void api.windowMinimize(),
    hide: () => void api.windowHide(),
    startDragging: () => void api.windowStartDragging()
  }
}

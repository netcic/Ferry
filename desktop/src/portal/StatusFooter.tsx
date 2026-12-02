import { formatBytes } from '../lib/api'
import type { SystemInfo } from '../lib/types'

interface Props {
  url: string
  areaLabel: string
  path: string
  entries: number
  info: SystemInfo | null
}

export default function StatusFooter({ url, areaLabel, path, entries, info }: Props) {
  return (
    <footer className="portal-status">
      <span className="portal-status-item portal-status-url" title={url}>{url}</span>
      <span className="portal-status-item">当前目录：<strong>{areaLabel}{path ? ` /${path}` : ''}</strong></span>
      <span className="portal-status-item">条目数：<strong>{entries}</strong></span>
      <span className="portal-status-item">匿名上传：<strong>{info?.anonymousUpload ? '允许' : '关闭'}</strong></span>
      <span className="portal-status-item portal-status-capacity">
        <span>已用 <strong>{formatBytes(info?.usedBytes ?? 0)}</strong></span>
        <span>剩余 <strong>{formatBytes(info?.freeBytes ?? 0)}</strong></span>
      </span>
    </footer>
  )
}

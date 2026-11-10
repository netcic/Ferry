export type ThemeMode = 'system' | 'light' | 'dark'
export type DataMode = 'tauri' | 'http' | 'mock'

export interface ServiceStatus {
  running: boolean
  port: number
  url: string
  webdavUrl: string
  webdavEnabled: boolean
  lanUrls: string[]
  version: string
  serverError: string | null
  smbRunning: boolean
  smbPort: number
  smbShare: string
  smbEnabled: boolean
  smbError: string | null
}

export interface StorageStats {
  usedBytes: number
  freeBytes: number
  storageRoot: string
  publicRoot: string
  shareRoot: string
}

export interface Settings {
  siteName: string
  port: number
  bindAddress: string
  lanAddress: string
  storageRoot: string
  publicFolder: string
  defaultUploadFolder: string
  anonymousUpload: boolean
  anonymousUploadRatePerMinute: number
  maxUploadBytes: number
  storageQuotaBytes: number
  trashRetentionDays: number
  sessionTimeoutMinutes: number
  webdavEnabled: boolean
  smbEnabled: boolean
  smbPort: number
  smbShareName: string
  theme: ThemeMode
  startWithWindows: boolean
  minimizeToTray: boolean
}

export type FileKind = 'file' | 'folder'

export interface FileEntry {
  name: string
  path: string
  parent: string
  kind: FileKind
  size: number
  modified: string
  mime?: string
}

export interface TrashItem {
  id: string
  name: string
  path: string
  size: number
  deletedAt: string
}

export interface AuditItem {
  id: string
  time: string
  action: string
  path: string
  actor: string
  result: string
}

/** 可选的管理网卡（网卡名称 + 局域网 IPv4 地址）。 */
export interface NetworkInterface {
  name: string
  address: string
}

export interface AuthMe {
  authenticated: boolean
  needSetup: boolean
  csrf?: string
}

export interface SystemInfo {
  siteName: string
  version: string
  anonymousUpload: boolean
  usedBytes: number
  freeBytes: number
  startedAt: string
}

export interface UploadTask {
  id: string
  name: string
  size: number
  percent: number
  status: 'uploading' | 'done' | 'failed'
}

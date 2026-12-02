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
  /** 共享目录（存储根）使用容量 */
  usedBytes: number
  /** 磁盘可用容量 */
  freeBytes: number
  /** 磁盘总容量 */
  totalBytes: number
  /** 磁盘实际使用容量 */
  diskUsedBytes: number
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
  allowRegistration: boolean
  privateFolder: string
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
  /** 删除者：'admin' 或用户名（旧数据回填 admin）。 */
  owner: string
  /** 来源区域：'public' | 'private'。 */
  area?: string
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
  /** 会话主体：'admin' 或用户名。 */
  principal?: string
  role?: 'admin' | 'user'
  /** 与 principal 相同，语义化字段。 */
  username?: string
  /** 服务端是否开放自助注册（开关每请求热读）。 */
  allowRegistration?: boolean
}

/** 用户管理列表条目（/api/users 返回，camelCase）。 */
export interface UserSummary {
  username: string
  enabled: boolean
  createdAt: string
  updatedAt: string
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

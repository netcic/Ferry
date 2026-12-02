import { mock } from './mock'
import type {
  AuditItem,
  AuthMe,
  DataMode,
  FileEntry,
  NetworkInterface,
  ServiceStatus,
  Settings,
  StorageStats,
  SystemInfo,
  TrashItem,
  UserSummary
} from './types'

export const isTauri = (): boolean =>
  typeof window !== 'undefined' &&
  ('__TAURI_INTERNALS__' in window || '__TAURI__' in window)

let mode: DataMode = isTauri() ? 'tauri' : 'http'
export const getDataMode = (): DataMode => mode

/** 文件接口区域参数：public 匿名可读；private 需登录（管理员浏览他人区时带 user）。 */
export interface FileArea {
  area: 'public' | 'private'
  /** 仅管理员浏览他人私有区时传。 */
  user?: string | null
}

// 原后端 /api/auth/me 与 /api/auth/login 返回 csrf，所有写操作需带 X-LG-CSRF。
let csrfToken: string | null = null

const delay = (ms: number) => new Promise<void>((resolve) => window.setTimeout(resolve, ms))

export function formatBytes(value: number): string {
  const bytes = Number(value) || 0
  if (bytes <= 0) return '0 B'
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let index = 0
  let size = bytes
  while (size >= 1024 && index < units.length - 1) {
    size /= 1024
    index += 1
  }
  return `${size.toFixed(size >= 100 || index === 0 ? 0 : 1)} ${units[index]}`
}

/** 统一时间显示：本地时区，精确到秒，日期与时间用空格分隔。 */
export function formatTime(value: unknown): string {
  const raw = String(value ?? '').trim()
  if (!raw) return '—'
  const parsed = new Date(raw)
  if (Number.isNaN(parsed.getTime())) return raw
  const pad = (part: number) => String(part).padStart(2, '0')
  return `${parsed.getFullYear()}-${pad(parsed.getMonth() + 1)}-${pad(parsed.getDate())} ${pad(parsed.getHours())}:${pad(parsed.getMinutes())}:${pad(parsed.getSeconds())}`
}

/** 桌面端命令：Tauri 优先，浏览器预览降级到内存演示数据。 */
async function desktop<T>(
  command: string,
  args: Record<string, unknown> | undefined,
  fallback: () => T | Promise<T>
): Promise<T> {
  if (isTauri()) {
    try {
      const { invoke } = await import('@tauri-apps/api/core')
      return await invoke<T>(command, args)
    } catch {
      // 命令不可用时继续降级，保证界面仍然可操作
    }
  }
  mode = 'mock'
  return fallback()
}

/** 门户接口：优先请求同源 /api/*，无后端时降级到内存演示数据。 */
async function portalJson<T>(
  path: string,
  init: RequestInit | undefined,
  fallback: () => T | Promise<T>
): Promise<T> {
  try {
    const response = await fetch(path, { credentials: 'same-origin', ...init })
    const contentType = response.headers.get('content-type') || ''
    if (!response.ok || !contentType.includes('application/json')) {
      throw new Error('portal api unavailable')
    }
    mode = 'http'
    return (await response.json()) as T
  } catch {
    mode = 'mock'
    return fallback()
  }
}

/** 写接口统一返回：ok 之外尽量透出服务端错误文案（json_error 的 error 字段）。 */
export interface ApiResult {
  ok: boolean
  error?: string
}

/** 无后端/非 JSON 响应时走 mock 兜底；有服务端错误文案时原样返回。 */
class PortalUnavailable extends Error {}

async function portalActionDetailed(
  path: string,
  init: RequestInit,
  fallback: () => boolean | string | Promise<boolean | string>
): Promise<ApiResult> {
  try {
    const headers: Record<string, string> = {
      ...((init.headers as Record<string, string>) || {})
    }
    if (csrfToken) headers['X-LG-CSRF'] = csrfToken
    let response: Response
    try {
      response = await fetch(path, { credentials: 'same-origin', ...init, headers })
    } catch {
      throw new PortalUnavailable()
    }
    const contentType = response.headers.get('content-type') || ''
    const data = contentType.includes('application/json')
      ? ((await response.json().catch(() => null)) as RawRecord | null)
      : null
    if (!response.ok || !contentType.includes('application/json')) {
      const serverMessage = data && typeof data.error === 'string' ? data.error : ''
      if (serverMessage) return { ok: false, error: serverMessage }
      throw new PortalUnavailable()
    }
    if (data && typeof data.csrf === 'string') csrfToken = data.csrf
    mode = 'http'
    return { ok: true }
  } catch (error) {
    mode = 'mock'
    if (error instanceof PortalUnavailable) {
      const result = await fallback()
      if (typeof result === 'string') return { ok: false, error: result }
      return { ok: result }
    }
    return { ok: false }
  }
}

const portalAction = (
  path: string,
  init: RequestInit,
  fallback: () => boolean | Promise<boolean>
): Promise<boolean> => portalActionDetailed(path, init, fallback).then((result) => result.ok)

const jsonPost = (body: unknown): RequestInit => ({
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify(body)
})

type RawRecord = Record<string, unknown>
const asList = (raw: unknown, key: string): RawRecord[] => {
  if (Array.isArray(raw)) return raw as RawRecord[]
  const record = (raw || {}) as RawRecord
  const value = record.entries ?? record.items ?? record.files ?? record[key] ?? []
  return Array.isArray(value) ? (value as RawRecord[]) : []
}

const normalizeFiles = (raw: unknown): FileEntry[] =>
  asList(raw, 'entries').map((entry) => {
    const path = String(entry.path ?? entry.name ?? '')
    const parent = String(
      entry.parent ?? (path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '')
    )
    const isDir =
      Boolean(entry.isDirectory ?? entry.isDir) ||
      entry.kind === 'folder' ||
      entry.type === 'directory'
    return {
      name: String(entry.name ?? path.split('/').pop() ?? ''),
      path,
      parent,
      kind: isDir ? 'folder' : 'file',
      size: Number(entry.size ?? 0),
      modified: String(entry.modified ?? entry.modifiedAt ?? entry.mtime ?? ''),
      mime: entry.mime ? String(entry.mime) : undefined
    }
  })

const normalizeTrash = (raw: unknown): TrashItem[] =>
  asList(raw, 'items').map((item, index) => ({
    id: String(item.id ?? `trash-${index}`),
    name: String(item.name ?? ''),
    path: String(item.path ?? ''),
    size: Number(item.size ?? 0),
    deletedAt: String(item.deletedAt ?? item.deleted_at ?? ''),
    owner: String(item.owner ?? 'admin') || 'admin',
    area: item.area ? String(item.area) : undefined
  }))

/** 后端结果码可能是 fail / locked / invalid / ratelimited，统一成小写码供界面映射。 */
const normalizeAuditResult = (value: unknown): string => {
  const raw = String(value ?? 'success').trim().toLowerCase()
  if (raw === 'fail' || raw === 'failure' || raw === 'failed') return 'failed'
  if (raw === 'rate_limited' || raw === 'rate-limited' || raw === 'rate limit') return 'ratelimited'
  return raw
}

const normalizeAudit = (raw: unknown): AuditItem[] =>
  asList(raw, 'entries').map((item, index) => ({
    id: String(item.id ?? `audit-${index}`),
    time: String(item.time ?? item.timestamp ?? ''),
    action: String(item.action ?? item.event ?? ''),
    path: String(item.path ?? item.target ?? ''),
    actor: String(item.actor || item.ip || 'anonymous'),
    result: normalizeAuditResult(item.result)
  }))


/** 演示模式下生成一个二维码样式的 SVG（不可扫码，仅用于界面预览）。 */
function demoQr(text: string): string {
  const size = 25
  let seed = 2166136261
  for (const char of text) seed = (Math.imul(seed ^ char.charCodeAt(0), 16777619)) >>> 0
  const next = () => {
    seed = (Math.imul(seed, 1103515245) + 12345) >>> 0
    return seed / 0xffffffff
  }
  const inFinder = (x: number, y: number) =>
    (x < 7 && y < 7) || (x >= size - 7 && y < 7) || (x < 7 && y >= size - 7)
  const finderOn = (x: number, y: number) => {
    const lx = x >= size - 7 ? x - (size - 7) : x
    const ly = y >= size - 7 ? y - (size - 7) : y
    return lx === 0 || lx === 6 || ly === 0 || ly === 6 || (lx >= 2 && lx <= 4 && ly >= 2 && ly <= 4)
  }
  let cells = ''
  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const on = inFinder(x, y) ? finderOn(x, y) : next() > 0.55
      if (on) cells += `<rect x="${x}" y="${y}" width="1" height="1"/>`
    }
  }
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" width="160" height="160"><rect width="${size}" height="${size}" fill="#fff"/><g fill="#1c1f23">${cells}</g></svg>`
  return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`
}

/** 私有区写接口 body 字段；公共区返回空对象。 */
const areaBody = (area?: FileArea | null): { area?: string; user?: string } => {
  if (!area || area.area !== 'private') return {}
  return area.user ? { area: 'private', user: area.user } : { area: 'private' }
}

/** 私有区 GET 接口 query 后缀；公共区返回空串。 */
const areaQuery = (area?: FileArea | null): string => {
  if (!area || area.area !== 'private') return ''
  const params = new URLSearchParams({ area: 'private' })
  if (area.user) params.set('user', area.user)
  return `&${params.toString()}`
}

export const api = {
  // ---- 桌面控制台：Tauri 命令 ----
  serviceStatus: () =>
    desktop<ServiceStatus>('service_status', undefined, () => mock.status()),
  serviceStart: () =>
    desktop<ServiceStatus>('service_start', undefined, () => mock.serviceStart()),
  serviceStop: () =>
    desktop<ServiceStatus>('service_stop', undefined, () => mock.serviceStop()),
  serviceRestart: () =>
    desktop<ServiceStatus>('service_restart', undefined, () => mock.serviceRestart()),
  serviceProbe: (port: number) =>
    desktop<boolean>('service_probe', { port }, () => mock.serviceProbe()),
  smbStart: () => desktop<ServiceStatus>('smb_start', undefined, () => mock.smbStart()),
  smbStop: () => desktop<ServiceStatus>('smb_stop', undefined, () => mock.smbStop()),
  settingsGet: () => desktop<Settings>('settings_get', undefined, () => mock.settings()),
  settingsSave: (settings: Settings) =>
    desktop<ServiceStatus>('settings_save', { settings }, () => mock.saveSettings(settings)),
  networkInterfaces: () =>
    desktop<NetworkInterface[]>('network_interfaces', undefined, () => mock.networkInterfaces()),
  storageStats: () => desktop<StorageStats>('storage_stats', undefined, () => mock.stats()),
  qrCode: (url: string) => desktop<string>('qr_code', { url }, () => demoQr(url)),
  openWeb: async () => {
    if (isTauri()) return desktop<void>('open_web', undefined, () => undefined)
    window.open(mock.status().url, '_blank', 'noopener')
  },
  openPath: async (path: string) => {
    if (isTauri()) return desktop<void>('open_path', { path }, () => undefined)
    await navigator.clipboard?.writeText(path).catch(() => undefined)
  },
  pickFolder: async (startDir?: string) =>
    desktop<string | null>('pick_folder', { startDir: startDir ?? null }, () => null),
  windowMinimize: () => desktop<void>('window_minimize', undefined, () => undefined),
  windowHide: () => desktop<void>('window_hide', undefined, () => undefined),
  windowToggleMaximize: () =>
    desktop<boolean>('window_toggle_maximize', undefined, () => true),
  windowIsMaximized: () => desktop<boolean>('window_is_maximized', undefined, () => false),
  windowStartDragging: () =>
    desktop<void>('window_start_dragging', undefined, () => undefined),

  // ---- Web 门户：HTTP 接口 ----
  systemInfo: () =>
    portalJson<SystemInfo>('/api/system/info', undefined, () => mock.systemInfo()),
  authMe: async (): Promise<AuthMe> => {
    const raw = await portalJson<RawRecord>('/api/auth/me', undefined, () =>
      mock.authMe() as unknown as RawRecord
    )
    const me: AuthMe = {
      authenticated: Boolean(raw.authenticated),
      // 原后端返回 configured（是否已设置密码），重写版内部统一用 needSetup。
      needSetup:
        raw.needSetup !== undefined
          ? Boolean(raw.needSetup)
          : !Boolean(raw.configured ?? true),
      csrf: raw.csrf ? String(raw.csrf) : undefined,
      principal: raw.principal !== undefined ? String(raw.principal) : undefined,
      role: raw.role === 'admin' ? 'admin' : raw.role === 'user' ? 'user' : undefined,
      username: raw.username !== undefined ? String(raw.username) : undefined,
      allowRegistration:
        raw.allowRegistration === undefined ? undefined : Boolean(raw.allowRegistration)
    }
    csrfToken = me.authenticated ? me.csrf ?? csrfToken : null
    return me
  },
  // username 传空串 = 管理员密码登录；非空 = 用户名登录。
  authLogin: (username: string, password: string): Promise<ApiResult> =>
    portalActionDetailed('/api/auth/login', jsonPost({ username, password }), () =>
      mock.login(username, password)
    ),
  authSetup: (password: string): Promise<ApiResult> =>
    portalActionDetailed('/api/auth/setup', jsonPost({ password }), () => mock.setup(password)),
  // 注册为匿名接口（与 setup/login 一致，无 CSRF），开关关闭/用户名冲突等由服务端返回错误文案。
  authRegister: (username: string, password: string): Promise<ApiResult> =>
    portalActionDetailed('/api/auth/register', jsonPost({ username, password }), () =>
      mock.register(username, password)
    ),
  authLogout: async () => {
    const ok = await portalAction('/api/auth/logout', jsonPost({}), () => {
      mock.logout()
      return true
    })
    csrfToken = null
    return ok
  },
  listFiles: async (path: string, query = '', area?: FileArea): Promise<FileEntry[]> => {
    // 原后端只接受 path，搜索在前端本地完成（与原版 app.js 行为一致）。
    const url = `/api/files?path=${encodeURIComponent(path)}${areaQuery(area)}`
    const raw = await portalJson<unknown>(url, undefined, () => ({
      entries: mock.listFiles(path, query)
    }))
    const entries = normalizeFiles(raw)
    if (!query) return entries
    const needle = query.toLowerCase()
    return entries.filter((entry) => entry.name.toLowerCase().includes(needle))
  },
  createFolder: (path: string, name: string, area?: FileArea) =>
    portalAction('/api/files/folder', jsonPost({ path, name, ...areaBody(area) }), () => {
      mock.createFolder(path, name)
      return true
    }),
  renameFile: (path: string, name: string, area?: FileArea) =>
    portalAction('/api/files/rename', jsonPost({ path, name, ...areaBody(area) }), () => {
      mock.rename(path, name)
      return true
    }),
  moveFile: (path: string, target: string, area?: FileArea) =>
    portalAction('/api/files/move', jsonPost({ path, target, ...areaBody(area) }), () => {
      mock.move(path, target)
      return true
    }),
  deleteFiles: (paths: string[], area?: FileArea) =>
    portalAction('/api/files/delete', jsonPost({ paths, ...areaBody(area) }), () => {
      mock.remove(paths)
      return true
    }),
  trashList: async (): Promise<TrashItem[]> => {
    const raw = await portalJson<unknown>('/api/trash', undefined, () => ({ items: mock.trash() }))
    return normalizeTrash(raw)
  },
  trashRestore: (id: string) =>
    portalAction('/api/trash/restore', jsonPost({ id }), () => {
      mock.trashRestore(id)
      return true
    }),
  trashPurge: (id: string) =>
    portalAction('/api/trash/purge', jsonPost({ id }), () => {
      mock.trashPurge(id)
      return true
    }),
  trashClear: () =>
    portalAction('/api/trash/clear', jsonPost({}), () => {
      mock.trashClear()
      return true
    }),
  auditList: async (limit = 200): Promise<AuditItem[]> => {
    const raw = await portalJson<unknown>(`/api/audit?limit=${limit}`, undefined, () => ({
      entries: mock.audit(limit)
    }))
    return normalizeAudit(raw)
  },
  // ---- 用户管理（仅管理员） ----
  userList: async (): Promise<UserSummary[]> => {
    const raw = await portalJson<unknown>('/api/users', undefined, () => ({
      users: mock.users()
    }))
    return asList(raw, 'users').map((item, index) => ({
      username: String(item.username ?? `user-${index}`),
      enabled: Boolean(item.enabled ?? true),
      createdAt: String(item.createdAt ?? item.created_at ?? ''),
      updatedAt: String(item.updatedAt ?? item.updated_at ?? '')
    }))
  },
  userCreate: (username: string, password: string): Promise<ApiResult> =>
    portalActionDetailed('/api/users', jsonPost({ username, password }), () =>
      mock.userCreate(username, password)
    ),
  userResetPassword: (username: string, password: string): Promise<ApiResult> =>
    portalActionDetailed('/api/users/reset-password', jsonPost({ username, password }), () =>
      mock.userResetPassword(username, password)
    ),
  userSetEnabled: (username: string, enabled: boolean): Promise<ApiResult> =>
    portalActionDetailed('/api/users/set-enabled', jsonPost({ username, enabled }), () =>
      mock.userSetEnabled(username, enabled)
    ),
  userDelete: (username: string): Promise<ApiResult> =>
    portalActionDetailed('/api/users/delete', jsonPost({ username }), () =>
      mock.userDelete(username)
    ),
  downloadUrl: (path: string, area?: FileArea) =>
    `/api/files/download?path=${encodeURIComponent(path)}${areaQuery(area)}`,
  previewUrl: (path: string, area?: FileArea) =>
    `/api/files/preview?path=${encodeURIComponent(path)}${areaQuery(area)}`,
  zipUrl: (paths: string[], area?: FileArea) => {
    const params = new URLSearchParams()
    // 原后端读取重复的 path 查询参数，而非 paths。
    paths.forEach((path) => params.append('path', path))
    const extra = areaBody(area)
    if (extra.area) {
      params.set('area', extra.area)
      if (extra.user) params.set('user', extra.user)
    }
    return `/api/files/zip?${params.toString()}`
  },
  uploadFile: async (
    file: File,
    targetPath: string,
    onProgress: (percent: number) => void,
    area?: FileArea
  ): Promise<void> => {
    // 始终先尝试真实接口；无后端（预览环境）时自动降级为模拟上传。
    try {
      await new Promise<void>((resolve, reject) => {
        const xhr = new XMLHttpRequest()
        const form = new FormData()
        form.append('path', targetPath)
        const extra = areaBody(area)
        if (extra.area) {
          form.append('area', extra.area)
          if (extra.user) form.append('user', extra.user)
        }
        form.append('file', file, file.name)
        xhr.open('POST', '/api/files/upload')
        if (csrfToken) xhr.setRequestHeader('X-LG-CSRF', csrfToken)
        xhr.upload.onprogress = (event) => {
          if (event.lengthComputable) {
            onProgress(Math.round((event.loaded / event.total) * 100))
          }
        }
        xhr.onload = () => {
          const contentType = xhr.getResponseHeader('content-type') || ''
          if (xhr.status >= 200 && xhr.status < 300 && contentType.includes('application/json')) {
            resolve()
          } else {
            reject(new Error('upload api unavailable'))
          }
        }
        xhr.onerror = () => reject(new Error('network error'))
        xhr.send(form)
      })
      mode = 'http'
      onProgress(100)
      return
    } catch {
      mode = 'mock'
    }
    for (let percent = 0; percent <= 100; percent += 10) {
      await delay(70)
      onProgress(percent)
    }
    mock.addUpload(targetPath, file.name, file.size)
  }
}

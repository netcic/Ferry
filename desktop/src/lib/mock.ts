import type {
  AuditItem,
  AuthMe,
  FileEntry,
  ServiceStatus,
  Settings,
  StorageStats,
  SystemInfo,
  TrashItem,
  UserSummary
} from './types'

const base = new Date('2026-11-10T09:20:00')
const stamp = (hoursAgo: number) =>
  new Date(base.getTime() - hoursAgo * 3600_000).toISOString().replace('T', ' ').slice(0, 19)

export const defaultSettings: Settings = {
  siteName: '萤火虫 Lumin',
  port: 8109,
  bindAddress: '0.0.0.0',
  lanAddress: '',
  storageRoot: 'C:\\Users\\DELL\\Lumin\\Storage',
  publicFolder: '共享',
  defaultUploadFolder: '共享/上传',
  anonymousUpload: true,
  anonymousUploadRatePerMinute: 60,
  maxUploadBytes: 10 * 1024 * 1024 * 1024,
  storageQuotaBytes: 0,
  trashRetentionDays: 30,
  sessionTimeoutMinutes: 480,
  webdavEnabled: true,
  smbEnabled: true,
  smbPort: 445,
  smbShareName: 'Lumin',
  allowRegistration: false,
  privateFolder: '私有',
  theme: 'system',
  startWithWindows: false,
  minimizeToTray: true
}

/** 演示用户记录：仅存在于前端离线兜底数据，密码非真实凭据。 */
interface MockUser {
  username: string
  password: string
  enabled: boolean
  createdAt: string
  updatedAt: string
}

interface MockStore {
  status: ServiceStatus
  stats: StorageStats
  settings: Settings
  auth: AuthMe
  files: FileEntry[]
  trash: TrashItem[]
  audit: AuditItem[]
  users: MockUser[]
}

const store: MockStore = {
  status: {
    running: true,
    port: 8109,
    url: 'http://127.0.0.1:8109',
    webdavUrl: 'http://127.0.0.1:8109/dav',
    webdavEnabled: true,
    lanUrls: ['http://192.168.1.24:8109', 'http://10.0.0.12:8109'],
    version: '0.2.9',
    serverError: null,
    smbRunning: false,
    smbPort: 445,
    smbShare: 'Lumin',
    smbEnabled: true,
    smbError: '445 端口需要管理员权限，SMB 共享未启动'
  },
  stats: {
    usedBytes: 18.4 * 1024 * 1024 * 1024,
    freeBytes: 236.7 * 1024 * 1024 * 1024,
    totalBytes: 255.1 * 1024 * 1024 * 1024,
    diskUsedBytes: 18.4 * 1024 * 1024 * 1024,
    storageRoot: 'C:\\Users\\DELL\\Lumin\\Storage',
    publicRoot: 'C:\\Users\\DELL\\Lumin\\Storage\\共享',
    shareRoot: 'C:\\Users\\DELL\\Lumin\\Storage\\共享'
  },
  settings: { ...defaultSettings },
  // 离线演示模式视为管理员视角（与真实后端 /api/auth/me 已登录管理员一致）。
  auth: {
    authenticated: false,
    needSetup: false,
    principal: 'admin',
    role: 'admin',
    username: 'admin'
  },
  files: [
    { name: '共享', path: '共享', parent: '', kind: 'folder', size: 0, modified: stamp(2) },
    { name: '使用说明.txt', path: '使用说明.txt', parent: '', kind: 'file', size: 2048, modified: stamp(6), mime: 'text/plain' },
    { name: '萤火虫架构图.png', path: '萤火虫架构图.png', parent: '', kind: 'file', size: 1_482_000, modified: stamp(28), mime: 'image/png' },
    { name: '上传', path: '共享/上传', parent: '共享', kind: 'folder', size: 0, modified: stamp(3) },
    { name: '项目计划.pdf', path: '共享/项目计划.pdf', parent: '共享', kind: 'file', size: 3_920_000, modified: stamp(20), mime: 'application/pdf' },
    { name: '会议纪要-11月.md', path: '共享/会议纪要-11月.md', parent: '共享', kind: 'file', size: 12_800, modified: stamp(4), mime: 'text/markdown' },
    { name: '演示视频.mp4', path: '共享/演示视频.mp4', parent: '共享', kind: 'file', size: 286_000_000, modified: stamp(52), mime: 'video/mp4' },
    { name: 'logo.svg', path: '共享/上传/logo.svg', parent: '共享/上传', kind: 'file', size: 8_192, modified: stamp(1), mime: 'image/svg+xml' }
  ],
  trash: [
    { id: 't1', name: '旧版本备份.zip', path: '共享/旧版本备份.zip', size: 42_000_000, deletedAt: stamp(26), owner: 'admin', area: 'public' },
    { id: 't2', name: '旅行照片', path: 'alice/旅行照片', size: 320_000, deletedAt: stamp(50), owner: 'alice', area: 'private' }
  ],
  audit: [
    { id: 'a1', time: stamp(0.2), action: 'file.upload', path: '共享/上传/logo.svg', actor: 'anonymous@192.168.1.31', result: 'success' },
    { id: 'a2', time: stamp(1.1), action: 'auth.login', path: '/', actor: 'admin@127.0.0.1', result: 'success' },
    { id: 'a3', time: stamp(3.4), action: 'file.download', path: '共享/项目计划.pdf', actor: 'anonymous@192.168.1.42', result: 'success' },
    { id: 'a4', time: stamp(8), action: 'file.delete', path: '共享/旧版本备份.zip', actor: 'admin@127.0.0.1', result: 'success' },
    { id: 'a5', time: stamp(23), action: 'auth.login', path: '/', actor: 'unknown@192.168.1.77', result: 'failed' }
  ],
  users: [
    { username: 'alice', password: 'lumin12345', enabled: true, createdAt: stamp(72), updatedAt: stamp(72) },
    { username: 'bob', password: 'lumin12345', enabled: false, createdAt: stamp(96), updatedAt: stamp(30) }
  ]
}

const clone = <T>(value: T): T => JSON.parse(JSON.stringify(value)) as T

const mockInterfaces = [
  { name: '以太网', address: '192.168.1.24' },
  { name: 'WLAN', address: '10.0.0.12' }
]

export const mock = {
  status: () => clone(store.status),
  stats: () => clone(store.stats),
  settings: () => clone(store.settings),
  networkInterfaces: () => clone(mockInterfaces),
  systemInfo: (): SystemInfo => ({
    siteName: store.settings.siteName,
    version: store.status.version,
    anonymousUpload: store.settings.anonymousUpload,
    usedBytes: store.stats.usedBytes,
    freeBytes: store.stats.freeBytes,
    startedAt: stamp(12)
  }),
  authMe: () => clone(store.auth),

  serviceStart: () => {
    store.status.running = true
    store.status.serverError = null
    return clone(store.status)
  },
  serviceStop: () => {
    store.status.running = false
    return clone(store.status)
  },
  serviceRestart: () => {
    store.status.running = true
    store.status.serverError = null
    return clone(store.status)
  },
  serviceProbe: () => store.status.running,
  smbStart: () => {
    store.status.smbRunning = true
    store.status.smbError = null
    return clone(store.status)
  },
  smbStop: () => {
    store.status.smbRunning = false
    return clone(store.status)
  },
  saveSettings: (settings: Settings) => {
    store.settings = clone(settings)
    store.status.port = settings.port
    store.status.url = `http://127.0.0.1:${settings.port}`
    store.status.webdavEnabled = settings.webdavEnabled
    store.status.webdavUrl = `http://127.0.0.1:${settings.port}/dav`
    store.status.smbEnabled = settings.smbEnabled
    store.status.smbPort = settings.smbPort
    store.status.smbShare = settings.smbShareName
    store.status.lanUrls = store.status.lanUrls
      .map((url) => url.replace(/:\d+$/, `:${settings.port}`))
      .sort((left, right) => {
        const preferred = settings.lanAddress.trim()
        if (!preferred) return 0
        const leftHit = left.includes(`//${preferred}:`)
        const rightHit = right.includes(`//${preferred}:`)
        if (leftHit === rightHit) return 0
        return leftHit ? -1 : 1
      })
    return clone(store.status)
  },
  login: (username: string, password: string): boolean | string => {
    if (!password) return '密码不能为空'
    const name = username.trim()
    if (name) {
      const user = store.users.find((item) => item.username.toLowerCase() === name.toLowerCase())
      if (!user || user.password !== password) return '用户名或密码不正确'
      if (!user.enabled) return '账号已停用'
      store.auth = {
        ...store.auth,
        authenticated: true,
        principal: user.username,
        role: 'user',
        username: user.username
      }
    } else {
      store.auth = {
        ...store.auth,
        authenticated: true,
        principal: 'admin',
        role: 'admin',
        username: 'admin'
      }
    }
    store.audit.unshift({
      id: `a${Date.now()}`,
      time: stamp(0),
      action: 'auth.login',
      path: '/',
      actor: `${store.auth.principal}@127.0.0.1`,
      result: 'success'
    })
    return true
  },
  setup: (password: string) => {
    if (!password) return false
    store.auth.needSetup = false
    store.auth.authenticated = true
    return true
  },
  // 与后端 /api/auth/register 一致：开关关闭/校验失败/重名时返回错误文案。
  register: (username: string, password: string): boolean | string => {
    if (!store.settings.allowRegistration) return '注册已关闭'
    const name = username.trim()
    if (!/^[A-Za-z0-9_-]{2,32}$/.test(name)) return '用户名需为 2–32 位字母、数字、下划线或中划线'
    if (password.length < 8 || password.length > 128) return '密码长度需为 8–128 个字符'
    if (store.users.some((item) => item.username.toLowerCase() === name.toLowerCase())) {
      return '用户名已存在'
    }
    store.users.push({
      username: name,
      password,
      enabled: true,
      createdAt: stamp(0),
      updatedAt: stamp(0)
    })
    store.audit.unshift({
      id: `a${Date.now()}`,
      time: stamp(0),
      action: 'register',
      path: '/',
      actor: `${name}@127.0.0.1`,
      result: 'success'
    })
    return true
  },
  logout: () => {
    store.auth = {
      ...store.auth,
      authenticated: false,
      principal: 'admin',
      role: 'admin',
      username: 'admin'
    }
  },

  listFiles: (parent: string, query = ''): FileEntry[] => {
    const q = query.trim().toLowerCase()
    return clone(store.files.filter((f) => f.parent === parent && (!q || f.name.toLowerCase().includes(q))))
  },
  createFolder: (parent: string, name: string) => {
    const path = parent ? `${parent}/${name}` : name
    store.files.push({ name, path, parent, kind: 'folder', size: 0, modified: stamp(0) })
    return mock.listFiles(parent)
  },
  rename: (path: string, name: string) => {
    const entry = store.files.find((f) => f.path === path)
    if (!entry) return
    const nextPath = entry.parent ? `${entry.parent}/${name}` : name
    store.files.forEach((f) => {
      if (f.path === path) {
        f.name = name
        f.path = nextPath
      } else if (f.parent === path) {
        f.parent = nextPath
        f.path = `${nextPath}/${f.name}`
      }
    })
  },
  move: (path: string, target: string) => {
    const entry = store.files.find((f) => f.path === path)
    if (!entry) return
    entry.parent = target
    entry.path = target ? `${target}/${entry.name}` : entry.name
  },
  remove: (paths: string[]) => {
    store.files
      .filter((f) => paths.includes(f.path))
      .forEach((f, index) => {
        store.trash.unshift({
          id: `t${Date.now()}-${index}`,
          name: f.name,
          path: f.path,
          size: f.size,
          deletedAt: stamp(0),
          owner: 'admin',
          area: 'public'
        })
      })
    store.files = store.files.filter((f) => !paths.includes(f.path))
    store.audit.unshift({
      id: `a${Date.now()}`,
      time: stamp(0),
      action: 'file.delete',
      path: paths.join(', '),
      actor: 'admin@127.0.0.1',
      result: 'success'
    })
  },
  addUpload: (parent: string, name: string, size: number) => {
    const path = parent ? `${parent}/${name}` : name
    store.files.unshift({
      name,
      path,
      parent,
      kind: 'file',
      size,
      modified: stamp(0),
      mime: name.endsWith('.png') ? 'image/png' : 'application/octet-stream'
    })
    store.audit.unshift({
      id: `a${Date.now()}`,
      time: stamp(0),
      action: 'file.upload',
      path,
      actor: 'demo@browser',
      result: 'success'
    })
  },
  trash: () => clone(store.trash),
  trashRestore: (id: string) => {
    const item = store.trash.find((t) => t.id === id)
    if (item) {
      store.files.push({
        name: item.name,
        path: item.path,
        parent: item.path.includes('/') ? item.path.slice(0, item.path.lastIndexOf('/')) : '',
        kind: 'file',
        size: item.size,
        modified: stamp(0)
      })
      store.trash = store.trash.filter((t) => t.id !== id)
    }
  },
  trashPurge: (id: string) => {
    store.trash = store.trash.filter((t) => t.id !== id)
  },
  trashClear: () => {
    store.trash = []
  },

  // ---- 用户管理（演示兜底，仅在前端离线时使用） ----
  users: (): UserSummary[] =>
    clone(
      store.users.map((item) => ({
        username: item.username,
        enabled: item.enabled,
        createdAt: item.createdAt,
        updatedAt: item.updatedAt
      }))
    ),
  userCreate: (username: string, password: string): boolean | string => {
    const name = username.trim()
    if (!/^[A-Za-z0-9_-]{2,32}$/.test(name)) return '用户名需为 2–32 位字母、数字、下划线或中划线'
    if (password.length < 8 || password.length > 128) return '密码长度需为 8–128 个字符'
    if (store.users.some((item) => item.username.toLowerCase() === name.toLowerCase())) {
      return '用户名已存在'
    }
    store.users.push({ username: name, password, enabled: true, createdAt: stamp(0), updatedAt: stamp(0) })
    store.audit.unshift({
      id: `a${Date.now()}`,
      time: stamp(0),
      action: 'user.create',
      path: '/',
      actor: 'admin@127.0.0.1',
      result: 'success'
    })
    return true
  },
  userResetPassword: (username: string, password: string): boolean | string => {
    const user = store.users.find(
      (item) => item.username.toLowerCase() === username.trim().toLowerCase()
    )
    if (!user) return '用户不存在'
    if (password.length < 8 || password.length > 128) return '密码长度需为 8–128 个字符'
    user.password = password
    user.updatedAt = stamp(0)
    return true
  },
  userSetEnabled: (username: string, enabled: boolean): boolean | string => {
    const user = store.users.find(
      (item) => item.username.toLowerCase() === username.trim().toLowerCase()
    )
    if (!user) return '用户不存在'
    user.enabled = enabled
    user.updatedAt = stamp(0)
    return true
  },
  userDelete: (username: string): boolean | string => {
    const index = store.users.findIndex(
      (item) => item.username.toLowerCase() === username.trim().toLowerCase()
    )
    if (index < 0) return '用户不存在'
    const [removed] = store.users.splice(index, 1)
    store.trash.unshift({
      id: `t${Date.now()}`,
      name: `${removed.username} 的私有区`,
      path: `${removed.username}/`,
      size: 0,
      deletedAt: stamp(0),
      owner: removed.username,
      area: 'private'
    })
    store.audit.unshift({
      id: `a${Date.now()}`,
      time: stamp(0),
      action: 'user.delete',
      path: removed.username,
      actor: 'admin@127.0.0.1',
      result: 'success'
    })
    return true
  },
  audit: (limit = 200) => clone(store.audit.slice(0, limit))
}

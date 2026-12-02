import { useCallback, useEffect, useRef, useState, type ChangeEvent, type ReactNode } from 'react'
import {
  Button,
  Checkbox,
  Empty,
  Input,
  Modal,
  Progress,
  Radio,
  RadioGroup,
  Space,
  Table,
  Tag,
  Toast,
  Tooltip
} from '@douyinfe/semi-ui'
import luminIcon from '../assets/lumin-icon.png'
import { api, formatBytes, formatTime, getDataMode } from '../lib/api'
import type {
  AuditItem,
  AuthMe,
  FileEntry,
  SystemInfo,
  TrashItem,
  UploadTask
} from '../lib/types'
import AuthModals from './AuthModals'
import ListSkeleton from './ListSkeleton'
import StatusFooter from './StatusFooter'
import UserAdmin from './UserAdmin'

type TabKey = 'files' | 'trash' | 'audit' | 'users'
type AreaKey = 'public' | 'private'
type PromptKind = 'folder' | 'rename' | 'move' | null

const notify = {
  success: (content: string) => Toast.success({ content }),
  error: (content: string) => Toast.error({ content }),
  info: (content: string) => Toast.info({ content })
}

const extensionLabel = (name: string) => {
  const ext = name.includes('.') ? name.slice(name.lastIndexOf('.') + 1) : ''
  return ext ? ext.slice(0, 4).toUpperCase() : '文件'
}

const promptTitle: Record<Exclude<PromptKind, null>, string> = {
  folder: '新建文件夹',
  rename: '重命名',
  move: '移动到'
}

/** 审计事件动作码 → 中文，兼容 `auth.login` / `file.upload` / `user.create` 等前缀。 */
const AUDIT_ACTIONS: Record<string, string> = {
  setup: '初始化密码',
  login: '登录',
  logout: '退出登录',
  register: '注册',
  'user.create': '新建用户',
  'user.reset-password': '重置密码',
  'user.set-enabled': '启用/停用用户',
  'user.delete': '删除用户',
  mkdir: '新建文件夹',
  rename: '重命名',
  move: '移动',
  delete: '删除',
  upload: '上传文件',
  download: '下载文件',
  restore: '恢复文件',
  purge: '彻底删除',
  'purge-all': '清空回收站'
}

const auditActionLabel = (action: string): string => {
  // 先匹配完整动作码（区分 user.delete / file.delete），再回退到后缀。
  if (AUDIT_ACTIONS[action]) return AUDIT_ACTIONS[action]
  const key = action.includes('.') ? action.slice(action.lastIndexOf('.') + 1) : action
  return AUDIT_ACTIONS[key] ?? (action || '—')
}

/** 审计结果码 → 中文与标签颜色。 */
const auditResult = (result: string): { label: string; color: 'green' | 'red' | 'orange' } => {
  switch (result) {
    case 'failed':
      return { label: '失败', color: 'red' }
    case 'locked':
      return { label: '已锁定', color: 'orange' }
    case 'invalid':
      return { label: '请求无效', color: 'orange' }
    case 'ratelimited':
      return { label: '触发限流', color: 'orange' }
    case 'disabled':
      return { label: '已停用', color: 'orange' }
    default:
      return { label: '成功', color: 'green' }
  }
}

const MOBILE_QUERY = '(max-width: 720px)'

function useIsMobile() {
  const [isMobile, setIsMobile] = useState(() => window.matchMedia(MOBILE_QUERY).matches)
  useEffect(() => {
    const media = window.matchMedia(MOBILE_QUERY)
    const onChange = (event: MediaQueryListEvent) => setIsMobile(event.matches)
    media.addEventListener('change', onChange)
    return () => media.removeEventListener('change', onChange)
  }, [])
  return isMobile
}

export default function WebPortal() {
  const [tab, setTab] = useState<TabKey>('files')
  const [path, setPath] = useState('')
  const [query, setQuery] = useState('')
  const [entries, setEntries] = useState<FileEntry[]>([])
  const [selected, setSelected] = useState<string[]>([])
  const [info, setInfo] = useState<SystemInfo | null>(null)
  const [me, setMe] = useState<AuthMe>({ authenticated: false, needSetup: false })
  const [loginVisible, setLoginVisible] = useState(false)
  const [registerVisible, setRegisterVisible] = useState(false)
  const [area, setArea] = useState<AreaKey>('public')
  const [browsingUser, setBrowsingUser] = useState<string | null>(null)
  const [uploads, setUploads] = useState<UploadTask[]>([])
  const [uploadPanel, setUploadPanel] = useState(false)
  const [trash, setTrash] = useState<TrashItem[]>([])
  const [audit, setAudit] = useState<AuditItem[]>([])
  const [loading, setLoading] = useState(false)
  const [prompt, setPrompt] = useState<PromptKind>(null)
  const [promptValue, setPromptValue] = useState('')
  const [promptTarget, setPromptTarget] = useState('')
  const [confirmVisible, setConfirmVisible] = useState(false)
  const [preview, setPreview] = useState<FileEntry | null>(null)
  const fileInput = useRef<HTMLInputElement>(null)
  const isMobile = useIsMobile()

  const isAdmin = me.role === 'admin'
  // 公共区写（folder/rename/move/delete）仅管理员；私有区登录用户全权（管理员浏览他人区同理）。
  const canWrite = area === 'private' ? me.authenticated : isAdmin
  const fileArea = area === 'private' ? { area, user: isAdmin ? browsingUser : null } : undefined
  const areaLabel =
    area === 'private' ? (browsingUser ? `用户 ${browsingUser} 的私有区` : '我的私有区') : '公共区'

  const loadFiles = useCallback(async () => {
    const currentArea =
      area === 'private' ? { area, user: isAdmin ? browsingUser : null } : undefined
    setLoading(true)
    try {
      setEntries(await api.listFiles(path, query, currentArea))
    } finally {
      setLoading(false)
    }
  }, [path, query, area, browsingUser, isAdmin])

  const loadTrash = useCallback(async () => {
    setLoading(true)
    try {
      setTrash(await api.trashList())
    } finally {
      setLoading(false)
    }
  }, [])

  const loadAudit = useCallback(async () => {
    setLoading(true)
    try {
      setAudit(await api.auditList(200))
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    void api.systemInfo().then(setInfo)
    void api.authMe().then(setMe)
  }, [])

  useEffect(() => {
    if (tab === 'files') void loadFiles()
    if (tab === 'trash') void loadTrash()
    if (tab === 'audit') void loadAudit()
  }, [tab, loadFiles, loadTrash, loadAudit])

  const navigate = (next: string) => {
    setPath(next)
    setQuery('')
    setSelected([])
  }

  /** 切换区域（公共区 / 我的私有区 / 退出用户区浏览）时重置路径。 */
  const switchArea = (next: AreaKey) => {
    if (next === area && next === 'public') return
    if (next === 'public') setBrowsingUser(null)
    setArea(next)
    navigate('')
  }

  const toggleSelect = (target: string) =>
    setSelected((previous) =>
      previous.includes(target) ? previous.filter((item) => item !== target) : [...previous, target]
    )

  const openPrompt = (kind: Exclude<PromptKind, null>, target = '', initial = '') => {
    setPrompt(kind)
    setPromptTarget(target)
    setPromptValue(initial)
  }

  const submitPrompt = async () => {
    const value = promptValue.trim()
    if (!value || !prompt) return
    try {
      if (prompt === 'folder') await api.createFolder(path, value, fileArea)
      if (prompt === 'rename') await api.renameFile(promptTarget, value, fileArea)
      if (prompt === 'move') await api.moveFile(promptTarget, value, fileArea)
      notify.success(`${promptTitle[prompt]}成功`)
      setPrompt(null)
      setSelected([])
      await loadFiles()
    } catch (error) {
      notify.error(String(error))
    }
  }

  const removeSelected = async () => {
    if (!selected.length) return
    await api.deleteFiles(selected, fileArea)
    setConfirmVisible(false)
    notify.success(`已将 ${selected.length} 项移入回收站`)
    setSelected([])
    await loadFiles()
  }

  const downloadZip = () => {
    if (getDataMode() === 'mock') {
      notify.info('演示模式下打包下载需连接文件服务')
      return
    }
    window.location.href = api.zipUrl(selected, fileArea)
  }

  /** 登录/初始化成功后刷新会话与文件列表（登录弹窗内的输入状态由 AuthModals 自持）。 */
  const handleAuthed = async () => {
    setMe(await api.authMe())
    await loadFiles()
  }

  const doLogout = async () => {
    await api.authLogout()
    setMe(await api.authMe())
    setTab('files')
    switchArea('public')
    notify.success('已退出登录')
  }

  const handleFileChange = async (event: ChangeEvent<HTMLInputElement>) => {
    const files = Array.from(event.target.files ?? [])
    event.target.value = ''
    if (!files.length) return
    setUploadPanel(true)
    for (const file of files) {
      const id = `${Date.now()}-${Math.random().toString(36).slice(2, 8)}`
      const task: UploadTask = { id, name: file.name, size: file.size, percent: 0, status: 'uploading' }
      setUploads((previous) => [...previous, task])
      try {
        await api.uploadFile(
          file,
          path,
          (percent) =>
            setUploads((previous) => previous.map((item) => (item.id === id ? { ...item, percent } : item))),
          fileArea
        )
        setUploads((previous) =>
          previous.map((item) => (item.id === id ? { ...item, percent: 100, status: 'done' } : item))
        )
        notify.success(`${file.name} 上传完成`)
      } catch (error) {
        setUploads((previous) =>
          previous.map((item) => (item.id === id ? { ...item, status: 'failed' } : item))
        )
        notify.error(`${file.name} 上传失败：${String(error)}`)
      }
      await loadFiles()
    }
  }

  const segments = path.split('/').filter(Boolean)

  const allSelected = entries.length > 0 && entries.every((item) => selected.includes(item.path))
  const someSelected = entries.some((item) => selected.includes(item.path))

  const fileColumns = [
    {
      title: (
        <Checkbox
          aria-label="全选当前目录"
          aria-checked={allSelected ? 'true' : someSelected ? 'mixed' : 'false'}
          checked={allSelected}
          indeterminate={someSelected && !allSelected}
          onChange={() => setSelected(allSelected ? [] : entries.map((item) => item.path))}
        />
      ),
      dataIndex: 'path',
      width: 44,
      render: (_text: unknown, record: FileEntry) => (
        <Checkbox aria-label={`选择 ${record.name}`} checked={selected.includes(record.path)} onChange={() => toggleSelect(record.path)} />
      )
    },
    {
      title: '类型',
      dataIndex: 'kind',
      width: 76,
      render: (_text: unknown, record: FileEntry) => (
        <Tag size="small" color={record.kind === 'folder' ? 'blue' : 'grey'} type="light">
          {record.kind === 'folder' ? '文件夹' : extensionLabel(record.name)}
        </Tag>
      )
    },
    {
      title: '名称',
      dataIndex: 'name',
      ellipsis: true,
      render: (_text: unknown, record: FileEntry) => (
        <Button
          className={`name-cell ${record.kind === 'folder' ? 'is-folder' : 'is-file'}`}
          type="tertiary"
          theme="borderless"
          size="small"
          title={record.name}
          onClick={() => (record.kind === 'folder' ? navigate(record.path) : setPreview(record))}
        >
          {record.name}
        </Button>
      )
    },
    {
      title: '修改时间',
      dataIndex: 'modified',
      width: 180,
      ellipsis: true,
      render: (text: unknown) => (
        <span className="settings-hint cell-nowrap">{formatTime(text)}</span>
      )
    },
    {
      title: '大小',
      dataIndex: 'size',
      width: 92,
      ellipsis: true,
      render: (_text: unknown, record: FileEntry) =>
        record.kind === 'folder' ? '—' : <span className="cell-nowrap">{formatBytes(record.size)}</span>
    },
    {
      title: '操作',
      dataIndex: 'path',
      width: 210,
      render: (_text: unknown, record: FileEntry) => (
        <Space className="file-row-actions">
          <Button
            size="small"
            type="tertiary"
            theme="borderless"
            disabled={!canWrite}
            onClick={() => openPrompt('rename', record.path, record.name)}
          >
            重命名
          </Button>
          <Button
            size="small"
            type="tertiary"
            theme="borderless"
            disabled={!canWrite}
            onClick={() => openPrompt('move', record.path, record.parent)}
          >
            移动
          </Button>
          <Button
            size="small"
            theme="borderless"
            type="danger"
            disabled={!canWrite}
            onClick={() => {
              setSelected([record.path])
              setConfirmVisible(true)
            }}
          >
            删除
          </Button>
        </Space>
      )
    }
  ]

  const trashColumns = [
    { title: '名称', dataIndex: 'name', render: (text: unknown) => <strong>{String(text ?? '')}</strong> },
    { title: '原路径', dataIndex: 'path', ellipsis: true },
    {
      title: '删除者',
      dataIndex: 'owner',
      width: 120,
      ellipsis: true,
      render: (text: unknown) => <span className="cell-nowrap">{String(text ?? '') || '—'}</span>
    },
    { title: '大小', dataIndex: 'size', width: 110, render: (text: unknown) => formatBytes(Number(text ?? 0)) },
    {
      title: '删除时间',
      dataIndex: 'deletedAt',
      width: 180,
      ellipsis: true,
      render: (text: unknown) => <span className="cell-nowrap">{formatTime(text)}</span>
    },
    {
      title: '操作',
      dataIndex: 'id',
      width: 160,
      render: (_text: unknown, record: TrashItem) => (
        <Space>
          <Button
            size="small"
            type="tertiary"
            theme="borderless"
            onClick={() => void api.trashRestore(record.id).then(() => Promise.all([loadTrash(), loadFiles()]))}
          >
            恢复
          </Button>
          <Button
            size="small"
            theme="borderless"
            type="danger"
            onClick={() => void api.trashPurge(record.id).then(loadTrash)}
          >
            彻底删除
          </Button>
        </Space>
      )
    }
  ]

  const auditColumns = [
    {
      title: '时间',
      dataIndex: 'time',
      width: 180,
      ellipsis: true,
      render: (text: unknown) => <span className="cell-nowrap">{formatTime(text)}</span>
    },
    {
      title: '事件',
      dataIndex: 'action',
      width: 160,
      render: (text: unknown) => <span className="cell-nowrap">{auditActionLabel(String(text ?? ''))}</span>
    },
    { title: '路径', dataIndex: 'path', ellipsis: true },
    { title: '来源', dataIndex: 'actor', width: 200, ellipsis: true },
    {
      title: '结果',
      dataIndex: 'result',
      width: 100,
      render: (text: unknown) => {
        const result = auditResult(String(text ?? ''))
        return (
          <Tag size="small" color={result.color} type="light">
            {result.label}
          </Tag>
        )
      }
    }
  ]

  const navButton = (key: TabKey, label: string, hidden = false): ReactNode =>
    hidden ? null : (
      <Button
        size="small"
        type={tab === key ? 'primary' : 'tertiary'}
        theme={tab === key ? 'solid' : 'borderless'}
        onClick={() => setTab(key)}
      >
        {label}
      </Button>
    )

  return (
    <div className="portal">
      <header className="portal-header">
        <div className="portal-header-inner">
          <div className="portal-brand">
            <img className="brand-logo portal-logo" src={luminIcon} alt="" />
            <h1>{info?.siteName || '萤火虫 Lumin'}</h1>
            <Tag size="small" color="blue" type="light">v{info?.version || '-'}</Tag>
          </div>
          <nav className="portal-nav">
            {navButton('files', '文件')}
            {navButton('trash', '回收站', !me.authenticated)}
            {navButton('users', '用户管理', !isAdmin)}
            {navButton('audit', '日志', !me.authenticated)}
          </nav>
          <div className="portal-search">
            <Input
              aria-label="搜索当前目录"
              value={query}
              onChange={(value) => setQuery(String(value))}
              placeholder="搜索当前目录"
              inputMode="search"
              enterKeyHint="search"
            />
          </div>
          {!me.authenticated && me.allowRegistration ? (
            <Button
              size="small"
              className="portal-login"
              onClick={() => setRegisterVisible(true)}
            >
              注册
            </Button>
          ) : null}
          <Button
            size="small"
            className="portal-login"
            type={me.authenticated ? 'tertiary' : 'primary'}
            onClick={() => (me.authenticated ? void doLogout() : setLoginVisible(true))}
          >
            {me.authenticated ? '退出登录' : '登录'}
          </Button>
        </div>
      </header>

      <div className="portal-body">
        <div className="portal-inner">
          {tab === 'files' ? (
            <>
              <div className="portal-toolbar">
                <div className="addr-line">
                  <Button size="small" type="tertiary" theme="borderless" onClick={() => navigate('')}>{areaLabel}</Button>
                  {segments.map((segment, index) => (
                    <span key={`${segment}-${index}`} className="addr-line">
                      <span className="settings-hint">/</span>
                      <Button size="small" type="tertiary" theme="borderless" onClick={() => navigate(segments.slice(0, index + 1).join('/'))}>
                        {segment}
                      </Button>
                    </span>
                  ))}
                </div>
                <Space>
                  {me.role === 'user' ? (
                    <RadioGroup
                      type="button"
                      buttonSize="small"
                      value={area}
                      onChange={({ target }) => switchArea(String(target.value) as AreaKey)}
                    >
                      <Radio value="public">公共区</Radio>
                      <Radio value="private">我的私有区</Radio>
                    </RadioGroup>
                  ) : null}
                  {browsingUser ? (
                    <>
                      <Tag size="small" color="blue" type="light">
                        用户 {browsingUser} 的私有区
                      </Tag>
                      <Button size="small" type="tertiary" onClick={() => switchArea('public')}>返回公共区</Button>
                    </>
                  ) : null}
                  <input ref={fileInput} type="file" multiple hidden onChange={(event) => void handleFileChange(event)} />
                  <Button type="primary" size="small" onClick={() => fileInput.current?.click()}>上传文件</Button>
                  <Button size="small" type="tertiary" disabled={!canWrite} onClick={() => openPrompt('folder')}>新建文件夹</Button>
                  <Button size="small" type="tertiary" theme="light" onClick={() => void loadFiles()}>刷新</Button>
                </Space>
              </div>

              {selected.length > 0 ? (
                <div className="selection-bar">
                  <span>已选择 {selected.length} 项</span>
                  <Button size="small" type="tertiary" onClick={downloadZip}>打包下载</Button>
                  <Button size="small" type="danger" disabled={!canWrite} onClick={() => setConfirmVisible(true)}>删除</Button>
                  <Button size="small" type="tertiary" theme="borderless" onClick={() => setSelected([])}>取消</Button>
                </div>
              ) : null}

              {uploadPanel && uploads.length > 0 ? (
                <div className="upload-panel">
                  <Space style={{ marginBottom: 8 }}>
                    <strong>上传队列</strong>
                    <Button size="small" type="tertiary" theme="borderless" onClick={() => setUploads([])}>清空已完成</Button>
                  </Space>
                  {uploads.map((task) => (
                    <div className="upload-row" key={task.id}>
                      <span className="upload-name" title={task.name}>{task.name}</span>
                      <div className="upload-progress">
                        <Progress percent={task.percent} />
                      </div>
                      <span className="settings-hint">{formatBytes(task.size)}</span>
                      <Tag size="small" color={task.status === 'failed' ? 'red' : task.status === 'done' ? 'green' : 'blue'} type="light">
                        {task.status === 'failed' ? '失败' : task.status === 'done' ? '完成' : '上传中'}
                      </Tag>
                    </div>
                  ))}
                </div>
              ) : null}

              {loading ? (
                <ListSkeleton rows={6} mobile={isMobile} />
              ) : entries.length === 0 ? (
                <Empty title="这个文件夹是空的" description="上传文件，或切换到其它目录查看。" />
              ) : isMobile ? (
                <div className="mobile-list">
                  {entries.map((entry) => (
                    <div className={`mobile-item${selected.includes(entry.path) ? ' is-selected' : ''}`} key={entry.path}>
                      <Checkbox
                        checked={selected.includes(entry.path)}
                        onChange={() => toggleSelect(entry.path)}
                      />
                      <div className="mobile-item-main">
                        <button
                          className={`mobile-item-name ${entry.kind === 'folder' ? 'is-folder' : 'is-file'}`}
                          onClick={() =>
                            entry.kind === 'folder' ? navigate(entry.path) : setPreview(entry)
                          }
                        >
                          {entry.name}
                        </button>
                        <div className="mobile-item-meta">
                          <Tag size="small" color={entry.kind === 'folder' ? 'blue' : 'grey'} type="light">
                            {entry.kind === 'folder' ? '文件夹' : extensionLabel(entry.name)}
                          </Tag>
                          <span>{entry.kind === 'folder' ? '—' : formatBytes(entry.size)}</span>
                          <span className="cell-nowrap">{formatTime(entry.modified)}</span>
                        </div>
                        <div className="mobile-item-actions">
                          <Button
                            size="small"
                            type="tertiary"
                            theme="borderless"
                            disabled={!canWrite}
                            onClick={() => openPrompt('rename', entry.path, entry.name)}
                          >
                            重命名
                          </Button>
                          <Button
                            size="small"
                            type="tertiary"
                            theme="borderless"
                            disabled={!canWrite}
                            onClick={() => openPrompt('move', entry.path, entry.parent)}
                          >
                            移动
                          </Button>
                          <Button
                            size="small"
                            theme="borderless"
                            type="danger"
                            disabled={!canWrite}
                            onClick={() => {
                              setSelected([entry.path])
                              setConfirmVisible(true)
                            }}
                          >
                            删除
                          </Button>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              ) : (
                <Table columns={fileColumns} dataSource={entries} pagination={false} rowKey="path" size="small" />
              )}
            </>
          ) : null}

          {tab === 'users' ? (
            <UserAdmin
              onBrowse={(username) => {
                setBrowsingUser(username)
                setArea('private')
                setTab('files')
                navigate('')
              }}
              onChanged={() => {
                void loadAudit()
              }}
            />
          ) : null}

          {tab === 'trash' ? (
            <>
              <div className="portal-toolbar">
                <div className="portal-page-head">
                  <h2>回收站</h2>
                  <p>保留期内可随时恢复或彻底删除；普通用户仅见自己删除的条目。</p>
                </div>
                <Space>
                  <Button size="small" type="tertiary" onClick={() => void loadTrash()}>刷新</Button>
                  <Tooltip content={isAdmin ? '' : '仅管理员可清空回收站'}>
                    <Button
                      size="small"
                      type="danger"
                      disabled={!isAdmin}
                      onClick={() => void api.trashClear().then(loadTrash)}
                    >
                      清空回收站
                    </Button>
                  </Tooltip>
                </Space>
              </div>
              {loading ? (
                <ListSkeleton rows={4} mobile={isMobile} />
              ) : isMobile ? (
                <div className="mobile-list">
                  {trash.map((item) => (
                    <div className="mobile-item" key={item.id}>
                      <div className="mobile-item-main">
                        <strong className="mobile-item-name">{item.name}</strong>
                        <div className="mobile-item-meta">
                          <span>原路径：{item.path}</span>
                          <span>删除者：{item.owner || '—'}</span>
                          <span>{formatBytes(item.size)}</span>
                          <span className="cell-nowrap">{formatTime(item.deletedAt)}</span>
                        </div>
                        <div className="mobile-item-actions">
                          <Button
                            size="small"
                            type="tertiary"
                            theme="borderless"
                            onClick={() => void api.trashRestore(item.id).then(() => Promise.all([loadTrash(), loadFiles()]))}
                          >
                            恢复
                          </Button>
                          <Button
                            size="small"
                            theme="borderless"
                            type="danger"
                            onClick={() => void api.trashPurge(item.id).then(loadTrash)}
                          >
                            彻底删除
                          </Button>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              ) : (
                <Table columns={trashColumns} dataSource={trash} pagination={false} rowKey="id" size="small" />
              )}
            </>
          ) : null}

          {tab === 'audit' ? (
            <>
              <div className="portal-toolbar">
                <div className="portal-page-head">
                  <h2>上传与操作日志</h2>
                  <p>记录最近 200 条上传、删除、登录等操作。</p>
                </div>
                <Button size="small" type="tertiary" onClick={() => void loadAudit()}>刷新</Button>
              </div>
              {loading ? (
                <ListSkeleton rows={4} mobile={isMobile} />
              ) : isMobile ? (
                <div className="mobile-list">
                  {audit.map((item) => (
                    <div className="mobile-item" key={item.id}>
                      <div className="mobile-item-main">
                        <div className="mobile-item-meta">
                          <strong>{auditActionLabel(item.action)}</strong>
                          <Tag size="small" color={auditResult(item.result).color} type="light">
                            {auditResult(item.result).label}
                          </Tag>
                          <span className="cell-nowrap">{formatTime(item.time)}</span>
                        </div>
                        <div className="mobile-item-meta">
                          <span>路径：{item.path || '—'}</span>
                        </div>
                        <div className="mobile-item-meta">
                          <span>来源：{item.actor || '—'}</span>
                        </div>
                      </div>
                    </div>
                  ))}
                </div>
              ) : (
                <Table columns={auditColumns} dataSource={audit} pagination={false} rowKey="id" size="small" />
              )}
            </>
          ) : null}
        </div>
      </div>

      <StatusFooter
        url={`http://${window.location.host || '127.0.0.1:8109'}/`}
        areaLabel={areaLabel}
        path={path}
        entries={entries.length}
        info={info}
      />

      <AuthModals
        loginVisible={loginVisible}
        registerVisible={registerVisible}
        needSetup={me.needSetup}
        onLoginVisibleChange={setLoginVisible}
        onRegisterVisibleChange={setRegisterVisible}
        onAuthed={() => void handleAuthed()}
      />

      <Modal
        title={prompt ? promptTitle[prompt] : ''}
        visible={prompt !== null}
        okText="确定"
        cancelText="取消"
        onOk={() => void submitPrompt()}
        onCancel={() => setPrompt(null)}
      >
        <Input
          value={promptValue}
          onChange={(value) => setPromptValue(String(value))}
          placeholder={prompt === 'move' ? '目标目录，如 共享/上传' : '请输入名称'}
        />
      </Modal>

      <Modal
        title="确认删除"
        visible={confirmVisible}
        okText="移入回收站"
        cancelText="取消"
        okButtonProps={{ type: 'danger' }}
        onOk={() => void removeSelected()}
        onCancel={() => setConfirmVisible(false)}
      >
        <p>选中的 {selected.length} 项将被移到回收站，可在回收站中恢复。</p>
      </Modal>

      <Modal
        title={preview?.name || '预览'}
        visible={preview !== null}
        width={isMobile ? '92vw' : 680}
        footer={<Button onClick={() => setPreview(null)}>关闭</Button>}
        onCancel={() => setPreview(null)}
      >
        <div className="preview-body">
          <div style={{ textAlign: 'center' }}>
            <div className="file-icon" style={{ margin: '0 auto 12px' }}>{preview ? extensionLabel(preview.name) : ''}</div>
            <strong>{preview?.name}</strong>
            <p className="settings-hint">连接文件服务后可在线预览图片、文本与视频。</p>
            <Space style={{ marginTop: 12 }}>
              <Button
                size="small"
                onClick={() => {
                  if (getDataMode() === 'mock') notify.info('演示模式下下载需连接文件服务')
                  else if (preview) window.location.href = api.downloadUrl(preview.path, fileArea)
                }}
              >
                下载文件
              </Button>
            </Space>
          </div>
        </div>
      </Modal>
    </div>
  )
}

import { useCallback, useEffect, useRef, useState, type ChangeEvent, type ReactNode } from 'react'
import {
  Button,
  Checkbox,
  Empty,
  Input,
  Modal,
  Progress,
  Space,
  Table,
  Tag,
  Toast,
  Tooltip
} from '@douyinfe/semi-ui'
import { IconMoon, IconSun } from '@douyinfe/semi-icons'
import ferryIcon from '../assets/ferry-icon.png'
import { api, formatBytes, formatTime, getDataMode } from '../lib/api'
import { getThemePreference, resolveTheme, toggleTheme } from '../theme'
import type {
  AuditItem,
  AuthMe,
  FileEntry,
  SystemInfo,
  TrashItem,
  UploadTask
} from '../lib/types'

type TabKey = 'files' | 'trash' | 'audit'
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

/** 审计事件动作码 → 中文，兼容演示数据里的 `auth.login` / `file.upload` 前缀。 */
const AUDIT_ACTIONS: Record<string, string> = {
  setup: '初始化密码',
  login: '管理员登录',
  logout: '退出登录',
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
  const [dark, setDark] = useState(() => resolveTheme(getThemePreference()) === 'dark')
  const [tab, setTab] = useState<TabKey>('files')
  const [path, setPath] = useState('')
  const [query, setQuery] = useState('')
  const [entries, setEntries] = useState<FileEntry[]>([])
  const [selected, setSelected] = useState<string[]>([])
  const [info, setInfo] = useState<SystemInfo | null>(null)
  const [me, setMe] = useState<AuthMe>({ authenticated: false, needSetup: false })
  const [loginVisible, setLoginVisible] = useState(false)
  const [password, setPassword] = useState('')
  const [confirmPassword, setConfirmPassword] = useState('')
  const [uploads, setUploads] = useState<UploadTask[]>([])
  const [uploadPanel, setUploadPanel] = useState(false)
  const [trash, setTrash] = useState<TrashItem[]>([])
  const [audit, setAudit] = useState<AuditItem[]>([])
  const [prompt, setPrompt] = useState<PromptKind>(null)
  const [promptValue, setPromptValue] = useState('')
  const [promptTarget, setPromptTarget] = useState('')
  const [confirmVisible, setConfirmVisible] = useState(false)
  const [preview, setPreview] = useState<FileEntry | null>(null)
  const fileInput = useRef<HTMLInputElement>(null)
  const isMobile = useIsMobile()

  const loadFiles = useCallback(async () => {
    setEntries(await api.listFiles(path, query))
  }, [path, query])

  const loadTrash = useCallback(async () => {
    setTrash(await api.trashList())
  }, [])

  const loadAudit = useCallback(async () => {
    setAudit(await api.auditList(200))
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
      if (prompt === 'folder') await api.createFolder(path, value)
      if (prompt === 'rename') await api.renameFile(promptTarget, value)
      if (prompt === 'move') await api.moveFile(promptTarget, value)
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
    await api.deleteFiles(selected)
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
    window.location.href = api.zipUrl(selected)
  }

  const doLogin = async () => {
    if (!password) {
      notify.error('请输入密码')
      return
    }
    if (me.needSetup && password !== confirmPassword) {
      notify.error('两次输入的密码不一致')
      return
    }
    const ok = me.needSetup ? await api.authSetup(password) : await api.authLogin(password)
    if (!ok) {
      notify.error('登录失败，请检查密码')
      return
    }
    setMe(await api.authMe())
    setLoginVisible(false)
    setPassword('')
    setConfirmPassword('')
    notify.success('已登录管理员')
    await loadFiles()
  }

  const doLogout = async () => {
    await api.authLogout()
    setMe(await api.authMe())
    setTab('files')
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
        await api.uploadFile(file, path, (percent) =>
          setUploads((previous) => previous.map((item) => (item.id === id ? { ...item, percent } : item)))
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

  const fileColumns = [
    {
      title: '',
      dataIndex: 'path',
      width: 44,
      render: (_text: unknown, record: FileEntry) => (
        <Checkbox checked={selected.includes(record.path)} onChange={() => toggleSelect(record.path)} />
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
        <Space>
          <Button size="small" theme="borderless" onClick={() => openPrompt('rename', record.path, record.name)}>
            重命名
          </Button>
          <Button size="small" theme="borderless" onClick={() => openPrompt('move', record.path, record.parent)}>
            移动
          </Button>
          <Button
            size="small"
            theme="borderless"
            type="danger"
            disabled={!me.authenticated}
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
        <div className="portal-brand">
          <img className="brand-logo portal-logo" src={ferryIcon} alt="" />
          <h1>{info?.siteName || '飞递 Ferry'}</h1>
          <Tag size="small" color="blue" type="light">v{info?.version || '-'}</Tag>
        </div>
        <nav className="portal-nav">
          {navButton('files', '文件')}
          {navButton('trash', '回收站', !me.authenticated)}
          {navButton('audit', '日志', !me.authenticated)}
        </nav>
        <div className="portal-search">
          <Input
            value={query}
            onChange={(value) => setQuery(String(value))}
            placeholder="搜索当前目录"
          />
        </div>
        <Tooltip content={dark ? '切换浅色' : '切换深色'}>
          <Button
            size="small"
            theme="borderless"
            className="portal-theme"
            icon={dark ? <IconSun /> : <IconMoon />}
            aria-label="切换主题"
            onClick={() => setDark(resolveTheme(toggleTheme()) === 'dark')}
          />
        </Tooltip>
        <Button
          size="small"
          className="portal-login"
          type={me.authenticated ? 'tertiary' : 'primary'}
          onClick={() => (me.authenticated ? void doLogout() : setLoginVisible(true))}
        >
          {me.authenticated ? '退出登录' : '管理员登录'}
        </Button>
      </header>

      <div className="portal-body">
        <div className="portal-inner">
          {tab === 'files' ? (
            <>
              <div className="portal-toolbar">
                <div className="addr-line">
                  <Button size="small" theme="borderless" onClick={() => navigate('')}>全部文件</Button>
                  {segments.map((segment, index) => (
                    <span key={`${segment}-${index}`} className="addr-line">
                      <span className="settings-hint">/</span>
                      <Button size="small" theme="borderless" onClick={() => navigate(segments.slice(0, index + 1).join('/'))}>
                        {segment}
                      </Button>
                    </span>
                  ))}
                </div>
                <Space>
                  <input ref={fileInput} type="file" multiple hidden onChange={(event) => void handleFileChange(event)} />
                  <Button type="primary" size="small" onClick={() => fileInput.current?.click()}>上传文件</Button>
                  <Button size="small" disabled={!me.authenticated} onClick={() => openPrompt('folder')}>新建文件夹</Button>
                  <Button size="small" theme="light" onClick={() => void loadFiles()}>刷新</Button>
                </Space>
              </div>

              {selected.length > 0 ? (
                <div className="selection-bar">
                  <span>已选择 {selected.length} 项</span>
                  <Button size="small" onClick={downloadZip}>打包下载</Button>
                  <Button size="small" type="danger" disabled={!me.authenticated} onClick={() => setConfirmVisible(true)}>删除</Button>
                  <Button size="small" theme="borderless" onClick={() => setSelected([])}>取消</Button>
                </div>
              ) : null}

              {uploadPanel && uploads.length > 0 ? (
                <div className="upload-panel">
                  <Space style={{ marginBottom: 8 }}>
                    <strong>上传队列</strong>
                    <Button size="small" theme="borderless" onClick={() => setUploads([])}>清空已完成</Button>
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

              {entries.length === 0 ? (
                <Empty title="这个文件夹是空的" description="上传文件，或切换到其它目录查看。" />
              ) : isMobile ? (
                <div className="mobile-list">
                  {entries.map((entry) => (
                    <div className="mobile-item" key={entry.path}>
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
                          <Button size="small" theme="borderless" onClick={() => openPrompt('rename', entry.path, entry.name)}>
                            重命名
                          </Button>
                          <Button size="small" theme="borderless" onClick={() => openPrompt('move', entry.path, entry.parent)}>
                            移动
                          </Button>
                          <Button
                            size="small"
                            theme="borderless"
                            type="danger"
                            disabled={!me.authenticated}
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

          {tab === 'trash' ? (
            <>
              <div className="portal-toolbar">
                <div className="portal-page-head">
                  <h2>回收站</h2>
                  <p>保留期内可随时恢复或彻底删除。</p>
                </div>
                <Space>
                  <Button size="small" onClick={() => void loadTrash()}>刷新</Button>
                  <Button size="small" type="danger" onClick={() => void api.trashClear().then(loadTrash)}>清空回收站</Button>
                </Space>
              </div>
              {isMobile ? (
                <div className="mobile-list">
                  {trash.map((item) => (
                    <div className="mobile-item" key={item.id}>
                      <div className="mobile-item-main">
                        <strong className="mobile-item-name">{item.name}</strong>
                        <div className="mobile-item-meta">
                          <span>原路径：{item.path}</span>
                          <span>{formatBytes(item.size)}</span>
                          <span className="cell-nowrap">{formatTime(item.deletedAt)}</span>
                        </div>
                        <div className="mobile-item-actions">
                          <Button
                            size="small"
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
                <Button size="small" onClick={() => void loadAudit()}>刷新</Button>
              </div>
              {isMobile ? (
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

      <footer className="portal-status">
        <span>http://{window.location.host || '127.0.0.1:8109'}/</span>
        <span>当前目录：/{path || '共享区'}</span>
        <span>{entries.length} 个条目</span>
        <span>匿名上传：{info?.anonymousUpload ? '允许' : '关闭'}</span>
        <span>已用 {formatBytes(info?.usedBytes ?? 0)} / 剩余 {formatBytes(info?.freeBytes ?? 0)}</span>
      </footer>

      <Modal
        title={me.needSetup ? '初始化管理员密码' : '管理员登录'}
        visible={loginVisible}
        okText={me.needSetup ? '设置并登录' : '登录'}
        cancelText="取消"
        onOk={() => void doLogin()}
        onCancel={() => setLoginVisible(false)}
      >
        <div className="settings-row">
          <span className="settings-label">密码</span>
          <div className="settings-control">
            <Input type="password" value={password} onChange={(value) => setPassword(String(value))} placeholder="请输入管理员密码" />
          </div>
        </div>
        {me.needSetup ? (
          <div className="settings-row">
            <span className="settings-label">确认密码</span>
            <div className="settings-control">
              <Input type="password" value={confirmPassword} onChange={(value) => setConfirmPassword(String(value))} placeholder="再次输入密码" />
            </div>
          </div>
        ) : null}
        <p className="settings-hint">
          {me.needSetup
            ? '首次使用请在本机通过 127.0.0.1 打开本页设置管理员密码，长度 8–128 个字符；设置后所有设备共用该密码，连续输错 5 次会锁定 5 分钟。'
            : '密码仅保存在运行服务的电脑上；忘记密码可在服务端配置目录删除 auth.json 后重新初始化。'}
        </p>
      </Modal>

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
                  else if (preview) window.location.href = api.downloadUrl(preview.path)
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

import {
  useCallback,
  useEffect,
  useState,
  type MouseEvent as ReactMouseEvent,
  type ReactNode
} from 'react'
import {
  Banner,
  Button,
  Card,
  Divider,
  Input,
  InputNumber,
  Modal,
  Popover,
  Select,
  Space,
  Switch,
  Tag,
  Toast
} from '@douyinfe/semi-ui'
import ferryIcon from '../assets/ferry-icon.png'
import { api, formatBytes } from '../lib/api'
import { defaultSettings } from '../lib/mock'
import { applyTheme } from '../theme'
import { useWindowState } from './hooks/useWindowState'
import type { NetworkInterface, ServiceStatus, Settings, StorageStats, ThemeMode } from '../lib/types'

const initialStatus: ServiceStatus = {
  running: false,
  port: 8109,
  url: '',
  webdavUrl: '',
  webdavEnabled: true,
  lanUrls: [],
  version: '',
  serverError: null,
  smbRunning: false,
  smbPort: 445,
  smbShare: 'Ferry',
  smbEnabled: true,
  smbError: null
}

const initialStats: StorageStats = {
  usedBytes: 0,
  freeBytes: 0,
  storageRoot: '',
  publicRoot: '',
  shareRoot: ''
}

const notify = {
  success: (content: string) => Toast.success({ content }),
  error: (content: string) => Toast.error({ content }),
  warning: (content: string) => Toast.warning({ content })
}

function WindowIcon({ kind }: { kind: 'min' | 'max' | 'restore' | 'close' }) {
  return (
    <svg width="10" height="10" viewBox="0 0 10 10" fill="none" aria-hidden="true">
      {kind === 'min' ? (
        <path d="M2 5h6" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" />
      ) : null}
      {kind === 'max' ? (
        <rect x="2.1" y="2.1" width="5.8" height="5.8" rx="0.5" stroke="currentColor" strokeWidth="1.1" />
      ) : null}
      {kind === 'restore' ? (
        <>
          <rect x="3.4" y="1.7" width="4.9" height="4.9" rx="0.5" stroke="currentColor" strokeWidth="1.05" />
          <rect x="1.7" y="3.4" width="4.9" height="4.9" rx="0.5" stroke="currentColor" strokeWidth="1.05" />
        </>
      ) : null}
      {kind === 'close' ? (
        <path
          d="M2.5 2.5l5 5M7.5 2.5l-5 5"
          stroke="currentColor"
          strokeWidth="1.2"
          strokeLinecap="round"
        />
      ) : null}
    </svg>
  )
}

/** 标题栏内这些元素保持原有交互，不触发窗口拖动。 */
const NO_DRAG_SELECTOR =
  'button, a, input, textarea, select, label, [role="button"], [role="checkbox"], ' +
  '[role="switch"], [contenteditable="true"], [data-no-drag]'

const isInteractive = (target: EventTarget | null): boolean =>
  target instanceof Element && Boolean(target.closest(NO_DRAG_SELECTOR))

export default function DesktopConsole() {
  const [status, setStatus] = useState<ServiceStatus>(initialStatus)
  const [stats, setStats] = useState<StorageStats>(initialStats)
  const [healthy, setHealthy] = useState(false)
  const [busy, setBusy] = useState(false)
  const [qrImage, setQrImage] = useState('')
  const [qrUrl, setQrUrl] = useState('')
  const [showSettings, setShowSettings] = useState(false)
  const [form, setForm] = useState<Settings>(defaultSettings)
  const [maxUploadMb, setMaxUploadMb] = useState(Math.round(defaultSettings.maxUploadBytes / 1048576))
  const [quotaMb, setQuotaMb] = useState(Math.round(defaultSettings.storageQuotaBytes / 1048576))
  const [interfaces, setInterfaces] = useState<NetworkInterface[]>([])
  const { maximized, toggleMaximize, minimize, hide, startDragging } = useWindowState()

  // 只有点在非交互区域才拖拽/双击最大化，事件从子元素冒泡上来同样生效。
  const handleTitlebarMouseDown = (event: ReactMouseEvent<HTMLElement>) => {
    if (event.button !== 0 || isInteractive(event.target)) return
    if (event.detail === 2) {
      void toggleMaximize()
      return
    }
    startDragging()
  }

  const lan = status.lanUrls || []
  const lanHost = (() => {
    try {
      return lan[0] ? new URL(lan[0]).hostname : '127.0.0.1'
    } catch {
      return '127.0.0.1'
    }
  })()
  const webdavUrl = `http://${lanHost}:${status.port}/dav`
  const smbUnc = `\\\\${lanHost}\\${status.smbShare || 'Ferry'}`

  const refreshStatus = useCallback(async () => {
    try {
      const next = await api.serviceStatus()
      setStatus(next)
      setHealthy(next.running ? await api.serviceProbe(next.port) : false)
    } catch (error) {
      notify.error(`读取服务状态失败：${String(error)}`)
    }
  }, [])

  const refreshStats = useCallback(async () => {
    try {
      setStats(await api.storageStats())
    } catch (error) {
      notify.error(`读取存储信息失败：${String(error)}`)
    }
  }, [])

  const loadSettings = useCallback(async () => {
    try {
      const settings = await api.settingsGet()
      setForm(settings)
      setMaxUploadMb(Math.round((settings.maxUploadBytes || 0) / 1048576))
      setQuotaMb(Math.round((settings.storageQuotaBytes || 0) / 1048576))
      return true
    } catch (error) {
      notify.error(`读取设置失败：${String(error)}`)
      return false
    }
  }, [])

  useEffect(() => {
    void loadSettings()
    void refreshStatus()
    void refreshStats()
    void api
      .networkInterfaces()
      .then(setInterfaces)
      .catch(() => undefined)
    const timer = window.setInterval(() => void refreshStatus(), 2500)
    return () => window.clearInterval(timer)
  }, [loadSettings, refreshStatus, refreshStats])

  // 二维码固定使用局域网地址，手机扫码后才能直接访问。
  const qrTarget = lan[0] || status.url
  useEffect(() => {
    if (!qrTarget) return
    setQrUrl(qrTarget)
    void api
      .qrCode(qrTarget)
      .then(setQrImage)
      .catch((error) => notify.error(`生成二维码失败：${String(error)}`))
  }, [qrTarget])

  const copyText = async (text: string) => {
    try {
      await navigator.clipboard.writeText(text)
      notify.success('已复制到剪贴板')
    } catch {
      notify.error('复制失败，请手动选择文本')
    }
  }

  const applyStatus = (next: ServiceStatus) => {
    setStatus(next)
    void refreshStatus()
    void refreshStats()
  }

  const toggleService = async () => {
    setBusy(true)
    try {
      const next = status.running ? await api.serviceStop() : await api.serviceStart()
      applyStatus(next)
      notify.success(status.running ? '文件服务已停止' : '文件服务已启动')
    } catch (error) {
      notify.error(String(error))
    } finally {
      setBusy(false)
    }
  }

  const restart = async () => {
    setBusy(true)
    try {
      applyStatus(await api.serviceRestart())
      notify.success('文件服务已重启')
    } catch (error) {
      notify.error(String(error))
    } finally {
      setBusy(false)
    }
  }

  const toggleSmb = async () => {
    setBusy(true)
    try {
      const next = status.smbRunning ? await api.smbStop() : await api.smbStart()
      setStatus(next)
      notify.success(status.smbRunning ? 'SMB 共享已停止' : 'SMB 共享已启动')
    } catch (error) {
      notify.error(String(error))
    } finally {
      setBusy(false)
    }
  }

  const toggleWebdav = async (value: boolean) => {
    setBusy(true)
    try {
      const settings = await api.settingsGet()
      const next = await api.settingsSave({ ...settings, webdavEnabled: value })
      setStatus(next)
      await loadSettings()
      notify.success(value ? 'WebDAV 已启用' : 'WebDAV 已关闭')
    } catch (error) {
      notify.error(String(error))
      await refreshStatus()
    } finally {
      setBusy(false)
    }
  }

  const saveSettings = async () => {
    setBusy(true)
    try {
      const payload: Settings = {
        ...form,
        maxUploadBytes: Math.round((maxUploadMb || 0) * 1048576),
        storageQuotaBytes: Math.round((quotaMb || 0) * 1048576)
      }
      applyStatus(await api.settingsSave(payload))
      applyTheme(payload.theme)
      await loadSettings()
      setShowSettings(false)
      notify.success('设置已保存；端口、共享或存储目录变更会自动重启服务')
    } catch (error) {
      notify.error(String(error))
    } finally {
      setBusy(false)
    }
  }

  const update = <K extends keyof Settings>(key: K, value: Settings[K]) =>
    setForm((previous) => ({ ...previous, [key]: value }))

  const row = (label: string, control: ReactNode, hint?: string) => (
    <div className="settings-row" key={label}>
      <span className="settings-label">{label}</span>
      <div className="settings-control">
        {control}
        {hint ? <span className="settings-hint">{hint}</span> : null}
      </div>
    </div>
  )

  // 管理网卡下拉：额外保留已选但当前不在线的地址，避免选择被清空。
  const lanOptions = [
    { label: '自动选择', value: '' },
    ...interfaces.map((item) => ({
      label: `${item.name}（${item.address}）`,
      value: item.address
    }))
  ]
  if (form.lanAddress && !interfaces.some((item) => item.address === form.lanAddress)) {
    lanOptions.push({ label: form.lanAddress, value: form.lanAddress })
  }

  return (
    <div className="desktop">
      <header className="titlebar" onMouseDown={handleTitlebarMouseDown}>
        <div className="titlebar-drag">
          <img className="brand-logo" src={ferryIcon} alt="" />
          <span className="brand-name">飞递局域网文件服务</span>
        </div>
        <div className="window-actions">
          <Button
            theme="borderless"
            className="window-action"
            icon={<WindowIcon kind="min" />}
            aria-label="最小化"
            title="最小化"
            onClick={minimize}
          />
          <Button
            theme="borderless"
            className="window-action"
            icon={<WindowIcon kind={maximized ? 'restore' : 'max'} />}
            aria-label={maximized ? '还原' : '最大化'}
            title={maximized ? '还原' : '最大化'}
            onClick={() => void toggleMaximize()}
          />
          <Button
            theme="borderless"
            className="window-action window-action-close"
            icon={<WindowIcon kind="close" />}
            aria-label="隐藏到托盘"
            title="隐藏到托盘"
            onClick={hide}
          />
        </div>
      </header>

      <div className="desktop-scroll">
        <div className="desktop-inner">
          <div className="page-toolbar">
            <p className="page-lead">
              飞递在同一进程内提供 HTTP 网页、WebDAV 与 SMB 三种访问方式，局域网内的电脑与手机无需安装客户端即可传文件。
            </p>
            <Space>
              <Button type="primary" onClick={() => void api.openWeb()}>
                打开网页
              </Button>
              <Button
                onClick={() =>
                  void Promise.all([
                    loadSettings(),
                    api.networkInterfaces().then(setInterfaces).catch(() => undefined)
                  ]).then(([ok]) => ok && setShowSettings(true))
                }
              >
                服务设置
              </Button>
            </Space>
          </div>

          <div className="card-grid">
            <Card
              bordered
              title={
                <span className="proto-head">
                  <Tag size="small" color="blue" type="light">HTTP</Tag>
                  <span className="proto-title">网页访问</span>
                </span>
              }
              headerExtraContent={
                <Tag size="small" color={status.running ? 'green' : 'grey'} type="light">
                  {status.running ? '运行中' : '未运行'}
                </Tag>
              }
            >
              <p className="proto-desc">
                浏览器打开即可上传、下载、在线预览与 ZIP 打包，支持登录与匿名上传限流。
              </p>
              <div className="addr">
                <span className="addr-label">本机地址</span>
                <div className="addr-line">
                  <code className="addr-text">{status.url || '-'}</code>
                  <Button size="small" theme="light" onClick={() => void copyText(status.url)}>复制</Button>
                </div>
              </div>
              {lan.length > 0 ? (
                <div className="addr">
                  <div className="addr-head">
                    <span className="addr-label">局域网地址</span>
                    {lan.length > 1 ? (
                      <Popover
                        trigger="click"
                        position="bottomLeft"
                        showArrow
                        content={
                          <div className="lan-popover">
                            {lan.map((address) => (
                              <div className="lan-popover-row" key={address}>
                                <code className="addr-text">{address}</code>
                                <Button size="small" theme="borderless" onClick={() => void copyText(address)}>
                                  复制
                                </Button>
                              </div>
                            ))}
                          </div>
                        }
                      >
                        <Button size="small" theme="borderless">共 {lan.length} 个</Button>
                      </Popover>
                    ) : null}
                  </div>
                  <div className="addr-line">
                    <code className="addr-text">{lan[0]}</code>
                    <Button size="small" theme="light" onClick={() => void copyText(lan[0])}>复制</Button>
                  </div>
                </div>
              ) : null}
              <div className="proto-meta">
                {status.running ? (
                  <Tag size="small" color={healthy ? 'green' : 'red'} type="light">
                    {healthy ? '健康检查通过' : '健康检查未通过'}
                  </Tag>
                ) : null}
                <span className="settings-hint">版本 {status.version || '-'}</span>
              </div>
              <Divider style={{ margin: '14px 0' }} />
              <Space>
                <Button size="small" type={status.running ? 'secondary' : 'primary'} loading={busy} onClick={() => void toggleService()}>
                  {status.running ? '停止服务' : '启动服务'}
                </Button>
                <Button size="small" loading={busy} disabled={!status.running} onClick={() => void restart()}>
                  重启
                </Button>
              </Space>
              {status.serverError ? (
                <div className="section-block">
                  <Banner type="danger" description={status.serverError} />
                </div>
              ) : null}
            </Card>

            <Card
              bordered
              title={
                <span className="proto-head">
                  <Tag size="small" color="cyan" type="light">DAV</Tag>
                  <span className="proto-title">WebDAV</span>
                </span>
              }
              headerExtraContent={
                <Switch size="small" checked={!!status.webdavEnabled} loading={busy} onChange={(checked) => void toggleWebdav(Boolean(checked))} />
              }
            >
              <p className="proto-desc">
                在 Windows 资源管理器或 macOS Finder 中映射为网络驱动器，直接像本地文件夹一样读写。
              </p>
              <div className="addr">
                <span className="addr-label">服务地址</span>
                <div className="addr-line">
                  <code className="addr-text">{webdavUrl}</code>
                  <Button size="small" theme="light" onClick={() => void copyText(webdavUrl)}>复制</Button>
                </div>
              </div>
              <div className="addr">
                <span className="addr-label">挂载路径</span>
                <div className="addr-line"><code className="addr-text">/dav</code></div>
              </div>
              <div className="proto-meta">
                <Tag size="small" color={status.webdavEnabled ? 'green' : 'grey'} type="light">
                  {status.webdavEnabled ? '已启用' : '已关闭'}
                </Tag>
                <span className="settings-hint">随 HTTP 服务一并启动</span>
              </div>
              <Divider style={{ margin: '14px 0' }} />
              <Button size="small" disabled={!status.webdavEnabled} onClick={() => void copyText(webdavUrl)}>
                复制挂载地址
              </Button>
            </Card>

            <Card
              bordered
              title={
                <span className="proto-head">
                  <Tag size="small" color="violet" type="light">SMB</Tag>
                  <span className="proto-title">SMB 共享</span>
                </span>
              }
              headerExtraContent={
                <Tag size="small" color={status.smbRunning ? 'green' : 'grey'} type="light">
                  {status.smbRunning ? '已共享' : '未共享'}
                </Tag>
              }
            >
              <p className="proto-desc">以 SMB2/3 协议共享存储目录，Windows 资源管理器输入地址即可匿名读写。</p>
              <div className="addr">
                <span className="addr-label">共享地址</span>
                <div className="addr-line">
                  <code className="addr-text">{smbUnc}</code>
                  <Button size="small" theme="light" onClick={() => void copyText(smbUnc)}>复制</Button>
                </div>
              </div>
              <div className="addr">
                <span className="addr-label">监听端口</span>
                <div className="addr-line">
                  <code className="addr-text">{status.smbPort}</code>
                  <span className="settings-hint">共享名 {status.smbShare}</span>
                </div>
              </div>
              <div className="proto-meta">
                <Tag size="small" color={status.smbEnabled ? 'green' : 'grey'} type="light">
                  {status.smbEnabled ? '已启用' : '已关闭'}
                </Tag>
                <span className="settings-hint">445 端口需管理员权限</span>
              </div>
              {status.smbError ? (
                <div className="section-block">
                  <Banner type="warning" description={status.smbError} />
                </div>
              ) : null}
              <Divider style={{ margin: '14px 0' }} />
              <Space>
                <Button size="small" loading={busy} onClick={() => void toggleSmb()}>
                  {status.smbRunning ? '停止共享' : '启动共享'}
                </Button>
                <Button size="small" disabled={!status.smbRunning} onClick={() => void api.openPath(smbUnc)}>
                  打开共享
                </Button>
              </Space>
            </Card>
          </div>

          <div className="card-grid-bottom">
            <Card bordered title="存储空间">
              <div className="metric-row">
                <div><span className="metric-label">已使用</span><strong>{formatBytes(stats.usedBytes)}</strong></div>
                <div><span className="metric-label">磁盘剩余</span><strong>{formatBytes(stats.freeBytes)}</strong></div>
              </div>
              <div className="addr">
                <span className="addr-label">存储目录</span>
                <div className="addr-line"><code className="addr-text">{stats.storageRoot || '-'}</code></div>
              </div>
              <div className="addr">
                <span className="addr-label">共享根目录</span>
                <div className="addr-line">
                  <code className="addr-text">{stats.shareRoot || '-'}</code>
                  <Button size="small" theme="light" onClick={() => void copyText(stats.shareRoot)}>复制</Button>
                </div>
              </div>
              <div className="section-block">
                <Button size="small" onClick={() => void api.openPath(stats.storageRoot)}>打开存储目录</Button>
              </div>
            </Card>

            <Card bordered title="扫码访问">
              <div className="qr-box">
                {qrImage ? (
                  <img src={qrImage} alt="访问二维码" />
                ) : (
                  <div className="qr-empty">服务启动后显示二维码</div>
                )}
                <code className="addr-text" style={{ textAlign: 'center' }}>{qrUrl || '-'}</code>
              </div>
              <p className="settings-hint" style={{ textAlign: 'center' }}>
                手机连接同一局域网后扫码即可访问。
              </p>
            </Card>

            <Card bordered title="当前策略">
              <div className="policy-grid">
                <div><span className="metric-label">匿名上传</span>{form.anonymousUpload ? '允许' : '关闭'}</div>
                <div><span className="metric-label">匿名限流</span>{form.anonymousUploadRatePerMinute} 次/分钟</div>
                <div><span className="metric-label">回收站保留</span>{form.trashRetentionDays} 天</div>
                <div><span className="metric-label">登录会话</span>{form.sessionTimeoutMinutes} 分钟</div>
                <div><span className="metric-label">单文件上限</span>{maxUploadMb} MB</div>
                <div><span className="metric-label">空间配额</span>{quotaMb > 0 ? `${quotaMb} MB` : '不限制'}</div>
              </div>
              <p className="settings-hint">修改策略请点击右上角「服务设置」。</p>
            </Card>
          </div>
        </div>
      </div>

      <Modal
        title="文件服务设置"
        visible={showSettings}
        width={720}
        okText="保存设置"
        cancelText="取消"
        confirmLoading={busy}
        onOk={() => void saveSettings()}
        onCancel={() => setShowSettings(false)}
      >
        <div className="settings-form">
          {row('站点名称', <Input value={form.siteName} onChange={(value) => update('siteName', String(value))} placeholder="Ferry" />)}
          {row('监听端口', <InputNumber value={form.port} min={1} max={65535} onChange={(value) => update('port', Number(value ?? 0))} style={{ width: 180 }} />, '默认 8109')}
          {row('绑定地址', <Input value={form.bindAddress} onChange={(value) => update('bindAddress', String(value))} placeholder="0.0.0.0" style={{ width: 220 }} />, '0.0.0.0 表示允许局域网访问')}
          {row(
            '管理网卡',
            <Select
              value={form.lanAddress}
              onChange={(value) => update('lanAddress', String(value ?? ''))}
              optionList={lanOptions}
              placeholder="自动选择"
              style={{ width: 320 }}
            />,
            '所选 IP 作为主局域网地址，用于二维码与共享地址'
          )}
          {row('存储目录', <Input value={form.storageRoot} onChange={(value) => update('storageRoot', String(value))} placeholder="默认在用户目录下" />)}
          {row('公开目录名', <Input value={form.publicFolder} onChange={(value) => update('publicFolder', String(value))} placeholder="共享" />)}
          {row('默认上传目录', <Input value={form.defaultUploadFolder} onChange={(value) => update('defaultUploadFolder', String(value))} placeholder="上传" />)}
          {row('匿名上传', <Switch checked={!!form.anonymousUpload} onChange={(checked) => update('anonymousUpload', Boolean(checked))} />, '关闭后需登录后上传')}
          {row('匿名限流', <InputNumber value={form.anonymousUploadRatePerMinute} min={1} max={120} onChange={(value) => update('anonymousUploadRatePerMinute', Number(value ?? 0))} style={{ width: 140 }} />, '每分钟上传次数')}
          {row('单文件上限', <InputNumber value={maxUploadMb} min={1} max={4096} onChange={(value) => setMaxUploadMb(Number(value ?? 0))} style={{ width: 140 }} />, 'MB')}
          {row('空间配额', <InputNumber value={quotaMb} min={0} max={1048576} onChange={(value) => setQuotaMb(Number(value ?? 0))} style={{ width: 160 }} />, 'MB，0 表示不限制')}
          {row('回收站保留', <InputNumber value={form.trashRetentionDays} min={1} max={365} onChange={(value) => update('trashRetentionDays', Number(value ?? 0))} style={{ width: 140 }} />, '天')}
          {row('登录会话超时', <InputNumber value={form.sessionTimeoutMinutes} min={5} max={1440} onChange={(value) => update('sessionTimeoutMinutes', Number(value ?? 0))} style={{ width: 140 }} />, '分钟')}
          {row('启用 WebDAV', <Switch checked={!!form.webdavEnabled} onChange={(checked) => update('webdavEnabled', Boolean(checked))} />, '挂载地址 /dav')}
          {row('启用 SMB 共享', <Switch checked={!!form.smbEnabled} onChange={(checked) => update('smbEnabled', Boolean(checked))} />, '445 端口需管理员权限')}
          {row('SMB 端口', <InputNumber value={form.smbPort} min={1} max={65535} onChange={(value) => update('smbPort', Number(value ?? 0))} style={{ width: 180 }} />, '默认 445')}
          {row('SMB 共享名', <Input value={form.smbShareName} onChange={(value) => update('smbShareName', String(value))} placeholder="Ferry" style={{ width: 220 }} />)}
          {row('外观主题', (
            <Select
              value={form.theme}
              optionList={[
                { label: '跟随系统', value: 'system' },
                { label: '浅色', value: 'light' },
                { label: '深色', value: 'dark' }
              ]}
              onChange={(value) => update('theme', String(value) as ThemeMode)}
              style={{ width: 180 }}
            />
          ))}
          {row('随系统启动', <Switch checked={!!form.startWithWindows} onChange={(checked) => update('startWithWindows', Boolean(checked))} />)}
          {row('关闭时最小化到托盘', <Switch checked={!!form.minimizeToTray} onChange={(checked) => update('minimizeToTray', Boolean(checked))} />)}
        </div>
      </Modal>
    </div>
  )
}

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
  Input,
  InputNumber,
  Modal,
  Popover,
  Select,
  Switch,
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
    <svg width="14" height="14" viewBox="0 0 10 10" fill="none" aria-hidden="true">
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

  const usedPct =
    stats.usedBytes + stats.freeBytes > 0
      ? Math.min(100, Math.round((stats.usedBytes / (stats.usedBytes + stats.freeBytes)) * 1000) / 10)
      : 0

  return (
    <div className="desktop">
      <header className="titlebar" onMouseDown={handleTitlebarMouseDown}>
        <div className="titlebar-drag">
          <img className="brand-logo" src={ferryIcon} alt="" />
          <span className="brand-name">飞递局域网文件服务</span>
          <span className="brand-ver">v{status.version || '-'}</span>
        </div>
        <div className="titlebar-actions">
          <Button size="small" type="primary" onClick={() => void api.openWeb()}>
            打开网页
          </Button>
          <Button
            size="small"
            onClick={() =>
              void Promise.all([
                loadSettings(),
                api.networkInterfaces().then(setInterfaces).catch(() => undefined)
              ]).then(([ok]) => ok && setShowSettings(true))
            }
          >
            服务设置
          </Button>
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
          <div className="card-grid">
            <section className="proto">
              <div className="proto-top">
                <span className="proto-badge">HTTP</span>
                <div className="proto-name">
                  <b>网页投递</b>
                  <small>BROWSER · 免安装</small>
                </div>
                <span className={`pill${status.running ? ' on' : ''}`}>
                  {status.running ? '运行中' : '未运行'}
                </span>
              </div>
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
                  <span className={`pill${healthy ? ' on' : ' warn'}`}>
                    {healthy ? '健康检查通过' : '健康检查未通过'}
                  </span>
                ) : null}
              </div>
              <div className="proto-actions">
                <Button size="small" type={status.running ? 'secondary' : 'primary'} loading={busy} onClick={() => void toggleService()}>
                  {status.running ? '停止服务' : '启动服务'}
                </Button>
                <Button size="small" loading={busy} disabled={!status.running} onClick={() => void restart()}>
                  重启
                </Button>
              </div>
              {status.serverError ? (
                <Banner type="danger" description={status.serverError} />
              ) : null}
            </section>

            <section className="proto">
              <div className="proto-top">
                <span className="proto-badge">DAV</span>
                <div className="proto-name">
                  <b>WebDAV 挂载</b>
                  <small>MOUNT · 资源管理器</small>
                </div>
                <Switch
                  className="proto-switch"
                  size="small"
                  checked={!!status.webdavEnabled}
                  loading={busy}
                  onChange={(checked) => void toggleWebdav(Boolean(checked))}
                />
              </div>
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
                <span className={`pill${status.webdavEnabled ? ' on' : ''}`}>
                  {status.webdavEnabled ? '已启用' : '已关闭'}
                </span>
                <span className="settings-hint">随 HTTP 服务一并启动</span>
              </div>
              <div className="proto-actions">
                <Button size="small" disabled={!status.webdavEnabled} onClick={() => void copyText(webdavUrl)}>
                  复制挂载地址
                </Button>
              </div>
            </section>

            <section className="proto">
              <div className="proto-top">
                <span className="proto-badge">SMB</span>
                <div className="proto-name">
                  <b>网络共享</b>
                  <small>SMB · 匿名访问</small>
                </div>
                <span className={`pill${status.smbRunning ? ' on' : ''}`}>
                  {status.smbRunning ? '已共享' : '未共享'}
                </span>
              </div>
              <div className="addr">
                <span className="addr-label">共享地址</span>
                <div className="addr-line">
                  <code className="addr-text">{smbUnc}</code>
                  <Button size="small" theme="light" onClick={() => void copyText(smbUnc)}>复制</Button>
                </div>
              </div>
              <div className="addr">
                <div className="addr-line">
                  <span className="addr-label">监听端口</span>
                  <code className="addr-text">{status.smbPort}</code>
                  <span className="settings-hint">共享名 {status.smbShare}</span>
                </div>
              </div>
              <div className="proto-meta">
                <span className={`pill${status.smbEnabled ? ' on' : ''}`}>
                  {status.smbEnabled ? '已启用' : '已关闭'}
                </span>
                <span className="settings-hint">445 端口需管理员权限</span>
              </div>
              {status.smbError ? (
                <Banner type="warning" description={status.smbError} />
              ) : null}
              <div className="proto-actions">
                <Button size="small" loading={busy} onClick={() => void toggleSmb()}>
                  {status.smbRunning ? '停止共享' : '启动共享'}
                </Button>
                <Button size="small" disabled={!status.smbRunning} onClick={() => void api.openPath(smbUnc)}>
                  打开共享
                </Button>
              </div>
            </section>
          </div>

          <div className="card-grid-bottom">
            <section className="panel-m ledger">
              <div className="panel-eyebrow">
                <span>存储台账</span>
                <span>STORAGE</span>
              </div>
              <div className="ledger-nums">
                <b>{formatBytes(stats.usedBytes)}</b>
                <span>已用 · 剩余 {formatBytes(stats.freeBytes)}</span>
              </div>
              <div className="ledger-bar"><i style={{ width: `${usedPct}%` }} /></div>
              <div className="addr">
                <span className="addr-label">存储目录</span>
                <div className="addr-line"><code className="addr-text">{stats.storageRoot || '-'}</code></div>
              </div>
              <div className="proto-actions">
                <Button size="small" onClick={() => void api.openPath(stats.storageRoot)}>打开存储目录</Button>
              </div>
            </section>

            <section className="panel-m fetch">
              <div className="panel-eyebrow">
                <span>取件码</span>
                <span>SCAN TO FETCH</span>
              </div>
              <div className="qr-wrap">
                {qrImage ? (
                  <img src={qrImage} alt="访问二维码" />
                ) : (
                  <div className="qr-empty-h">服务启动后显示二维码</div>
                )}
                <div className="qr-side">
                  <b>扫码取件</b>
                  <code>{qrUrl || '-'}</code>
                  <p>手机连同一 Wi-Fi，扫码直接打开网页。</p>
                </div>
              </div>
            </section>

            <section className="panel-m policy">
              <div className="panel-eyebrow">
                <span>投递规则</span>
                <span>POLICY</span>
              </div>
              <div className="rule-line"><span className="rl-k">匿名上传</span><span className="rl-v">{form.anonymousUpload ? '允许' : '关闭'}</span></div>
              <div className="rule-line"><span className="rl-k">匿名限流</span><span className="rl-v">{form.anonymousUploadRatePerMinute} 次/分钟</span></div>
              <div className="rule-line"><span className="rl-k">回收站保留</span><span className="rl-v">{form.trashRetentionDays} 天</span></div>
              <div className="rule-line"><span className="rl-k">登录会话</span><span className="rl-v">{form.sessionTimeoutMinutes} 分钟</span></div>
              <div className="rule-line"><span className="rl-k">单文件上限</span><span className="rl-v">{maxUploadMb} MB</span></div>
              <div className="rule-line"><span className="rl-k">空间配额</span><span className="rl-v">{quotaMb > 0 ? `${quotaMb} MB` : '不限制'}</span></div>
              <p className="panel-hint">修改策略请点击「服务设置」。</p>
            </section>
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

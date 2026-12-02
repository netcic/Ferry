import { useState } from 'react'
import { Input, Modal, Radio, RadioGroup, Toast } from '@douyinfe/semi-ui'
import { api } from '../lib/api'

export interface AuthModalsProps {
  loginVisible: boolean
  registerVisible: boolean
  /** 管理员尚未初始化密码时锁定为「仅密码」模式并追加确认密码。 */
  needSetup: boolean
  onLoginVisibleChange: (visible: boolean) => void
  onRegisterVisibleChange: (visible: boolean) => void
  /** 登录/初始化成功后由主壳刷新会话与文件列表。 */
  onAuthed: () => void
}

type LoginMode = 'admin' | 'user'

const notify = {
  success: (content: string) => Toast.success({ content }),
  error: (content: string) => Toast.error({ content })
}

const USERNAME_PATTERN = /^[A-Za-z0-9_-]{2,32}$/

/** 登录（管理员仅密码 / 用户名+密码，双模式）与注册弹窗；输入状态自持。 */
export default function AuthModals(props: AuthModalsProps) {
  const { loginVisible, registerVisible, needSetup } = props
  const [loginMode, setLoginMode] = useState<LoginMode>('admin')
  const [loginUsername, setLoginUsername] = useState('')
  const [loginPassword, setLoginPassword] = useState('')
  const [loginConfirm, setLoginConfirm] = useState('')
  const [regUsername, setRegUsername] = useState('')
  const [regPassword, setRegPassword] = useState('')
  const [regConfirm, setRegConfirm] = useState('')

  const closeLogin = () => {
    props.onLoginVisibleChange(false)
    setLoginUsername('')
    setLoginPassword('')
    setLoginConfirm('')
  }

  const closeRegister = () => {
    props.onRegisterVisibleChange(false)
    setRegUsername('')
    setRegPassword('')
    setRegConfirm('')
  }

  const submitLogin = async () => {
    const isSetup = needSetup
    if (!loginPassword) {
      notify.error('请输入密码')
      return
    }
    if (isSetup) {
      if (loginPassword !== loginConfirm) {
        notify.error('两次输入的密码不一致')
        return
      }
      const result = await api.authSetup(loginPassword)
      if (!result.ok) {
        notify.error(result.error || '设置失败，请稍后重试')
        return
      }
    } else {
      const username = loginMode === 'user' ? loginUsername.trim() : ''
      if (loginMode === 'user' && !username) {
        notify.error('请输入用户名')
        return
      }
      const result = await api.authLogin(username, loginPassword)
      if (!result.ok) {
        notify.error(result.error || '登录失败，请检查后重试')
        return
      }
    }
    closeLogin()
    notify.success(isSetup ? '管理员密码已设置' : loginMode === 'admin' ? '已登录管理员' : '已登录')
    props.onAuthed()
  }

  const submitRegister = async () => {
    const username = regUsername.trim()
    if (!username) {
      notify.error('请输入用户名')
      return
    }
    if (!USERNAME_PATTERN.test(username)) {
      notify.error('用户名需为 2–32 位字母、数字、下划线或中划线')
      return
    }
    if (regPassword.length < 8 || regPassword.length > 128) {
      notify.error('密码长度需为 8–128 个字符')
      return
    }
    if (regPassword !== regConfirm) {
      notify.error('两次输入的密码不一致')
      return
    }
    const result = await api.authRegister(username, regPassword)
    if (!result.ok) {
      notify.error(result.error || '注册失败，请稍后重试')
      return
    }
    closeRegister()
    notify.success('注册成功，请登录')
    setLoginMode('user')
    props.onLoginVisibleChange(true)
  }

  return (
    <>
      <Modal
        title={needSetup ? '初始化管理员密码' : '登录'}
        visible={loginVisible}
        okText={needSetup ? '设置并登录' : '登录'}
        cancelText="取消"
        onOk={() => void submitLogin()}
        onCancel={closeLogin}
      >
        {!needSetup ? (
          <RadioGroup
            type="button"
            buttonSize="small"
            value={loginMode}
            onChange={({ target }) => setLoginMode(String(target.value) as LoginMode)}
            style={{ marginBottom: 14 }}
          >
            <Radio value="admin">管理员登录（仅密码）</Radio>
            <Radio value="user">用户名登录</Radio>
          </RadioGroup>
        ) : null}
        {!needSetup && loginMode === 'user' ? (
          <div className="settings-row">
            <span className="settings-label">用户名</span>
            <div className="settings-control">
              <Input
                value={loginUsername}
                onChange={(value) => setLoginUsername(String(value))}
                placeholder="请输入用户名"
              />
            </div>
          </div>
        ) : null}
        <div className="settings-row">
          <span className="settings-label">密码</span>
          <div className="settings-control">
            <Input
              type="password"
              value={loginPassword}
              onChange={(value) => setLoginPassword(String(value))}
              placeholder={needSetup ? '请设置管理员密码' : '请输入密码'}
            />
          </div>
        </div>
        {needSetup ? (
          <div className="settings-row">
            <span className="settings-label">确认密码</span>
            <div className="settings-control">
              <Input
                type="password"
                value={loginConfirm}
                onChange={(value) => setLoginConfirm(String(value))}
                placeholder="再次输入密码"
              />
            </div>
          </div>
        ) : null}
        <p className="settings-hint">
          {needSetup
            ? '首次使用请在本机通过 127.0.0.1 打开本页设置管理员密码，长度 8–128 个字符；设置后所有设备共用该密码，连续输错 5 次会锁定 5 分钟。'
            : loginMode === 'admin'
              ? '仅凭管理员密码登录，可管理全部文件与用户账号。'
              : '使用注册的账号登录，登录后可使用仅本人与管理员可见的私有文件区。'}
        </p>
      </Modal>

      <Modal
        title="注册账号"
        visible={registerVisible}
        okText="注册"
        cancelText="取消"
        onOk={() => void submitRegister()}
        onCancel={closeRegister}
      >
        <div className="settings-row">
          <span className="settings-label">用户名</span>
          <div className="settings-control">
            <Input
              value={regUsername}
              onChange={(value) => setRegUsername(String(value))}
              placeholder="2–32 位字母、数字、下划线或中划线"
            />
          </div>
        </div>
        <div className="settings-row">
          <span className="settings-label">密码</span>
          <div className="settings-control">
            <Input
              type="password"
              value={regPassword}
              onChange={(value) => setRegPassword(String(value))}
              placeholder="长度 8–128 个字符"
            />
          </div>
        </div>
        <div className="settings-row">
          <span className="settings-label">确认密码</span>
          <div className="settings-control">
            <Input
              type="password"
              value={regConfirm}
              onChange={(value) => setRegConfirm(String(value))}
              placeholder="再次输入密码"
            />
          </div>
        </div>
        <p className="settings-hint">注册后使用该账号登录，即可拥有仅本人与管理员可见的私有文件区。</p>
      </Modal>
    </>
  )
}

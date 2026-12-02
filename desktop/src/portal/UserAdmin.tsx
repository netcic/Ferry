import { useCallback, useEffect, useState } from 'react'
import { Button, Input, Modal, Popconfirm, Space, Table, Tag, Toast } from '@douyinfe/semi-ui'
import { api, formatTime } from '../lib/api'
import type { UserSummary } from '../lib/types'

export interface UserAdminProps {
  /** 跳转到浏览该用户的私有区。 */
  onBrowse: (username: string) => void
  /** 用户数据变更后通知主壳（如刷新日志）。 */
  onChanged: () => void
}

const notify = {
  success: (content: string) => Toast.success({ content }),
  error: (content: string) => Toast.error({ content })
}

const USERNAME_PATTERN = /^[A-Za-z0-9_-]{2,32}$/

const passwordInvalid = (value: string): boolean => value.length < 8 || value.length > 128

/** 用户管理：表格 + 新建 / 重置密码 / 停用启用 / 删除（仅管理员可见）。 */
export default function UserAdmin({ onBrowse, onChanged }: UserAdminProps) {
  const [users, setUsers] = useState<UserSummary[]>([])
  const [loading, setLoading] = useState(false)
  const [createVisible, setCreateVisible] = useState(false)
  const [newName, setNewName] = useState('')
  const [newPassword, setNewPassword] = useState('')
  const [newConfirm, setNewConfirm] = useState('')
  const [resetTarget, setResetTarget] = useState<UserSummary | null>(null)
  const [resetPassword, setResetPassword] = useState('')
  const [resetConfirm, setResetConfirm] = useState('')

  const loadUsers = useCallback(async () => {
    setLoading(true)
    try {
      setUsers(await api.userList())
    } finally {
      setLoading(false)
    }
  }, [])

  useEffect(() => {
    void loadUsers()
  }, [loadUsers])

  const closeCreate = () => {
    setCreateVisible(false)
    setNewName('')
    setNewPassword('')
    setNewConfirm('')
  }

  const submitCreate = async () => {
    const username = newName.trim()
    if (!USERNAME_PATTERN.test(username)) {
      notify.error('用户名需为 2–32 位字母、数字、下划线或中划线')
      return
    }
    if (passwordInvalid(newPassword)) {
      notify.error('密码长度需为 8–128 个字符')
      return
    }
    if (newPassword !== newConfirm) {
      notify.error('两次输入的密码不一致')
      return
    }
    const result = await api.userCreate(username, newPassword)
    if (!result.ok) {
      notify.error(result.error || '创建用户失败')
      return
    }
    notify.success(`已创建用户 ${username}`)
    closeCreate()
    await loadUsers()
    onChanged()
  }

  const closeReset = () => {
    setResetTarget(null)
    setResetPassword('')
    setResetConfirm('')
  }

  const submitReset = async () => {
    if (!resetTarget) return
    if (passwordInvalid(resetPassword)) {
      notify.error('密码长度需为 8–128 个字符')
      return
    }
    if (resetPassword !== resetConfirm) {
      notify.error('两次输入的密码不一致')
      return
    }
    const result = await api.userResetPassword(resetTarget.username, resetPassword)
    if (!result.ok) {
      notify.error(result.error || '重置密码失败')
      return
    }
    notify.success(`已重置 ${resetTarget.username} 的密码，该用户需重新登录`)
    closeReset()
    await loadUsers()
    onChanged()
  }

  const toggleEnabled = async (user: UserSummary) => {
    const result = await api.userSetEnabled(user.username, !user.enabled)
    if (!result.ok) {
      notify.error(result.error || '操作失败')
      return
    }
    notify.success(user.enabled ? `已停用 ${user.username}` : `已启用 ${user.username}`)
    await loadUsers()
    onChanged()
  }

  const deleteUser = async (user: UserSummary) => {
    const result = await api.userDelete(user.username)
    if (!result.ok) {
      notify.error(result.error || '删除用户失败')
      return
    }
    notify.success(`已删除用户 ${user.username}，其私有区文件已移入回收站`)
    await loadUsers()
    onChanged()
  }

  const columns = [
    {
      title: '用户名',
      dataIndex: 'username',
      render: (text: unknown) => <strong>{String(text ?? '')}</strong>
    },
    {
      title: '状态',
      dataIndex: 'enabled',
      width: 96,
      render: (text: unknown) => {
        const enabled = Boolean(text)
        return (
          <Tag size="small" color={enabled ? 'green' : 'grey'} type="light">
            {enabled ? '启用' : '停用'}
          </Tag>
        )
      }
    },
    {
      title: '创建时间',
      dataIndex: 'createdAt',
      width: 180,
      ellipsis: true,
      render: (text: unknown) => (
        <span className="settings-hint cell-nowrap">{formatTime(text)}</span>
      )
    },
    {
      title: '操作',
      dataIndex: 'username',
      width: 300,
      render: (_text: unknown, record: UserSummary) => (
        <Space>
          <Button size="small" theme="borderless" onClick={() => onBrowse(record.username)}>
            浏览文件
          </Button>
          <Button
            size="small"
            theme="borderless"
            onClick={() => {
              setResetTarget(record)
              setResetPassword('')
              setResetConfirm('')
            }}
          >
            重置密码
          </Button>
          <Button size="small" theme="borderless" onClick={() => void toggleEnabled(record)}>
            {record.enabled ? '停用' : '启用'}
          </Button>
          <Popconfirm
            title="确认删除该用户？"
            content="该用户的私有区文件将移入回收站，且该用户会立即下线。"
            okText="删除"
            cancelText="取消"
            okButtonProps={{ type: 'danger' }}
            onConfirm={() => void deleteUser(record)}
          >
            <Button size="small" theme="borderless" type="danger">
              删除
            </Button>
          </Popconfirm>
        </Space>
      )
    }
  ]

  return (
    <>
      <div className="portal-toolbar">
        <div className="portal-page-head">
          <h2>用户管理</h2>
          <p>管理局域网用户账号；每位用户拥有仅本人与管理员可见的私有文件区。</p>
        </div>
        <Button size="small" type="primary" onClick={() => setCreateVisible(true)}>
          新建用户
        </Button>
      </div>

      <Table
        columns={columns}
        dataSource={users}
        pagination={false}
        rowKey="username"
        size="small"
        loading={loading}
      />

      <Modal
        title="新建用户"
        visible={createVisible}
        okText="创建"
        cancelText="取消"
        onOk={() => void submitCreate()}
        onCancel={closeCreate}
      >
        <div className="settings-row">
          <span className="settings-label">用户名</span>
          <div className="settings-control">
            <Input
              value={newName}
              onChange={(value) => setNewName(String(value))}
              placeholder="2–32 位字母、数字、下划线或中划线"
            />
          </div>
        </div>
        <div className="settings-row">
          <span className="settings-label">密码</span>
          <div className="settings-control">
            <Input
              type="password"
              value={newPassword}
              onChange={(value) => setNewPassword(String(value))}
              placeholder="长度 8–128 个字符"
            />
          </div>
        </div>
        <div className="settings-row">
          <span className="settings-label">确认密码</span>
          <div className="settings-control">
            <Input
              type="password"
              value={newConfirm}
              onChange={(value) => setNewConfirm(String(value))}
              placeholder="再次输入密码"
            />
          </div>
        </div>
        <p className="settings-hint">创建后把用户名和密码告知对方，用户登录后即可使用私有文件区。</p>
      </Modal>

      <Modal
        title={resetTarget ? `重置密码：${resetTarget.username}` : '重置密码'}
        visible={resetTarget !== null}
        okText="重置"
        cancelText="取消"
        onOk={() => void submitReset()}
        onCancel={closeReset}
      >
        <div className="settings-row">
          <span className="settings-label">新密码</span>
          <div className="settings-control">
            <Input
              type="password"
              value={resetPassword}
              onChange={(value) => setResetPassword(String(value))}
              placeholder="长度 8–128 个字符"
            />
          </div>
        </div>
        <div className="settings-row">
          <span className="settings-label">确认密码</span>
          <div className="settings-control">
            <Input
              type="password"
              value={resetConfirm}
              onChange={(value) => setResetConfirm(String(value))}
              placeholder="再次输入密码"
            />
          </div>
        </div>
        <p className="settings-hint">重置后该用户的所有登录会话会立即失效，需用新密码重新登录。</p>
      </Modal>
    </>
  )
}

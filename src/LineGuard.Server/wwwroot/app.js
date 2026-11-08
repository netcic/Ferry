(() => {
  'use strict';

  const $ = (selector, root = document) => root.querySelector(selector);
  const $$ = (selector, root = document) => Array.from(root.querySelectorAll(selector));

  const state = {
    info: null,
    me: null,
    admin: false,
    csrf: null,
    requiresSetup: false,
    path: '',
    entries: [],
    selection: new Set(),
    tab: 'files',
    search: ''
  };

  const FOLDER_SVG = '<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 6.5A2.5 2.5 0 0 1 5.5 4h4.2l1.7 2H19a2.5 2.5 0 0 1 2.5 2.5v8A2.5 2.5 0 0 1 19 19H5.5A2.5 2.5 0 0 1 3 16.5v-10Z"/></svg>';

  const ICONS = {
    download: '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M9 3v8.1l-3-3-1.1 1.1L10 15.2l5.1-6-1.1-1.1-3 3V3H9ZM4 16.5V17h12v-1.5H4Z"/></svg>',
    preview: '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M10 4c4.4 0 7.7 3.4 8.8 5.3a1.6 1.6 0 0 1 0 1.4C17.7 12.6 14.4 16 10 16S2.3 12.6 1.2 10.7a1.6 1.6 0 0 1 0-1.4C2.3 7.4 5.6 4 10 4Zm0 2.2a3.8 3.8 0 1 0 0 7.6 3.8 3.8 0 0 0 0-7.6Zm0 1.9a1.9 1.9 0 1 1 0 3.8 1.9 1.9 0 0 1 0-3.8Z"/></svg>',
    rename: '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="m13.7 2.6 3.7 3.7-8.9 8.9-4.4.7.7-4.4 8.9-8.9Zm0 2.8-7.6 7.6-.3 1.6 1.6-.3L15 7.1l-1.3-1.7Z"/></svg>',
    move: '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M3 5.5A2.5 2.5 0 0 1 5.5 3h3l1.5 2H16a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H4.5A1.5 1.5 0 0 1 3 15.5v-10Zm9 1.2v2.1H8v2.4h4v2.1l3.5-3.3L12 6.7Z"/></svg>',
    trash: '<svg viewBox="0 0 20 20" aria-hidden="true"><path d="M7 2h6l.5 1H17v1.5H3V3h3.5L7 2Zm-2 4h10l-.6 11.2A1.6 1.6 0 0 1 12.8 18H7.2a1.6 1.6 0 0 1-1.6-1.8L5 6Zm3 2v7h1.5V8H8Zm3 0v7h1.5V8h-1.5Z"/></svg>'
  };

  const IMAGE_EXT = new Set(['jpg', 'jpeg', 'png', 'gif', 'webp', 'bmp', 'ico', 'avif']);
  const VIDEO_EXT = new Set(['mp4', 'm4v', 'webm', 'ogv', 'mov', 'mkv']);
  const AUDIO_EXT = new Set(['mp3', 'wav', 'ogg', 'flac', 'm4a', 'aac']);
  const ARCHIVE_EXT = new Set(['zip', '7z', 'rar', 'gz', 'tar', 'xz']);
  const DOC_EXT = new Set(['pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx']);
  const CODE_EXT = new Set(['js', 'ts', 'json', 'html', 'css', 'cs', 'py', 'go', 'rs', 'java', 'sh', 'ps1', 'xml', 'yml', 'yaml', 'ini']);

  const dateFormatter = new Intl.DateTimeFormat('zh-CN', {
    year: 'numeric', month: '2-digit', day: '2-digit',
    hour: '2-digit', minute: '2-digit', hour12: false
  });

  const fileList = $('#fileList');
  const emptyState = $('#empty');
  const uploadPanel = $('#uploadPanel');
  const uploadItems = $('#uploadItems');

  const uploadQueue = [];
  let activeUploads = 0;
  let refreshTimer = null;
  let promptResolve = null;
  let confirmResolve = null;
  let toastTimer = null;

  init();

  function init() {
    applyTheme();
    bindEvents();

    (async () => {
      try {
        await refreshInfo();
        await refreshMe();
        await loadFiles('');
      } catch (error) {
        toast(error.message || '无法连接服务', true);
      }
    })();

    setInterval(() => {
      refreshInfo().catch(() => {});
    }, 60000);
  }

  function applyTheme() {
    const stored = localStorage.getItem('lg-theme');
    if (stored === 'light' || stored === 'dark') {
      document.documentElement.dataset.theme = stored;
    }
  }

  function toggleTheme() {
    const current = document.documentElement.dataset.theme ||
      (window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light');
    const next = current === 'dark' ? 'light' : 'dark';
    document.documentElement.dataset.theme = next;
    localStorage.setItem('lg-theme', next);
  }

  function bindEvents() {
    $('#themeBtn').addEventListener('click', toggleTheme);
    $('#adminBtn').addEventListener('click', () => (state.admin ? logout() : openLogin()));
    $('#uploadBtn').addEventListener('click', pickFiles);
    $('#newFolderBtn').addEventListener('click', createFolder);
    $('#search').addEventListener('input', (event) => {
      state.search = event.target.value.trim().toLowerCase();
      renderFiles();
    });

    $('#clearSelection').addEventListener('click', clearSelection);
    $('#zipSelected').addEventListener('click', downloadSelection);
    $('#deleteSelected').addEventListener('click', deleteSelection);
    $('#closeUpload').addEventListener('click', () => { uploadPanel.hidden = true; });

    $('#breadcrumbs').addEventListener('click', (event) => {
      const button = event.target.closest('[data-path]');
      if (button) {
        navigate(button.dataset.path);
      }
    });

    fileList.addEventListener('click', (event) => {
      const actionButton = event.target.closest('[data-action]');
      if (actionButton) {
        const row = actionButton.closest('.file-row');
        handleAction(actionButton.dataset.action, row.dataset.path);
        return;
      }

      const openButton = event.target.closest('[data-open]');
      if (openButton) {
        const row = openButton.closest('.file-row');
        openEntry(row.dataset.path);
      }
    });

    fileList.addEventListener('change', (event) => {
      const checkbox = event.target.closest('.check');
      if (!checkbox) {
        return;
      }

      const row = checkbox.closest('.file-row');
      toggleSelection(row.dataset.path, checkbox.checked);
    });

    $$('.tab').forEach((tab) => {
      tab.addEventListener('click', () => switchTab(tab.dataset.tab));
    });

    $('#clearTrashBtn').addEventListener('click', clearTrash);
    $('#refreshAuditBtn').addEventListener('click', () => loadAudit().catch((error) => toast(error.message, true)));

    document.addEventListener('click', (event) => {
      const closeButton = event.target.closest('[data-close]');
      if (closeButton) {
        closeButton.closest('dialog')?.close();
      }
    });

    $('#loginForm').addEventListener('submit', submitLogin);
    $('#promptForm').addEventListener('submit', (event) => {
      event.preventDefault();
      const value = $('#promptInput').value.trim();
      if (!value) {
        $('#promptInput').focus();
        return;
      }

      finishPrompt(value);
    });

    $('#confirmSubmit').addEventListener('click', () => finishConfirm(true));

    $('#promptDialog').addEventListener('close', () => {
      if (promptResolve) {
        promptResolve(null);
        promptResolve = null;
      }
    });

    $('#confirmDialog').addEventListener('close', () => {
      if (confirmResolve) {
        confirmResolve(false);
        confirmResolve = null;
      }
    });

    let dragDepth = 0;
    window.addEventListener('dragenter', (event) => {
      if (!event.dataTransfer?.types?.includes('Files')) {
        return;
      }
      dragDepth++;
      document.body.classList.add('dragging');
    });

    window.addEventListener('dragleave', () => {
      dragDepth = Math.max(0, dragDepth - 1);
      if (dragDepth === 0) {
        document.body.classList.remove('dragging');
      }
    });

    window.addEventListener('dragover', (event) => {
      if (event.dataTransfer?.types?.includes('Files')) {
        event.preventDefault();
      }
    });

    window.addEventListener('drop', (event) => {
      if (!event.dataTransfer?.files?.length) {
        return;
      }
      event.preventDefault();
      dragDepth = 0;
      document.body.classList.remove('dragging');
      enqueueUploads(Array.from(event.dataTransfer.files));
    });
  }

  async function refreshInfo() {
    const info = await api('/api/system/info');
    state.info = info;
    state.requiresSetup = Boolean(info.requiresSetup);

    $('#siteName').textContent = info.siteName || 'LineGuard';
    $('#versionPill').textContent = `v${info.version || '0.1.0'}`;

    const url = (info.lanUrls && info.lanUrls[0]) || info.localUrl;
    $('#statusUrl').textContent = `访问地址 ${url}`;
    $('#statusUrl').title = [...(info.lanUrls || []), info.localUrl].filter(Boolean).join('\n');

    $('#statusStats').textContent = `已用 ${formatSize(info.usedBytes)} · 可用 ${formatSize(info.freeBytes)}`;
    $('#statusAnon').textContent = info.anonymousUpload
      ? `允许匿名上传 · 单文件上限 ${formatSize(info.maxUploadBytes)}`
      : '仅管理员可上传';
  }

  async function refreshMe() {
    const me = await api('/api/auth/me');
    state.me = me;
    state.admin = Boolean(me.authenticated);
    state.csrf = state.admin ? me.csrf : null;
    state.requiresSetup = !me.configured;

    $('#adminBtn').textContent = state.admin ? '退出登录' : '管理员登录';
    $('#newFolderBtn').hidden = !state.admin;
    $('#deleteSelected').hidden = !state.admin;

    const trashTab = $('.tab[data-tab="trash"]');
    const auditTab = $('.tab[data-tab="audit"]');
    trashTab.hidden = !state.admin;
    auditTab.hidden = !state.admin;

    if (!state.admin && state.tab !== 'files') {
      switchTab('files');
    }
  }

  async function loadFiles(path) {
    state.path = path || '';
    const data = await api(`/api/files?path=${encodeURIComponent(state.path)}`);
    state.path = data.path || '';
    state.entries = data.entries || [];
    clearSelection();
    renderBreadcrumbs(data.parent);
    renderFiles();
    switchTab('files');
  }

  function navigate(path) {
    state.search = '';
    $('#search').value = '';
    loadFiles(path).catch((error) => toast(error.message, true));
  }

  function openEntry(path) {
    const entry = findEntry(path);
    if (!entry) {
      return;
    }

    if (entry.isDirectory) {
      navigate(entry.path);
    } else {
      openPreview(entry);
    }
  }

  function renderBreadcrumbs() {
    const container = $('#breadcrumbs');
    container.replaceChildren();

    const rootButton = document.createElement('button');
    rootButton.className = 'crumb' + (state.path === '' ? ' current' : '');
    rootButton.textContent = '共享';
    rootButton.dataset.path = '';
    container.append(rootButton);

    const segments = state.path ? state.path.split('/') : [];
    segments.forEach((segment, index) => {
      const separator = document.createElement('span');
      separator.className = 'crumb-sep';
      separator.textContent = '/';
      container.append(separator);

      const button = document.createElement('button');
      const path = segments.slice(0, index + 1).join('/');
      button.className = 'crumb' + (index === segments.length - 1 ? ' current' : '');
      button.textContent = segment;
      button.dataset.path = path;
      container.append(button);
    });
  }

  function renderFiles() {
    fileList.replaceChildren();
    const query = state.search;
    const entries = query
      ? state.entries.filter((entry) => entry.name.toLowerCase().includes(query))
      : state.entries;

    for (const entry of entries) {
      fileList.append(createRow(entry));
    }

    if (entries.length === 0) {
      emptyState.hidden = false;
      emptyState.querySelector('h2').textContent = query ? '没有匹配的文件' : '这个文件夹是空的';
      emptyState.querySelector('p').textContent = query ? '换个关键词试试。' : '上传文件，或把文件拖到窗口中。';
    } else {
      emptyState.hidden = true;
    }

    updateSelectionBar();
  }

  function createRow(entry) {
    const row = document.createElement('div');
    row.className = 'file-row';
    row.dataset.path = entry.path;

    const checkWrap = document.createElement('span');
    const check = document.createElement('input');
    check.type = 'checkbox';
    check.className = 'check';
    check.title = '选择';
    check.setAttribute('aria-label', `选择 ${entry.name}`);
    checkWrap.append(check);

    const badge = createBadge(entry);

    const name = document.createElement('button');
    name.type = 'button';
    name.className = 'file-name';
    name.dataset.open = '';
    name.textContent = entry.name;
    name.title = entry.name;

    const date = document.createElement('span');
    date.className = 'meta date';
    date.textContent = formatDate(entry.modified);

    const size = document.createElement('span');
    size.className = 'meta size';
    size.textContent = entry.isDirectory ? '—' : formatSize(entry.size);

    const actions = document.createElement('div');
    actions.className = 'row-actions';

    if (!entry.isDirectory) {
      const previewButton = iconAction('preview', '预览', ICONS.preview);
      previewButton.classList.add('preview-action');
      actions.append(previewButton);
    }

    actions.append(iconAction('download', '下载', ICONS.download));

    if (state.admin) {
      actions.append(iconAction('rename', '重命名', ICONS.rename));
      actions.append(iconAction('move', '移动', ICONS.move));
      actions.append(iconAction('delete', '删除', ICONS.trash));
    }

    row.append(checkWrap, badge, name, date, size, actions);
    return row;
  }

  function createBadge(entry) {
    const badge = document.createElement('span');
    if (entry.isDirectory) {
      badge.className = 'file-badge folder';
      badge.innerHTML = FOLDER_SVG;
      return badge;
    }

    badge.className = 'file-badge ' + kindOf(entry.name);
    badge.textContent = extensionLabel(entry.name);
    return badge;
  }

  function iconAction(action, title, icon) {
    const button = document.createElement('button');
    button.type = 'button';
    button.className = 'icon-btn';
    button.dataset.action = action;
    button.title = title;
    button.setAttribute('aria-label', title);
    button.innerHTML = icon;
    return button;
  }

  function kindOf(name) {
    const extension = name.split('.').pop().toLowerCase();
    if (IMAGE_EXT.has(extension)) return 'image';
    if (VIDEO_EXT.has(extension)) return 'video';
    if (AUDIO_EXT.has(extension)) return 'audio';
    if (ARCHIVE_EXT.has(extension)) return 'archive';
    if (DOC_EXT.has(extension)) return 'doc';
    if (CODE_EXT.has(extension)) return 'code';
    return '';
  }

  function extensionLabel(name) {
    const parts = name.split('.');
    if (parts.length < 2) {
      return 'FILE';
    }
    return parts.pop().slice(0, 4).toUpperCase();
  }

  function findEntry(path) {
    return state.entries.find((entry) => entry.path === path);
  }

  function toggleSelection(path, checked) {
    if (checked) {
      state.selection.add(path);
    } else {
      state.selection.delete(path);
    }

    const row = fileList.querySelector(`.file-row[data-path="${cssEscape(path)}"]`);
    if (row) {
      row.classList.toggle('selected', checked);
    }

    updateSelectionBar();
  }

  function clearSelection() {
    state.selection.clear();
    $$('.file-row', fileList).forEach((row) => {
      row.classList.remove('selected');
      const check = row.querySelector('.check');
      if (check) {
        check.checked = false;
      }
    });
    updateSelectionBar();
  }

  function updateSelectionBar() {
    const count = state.selection.size;
    $('#selectionBar').hidden = count === 0;
    $('#selectionText').textContent = `已选择 ${count} 项`;
  }

  function cssEscape(value) {
    if (window.CSS && CSS.escape) {
      return CSS.escape(value);
    }
    return value.replace(/["\\]/g, '\\$&');
  }

  async function handleAction(action, path) {
    const entry = findEntry(path);
    if (!entry) {
      return;
    }

    try {
      if (action === 'download') {
        downloadEntry(path);
      } else if (action === 'preview') {
        openPreview(entry);
      } else if (action === 'rename') {
        await renameEntry(entry);
      } else if (action === 'move') {
        await moveEntry(entry);
      } else if (action === 'delete') {
        await deleteEntry(entry);
      }
    } catch (error) {
      toast(error.message, true);
      if (error.status === 401) {
        await refreshMe().catch(() => {});
      }
    }
  }

  function downloadEntry(path) {
    window.location.href = `/api/files/download?path=${encodeURIComponent(path)}`;
  }

  async function renameEntry(entry) {
    const name = await promptDialog({
      title: '重命名',
      label: '新名称',
      value: entry.name,
      confirmText: '重命名'
    });

    if (!name) {
      return;
    }

    await apiJson('/api/files/rename', 'POST', { path: entry.path, name });
    await afterMutation();
    toast('已重命名');
  }

  async function moveEntry(entry) {
    const parent = entry.path.includes('/') ? entry.path.slice(0, entry.path.lastIndexOf('/')) : '';
    const target = await promptDialog({
      title: '移动到',
      label: '目标目录（相对共享根，留空表示根目录）',
      value: parent,
      confirmText: '移动'
    });

    if (target === null) {
      return;
    }

    await apiJson('/api/files/move', 'POST', { path: entry.path, target });
    await afterMutation();
    toast('已移动');
  }

  async function deleteEntry(entry) {
    const ok = await confirmDialog({
      title: '移到回收站',
      message: `“${entry.name}”将被移到回收站，可在回收站中恢复。`,
      confirmText: '删除'
    });

    if (!ok) {
      return;
    }

    await apiJson('/api/files/delete', 'POST', { paths: [entry.path] });
    await afterMutation();
    toast('已移到回收站');
  }

  async function deleteSelection() {
    const paths = Array.from(state.selection);
    if (paths.length === 0) {
      return;
    }

    const ok = await confirmDialog({
      title: '批量删除',
      message: `将选中的 ${paths.length} 项移到回收站？`,
      confirmText: '删除'
    });

    if (!ok) {
      return;
    }

    await apiJson('/api/files/delete', 'POST', { paths });
    clearSelection();
    await afterMutation();
    toast('已移到回收站');
  }

  function downloadSelection() {
    const paths = Array.from(state.selection);
    if (paths.length === 0) {
      return;
    }

    const params = new URLSearchParams();
    paths.forEach((path) => params.append('path', path));
    window.location.href = `/api/files/zip?${params.toString()}`;
  }

  async function createFolder() {
    const name = await promptDialog({
      title: '新建文件夹',
      label: '文件夹名称',
      value: '',
      confirmText: '创建'
    });

    if (!name) {
      return;
    }

    await apiJson('/api/files/folder', 'POST', { path: state.path, name });
    await afterMutation();
    toast('文件夹已创建');
  }

  async function afterMutation() {
    await loadFiles(state.path);
    await refreshInfo().catch(() => {});
  }

  function scheduleRefresh() {
    clearTimeout(refreshTimer);
    refreshTimer = setTimeout(() => {
      loadFiles(state.path).catch(() => {});
      refreshInfo().catch(() => {});
    }, 500);
  }

  function pickFiles() {
    const input = document.createElement('input');
    input.type = 'file';
    input.multiple = true;
    input.style.display = 'none';
    document.body.append(input);
    input.addEventListener('change', () => {
      enqueueUploads(Array.from(input.files || []));
      input.remove();
    });
    input.click();
  }

  function enqueueUploads(files) {
    const selected = files.filter((file) => file.size > 0 || file.name);
    if (selected.length === 0) {
      return;
    }

    for (const file of selected) {
      const item = {
        id: Math.random().toString(36).slice(2),
        file,
        dir: state.path,
        progress: 0,
        status: 'waiting',
        error: null,
        element: null
      };
      uploadQueue.push(item);
      renderQueueItem(item);
    }

    uploadPanel.hidden = false;
    pumpUploads();
  }

  function pumpUploads() {
    while (activeUploads < 2) {
      const next = uploadQueue.find((item) => item.status === 'waiting');
      if (!next) {
        break;
      }
      startUpload(next);
    }
  }

  function startUpload(item) {
    activeUploads++;
    item.status = 'uploading';
    updateQueueItem(item);

    const form = new FormData();
    form.append('path', item.dir);
    form.append('file', item.file, item.file.name);

    const xhr = new XMLHttpRequest();
    xhr.open('POST', '/api/files/upload');
    if (state.admin && state.csrf) {
      xhr.setRequestHeader('X-LG-CSRF', state.csrf);
    }

    xhr.upload.addEventListener('progress', (event) => {
      if (event.lengthComputable) {
        item.progress = event.loaded / event.total;
        updateQueueItem(item);
      }
    });

    xhr.addEventListener('load', () => {
      activeUploads--;

      if (xhr.status >= 200 && xhr.status < 300) {
        item.status = 'done';
        item.progress = 1;
      } else {
        item.status = 'error';
        item.error = parseError(xhr);
      }

      updateQueueItem(item);
      pumpUploads();
      scheduleRefresh();

      if (xhr.status === 401) {
        refreshMe().catch(() => {});
      }
    });

    xhr.addEventListener('error', () => {
      activeUploads--;
      item.status = 'error';
      item.error = '网络错误';
      updateQueueItem(item);
      pumpUploads();
    });

    xhr.send(form);
  }

  function parseError(xhr) {
    try {
      const data = JSON.parse(xhr.responseText);
      if (data && data.error) {
        return data.error;
      }
    } catch (error) {
      // 忽略非 JSON 响应。
    }
    return `上传失败 (${xhr.status})`;
  }

  function renderQueueItem(item) {
    const element = document.createElement('div');
    element.className = 'upload-item';
    element.dataset.id = item.id;
    element.innerHTML = `
      <div class="upload-item-top">
        <span class="upload-name"></span>
        <span class="upload-status"></span>
      </div>
      <div class="progress"><i></i></div>`;
    element.querySelector('.upload-name').textContent = item.file.name;
    uploadItems.append(element);
    item.element = element;
    updateQueueItem(item);
  }

  function updateQueueItem(item) {
    if (!item.element) {
      return;
    }

    const bar = item.element.querySelector('.progress > i');
    const status = item.element.querySelector('.upload-status');
    bar.style.width = `${Math.round(item.progress * 100)}%`;
    item.element.classList.toggle('error', item.status === 'error');
    item.element.classList.toggle('done', item.status === 'done');

    if (item.status === 'waiting') {
      status.textContent = '等待';
    } else if (item.status === 'uploading') {
      status.textContent = `${Math.round(item.progress * 100)}% · ${formatSize(item.file.size)}`;
    } else if (item.status === 'done') {
      status.textContent = '完成';
    } else {
      status.textContent = item.error || '失败';
      status.title = item.error || '';
    }
  }

  function openPreview(entry) {
    const mime = entry.mime || '';
    const url = `/api/files/preview?path=${encodeURIComponent(entry.path)}`;
    const body = $('#previewBody');
    body.replaceChildren();
    $('#previewTitle').textContent = entry.name;
    $('#previewDownload').href = `/api/files/download?path=${encodeURIComponent(entry.path)}`;

    const note = (text) => {
      const div = document.createElement('div');
      div.className = 'preview-note';
      div.textContent = text;
      body.append(div);
    };

    if (mime.startsWith('image/') && mime !== 'image/svg+xml') {
      const img = document.createElement('img');
      img.src = url;
      img.alt = entry.name;
      body.append(img);
    } else if (mime.startsWith('video/')) {
      const video = document.createElement('video');
      video.src = url;
      video.controls = true;
      body.append(video);
    } else if (mime.startsWith('audio/')) {
      const audio = document.createElement('audio');
      audio.src = url;
      audio.controls = true;
      body.append(audio);
    } else if (mime === 'application/pdf') {
      const frame = document.createElement('iframe');
      frame.src = url;
      frame.title = entry.name;
      body.append(frame);
    } else if (mime === 'text/plain') {
      const pre = document.createElement('pre');
      pre.textContent = '正在加载…';
      body.append(pre);
      fetch(url, { credentials: 'same-origin' })
        .then((response) => {
          if (!response.ok) {
            throw new Error('读取失败');
          }

          return response.text();
        })
        .then((text) => {
          pre.textContent = text.slice(0, 1024 * 1024);
        })
        .catch(() => {
          pre.textContent = '无法读取文件内容';
        });
    } else {
      note('该类型不支持在线预览，请下载后查看。');
    }

    $('#previewDialog').showModal();
  }

  function openLogin() {
    state.requiresSetup = state.requiresSetup || Boolean(state.info?.requiresSetup);
    $('#loginTitle').textContent = state.requiresSetup ? '初始化管理员' : '管理员登录';
    $('#loginHint').textContent = state.requiresSetup
      ? '首次使用需要设置管理员密码。为安全起见，请在主机上通过 http://127.0.0.1 完成初始化。'
      : '登录后可新建文件夹、重命名、移动与删除文件。';
    $('#confirmRow').hidden = !state.requiresSetup;
    $('#password').value = '';
    $('#password2').value = '';
    $('#loginSubmit').textContent = state.requiresSetup ? '创建并登录' : '登录';
    $('#loginHint').classList.remove('error-text');
    $('#loginDialog').showModal();
    setTimeout(() => $('#password').focus(), 60);
  }

  async function submitLogin(event) {
    event.preventDefault();
    const password = $('#password').value;
    const confirmation = $('#password2').value;
    const hint = $('#loginHint');

    if (!password) {
      hint.textContent = '请输入密码';
      return;
    }

    if (state.requiresSetup && password !== confirmation) {
      hint.textContent = '两次输入的密码不一致';
      return;
    }

    if (state.requiresSetup && password.length < 8) {
      hint.textContent = '密码至少 8 个字符';
      return;
    }

    const submit = $('#loginSubmit');
    submit.disabled = true;

    try {
      if (state.requiresSetup) {
        await apiJson('/api/auth/setup', 'POST', { password });
      }

      const data = await apiJson('/api/auth/login', 'POST', { password });
      state.csrf = data.csrf;
      state.admin = true;
      $('#loginDialog').close();
      await refreshMe();
      await refreshInfo();
      await loadFiles(state.path);
      toast('已登录管理员');
    } catch (error) {
      hint.textContent = error.message;
      if (error.status === 409 && state.requiresSetup) {
        await refreshInfo().catch(() => {});
      }
    } finally {
      submit.disabled = false;
    }
  }

  async function logout() {
    try {
      await apiJson('/api/auth/logout', 'POST');
    } catch (error) {
      // 会话已失效时忽略。
    }

    state.admin = false;
    state.csrf = null;
    await refreshMe();
    await refreshInfo().catch(() => {});
    switchTab('files');
    toast('已退出登录');
  }

  function switchTab(tab) {
    if (tab !== 'files' && !state.admin) {
      return;
    }

    state.tab = tab;
    $$('.tab').forEach((button) => button.classList.toggle('active', button.dataset.tab === tab));
    $('#view-files').hidden = tab !== 'files';
    $('#view-trash').hidden = tab !== 'trash';
    $('#view-audit').hidden = tab !== 'audit';

    if (tab === 'trash') {
      loadTrash().catch((error) => toast(error.message, true));
    } else if (tab === 'audit') {
      loadAudit().catch((error) => toast(error.message, true));
    }
  }

  async function loadTrash() {
    const data = await api('/api/trash');
    const list = $('#trashList');
    list.replaceChildren();
    const items = data.items || [];
    $('#trashEmpty').hidden = items.length > 0;

    for (const item of items) {
      list.append(createTrashItem(item));
    }
  }

  function createTrashItem(item) {
    const row = document.createElement('div');
    row.className = 'trash-item';

    const badge = document.createElement('span');
    if (item.isDirectory) {
      badge.className = 'file-badge folder';
      badge.innerHTML = FOLDER_SVG;
    } else {
      const name = item.originalPath.split('/').pop();
      badge.className = 'file-badge ' + kindOf(name);
      badge.textContent = extensionLabel(name);
    }

    const main = document.createElement('div');
    main.className = 'trash-main';
    const title = document.createElement('strong');
    title.textContent = item.originalPath;
    const meta = document.createElement('span');
    meta.textContent = `${formatDate(item.deletedAt)} · ${item.isDirectory ? '文件夹' : formatSize(item.size)}`;
    main.append(title, meta);

    const actions = document.createElement('div');
    actions.className = 'trash-actions';

    const restore = document.createElement('button');
    restore.className = 'btn small';
    restore.textContent = '恢复';
    restore.addEventListener('click', async () => {
      try {
        await apiJson('/api/trash/restore', 'POST', { id: item.id });
        await loadTrash();
        toast('已恢复');
      } catch (error) {
        toast(error.message, true);
      }
    });

    const purge = document.createElement('button');
    purge.className = 'btn small danger';
    purge.textContent = '彻底删除';
    purge.addEventListener('click', async () => {
      const ok = await confirmDialog({
        title: '彻底删除',
        message: `“${item.originalPath}”将被永久删除，无法恢复。`,
        confirmText: '彻底删除'
      });

      if (!ok) {
        return;
      }

      try {
        await apiJson('/api/trash/purge', 'POST', { id: item.id });
        await loadTrash();
        toast('已彻底删除');
      } catch (error) {
        toast(error.message, true);
      }
    });

    actions.append(restore, purge);
    row.append(badge, main, actions);
    return row;
  }

  async function clearTrash() {
    const ok = await confirmDialog({
      title: '清空回收站',
      message: '回收站中的所有内容将被永久删除，无法恢复。',
      confirmText: '清空'
    });

    if (!ok) {
      return;
    }

    try {
      const data = await apiJson('/api/trash/clear', 'POST');
      await loadTrash();
      toast(`已清空 ${data.count || 0} 项`);
    } catch (error) {
      toast(error.message, true);
    }
  }

  async function loadAudit() {
    const data = await api('/api/audit?limit=200');
    const list = $('#auditList');
    list.replaceChildren();
    const entries = data.entries || [];

    if (entries.length === 0) {
      const empty = document.createElement('div');
      empty.className = 'empty';
      empty.textContent = '暂无日志';
      list.append(empty);
      return;
    }

    for (const entry of entries) {
      const row = document.createElement('div');
      row.className = 'audit-item';

      const time = document.createElement('span');
      time.className = 'time';
      time.textContent = formatDate(entry.time);

      const action = document.createElement('span');
      action.className = 'action';
      action.textContent = actionLabel(entry.action);

      const target = document.createElement('span');
      target.className = 'target';
      target.textContent = entry.target || '—';
      target.title = entry.target || '';

      const result = document.createElement('span');
      result.className = 'result ' + (entry.result === 'success' ? 'success' : 'fail');
      result.textContent = resultLabel(entry.result);

      const ip = document.createElement('span');
      ip.className = 'ip';
      ip.textContent = entry.ip || '—';

      row.append(time, action, target, result, ip);
      list.append(row);
    }
  }

  function actionLabel(action) {
    const map = {
      upload: '上传',
      delete: '删除',
      mkdir: '新建目录',
      rename: '重命名',
      move: '移动',
      login: '登录',
      logout: '退出',
      setup: '初始化',
      restore: '恢复',
      purge: '彻底删除',
      'purge-all': '清空回收站'
    };
    return map[action] || action;
  }

  function resultLabel(result) {
    const map = {
      success: '成功',
      fail: '失败',
      invalid: '密码错误',
      locked: '已锁定',
      ratelimited: '被限流'
    };
    return map[result] || result;
  }

  async function promptDialog({ title, label, value, confirmText }) {
    $('#promptTitle').textContent = title;
    $('#promptLabel').textContent = label;
    $('#promptSubmit').textContent = confirmText || '确定';
    $('#promptInput').value = value || '';
    $('#promptDialog').showModal();

    setTimeout(() => {
      const input = $('#promptInput');
      input.focus();
      input.select();
    }, 60);

    return new Promise((resolve) => {
      promptResolve = resolve;
    });
  }

  function finishPrompt(value) {
    const resolve = promptResolve;
    promptResolve = null;
    $('#promptDialog').close();
    resolve?.(value);
  }

  function confirmDialog({ title, message, confirmText }) {
    $('#confirmTitle').textContent = title || '确认操作';
    $('#confirmMessage').textContent = message || '';
    $('#confirmSubmit').textContent = confirmText || '确定';
    $('#confirmDialog').showModal();

    return new Promise((resolve) => {
      confirmResolve = resolve;
    });
  }

  function finishConfirm(value) {
    const resolve = confirmResolve;
    confirmResolve = null;
    $('#confirmDialog').close();
    resolve?.(value);
  }

  function toast(message, isError = false) {
    const element = $('#toast');
    element.textContent = message;
    element.className = 'toast' + (isError ? ' error' : '');
    element.hidden = false;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => {
      element.hidden = true;
    }, 3500);
  }

  function formatSize(bytes) {
    const value = Number(bytes);
    if (!Number.isFinite(value) || value < 0) {
      return '—';
    }

    if (value < 1024) {
      return `${value} B`;
    }

    const units = ['KB', 'MB', 'GB', 'TB'];
    let size = value / 1024;
    let index = 0;
    while (size >= 1024 && index < units.length - 1) {
      size /= 1024;
      index++;
    }

    return `${size.toFixed(size >= 10 ? 0 : 1)} ${units[index]}`;
  }

  function formatDate(value) {
    if (!value) {
      return '—';
    }

    const date = new Date(value);
    if (Number.isNaN(date.getTime())) {
      return '—';
    }

    return dateFormatter.format(date);
  }

  function api(url, options = {}) {
    return fetch(url, {
      credentials: 'same-origin',
      ...options
    }).then(async (response) => {
      const contentType = response.headers.get('content-type') || '';
      let data = null;
      if (contentType.includes('application/json')) {
        try {
          data = await response.json();
        } catch (error) {
          data = null;
        }
      }

      if (!response.ok) {
        const message = (data && data.error) || `请求失败 (${response.status})`;
        const error = new Error(message);
        error.status = response.status;
        throw error;
      }

      return data;
    });
  }

  function apiJson(url, method, body) {
    const headers = { 'Content-Type': 'application/json' };
    if (state.csrf) {
      headers['X-LG-CSRF'] = state.csrf;
    }

    return api(url, {
      method,
      headers,
      body: body === undefined ? undefined : JSON.stringify(body)
    });
  }
})();

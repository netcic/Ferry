using System.Runtime.InteropServices;
using Microsoft.UI.Xaml;
using WinRT.Interop;

namespace LineGuard.App;

/// <summary>
/// 基于 Win32 Shell_NotifyIcon 的系统托盘实现。
/// WinUI 3 没有内置托盘 API，这里通过窗口子类化接收托盘回调消息。
/// </summary>
public sealed class TrayService : IDisposable
{
    private const int IdOpen = 1001;
    private const int IdOpenWeb = 1002;
    private const int IdExit = 1003;

    private static readonly UIntPtr SubclassId = new(0x4C47);

    private IntPtr _hwnd;
    private IntPtr _icon;
    private bool _ownsIcon;
    private uint _taskbarCreatedMessage;
    private string _toolTip = "LineGuard";
    private NativeMethods.SUBCLASSPROC? _subclassProc;
    private bool _disposed;

    public event EventHandler? OpenRequested;
    public event EventHandler? OpenWebRequested;
    public event EventHandler? ExitRequested;

    public bool IsActive { get; private set; }

    public void Initialize(Window window, string toolTip)
    {
        _hwnd = WindowNative.GetWindowHandle(window);
        if (_hwnd == IntPtr.Zero)
        {
            return;
        }

        _icon = LoadAppIcon(out _ownsIcon);
        _taskbarCreatedMessage = NativeMethods.RegisterWindowMessage("TaskbarCreated");

        _subclassProc = WndProc;
        if (!NativeMethods.SetWindowSubclass(_hwnd, _subclassProc, SubclassId, UIntPtr.Zero))
        {
            return;
        }

        _toolTip = toolTip;
        AddIcon(toolTip);
        IsActive = true;
    }

    public void SetToolTip(string toolTip)
    {
        if (!IsActive)
        {
            return;
        }

        _toolTip = toolTip;
        var data = CreateIconData(toolTip);
        data.uFlags = NativeMethods.NIF_TIP;
        NativeMethods.Shell_NotifyIcon(NativeMethods.NIM_MODIFY, ref data);
    }

    private void AddIcon(string toolTip)
    {
        var data = CreateIconData(toolTip);
        NativeMethods.Shell_NotifyIcon(NativeMethods.NIM_ADD, ref data);
    }

    private NativeMethods.NOTIFYICONDATAW CreateIconData(string toolTip)
    {
        return new NativeMethods.NOTIFYICONDATAW
        {
            cbSize = Marshal.SizeOf<NativeMethods.NOTIFYICONDATAW>(),
            hWnd = _hwnd,
            uID = (uint)SubclassId,
            uFlags = NativeMethods.NIF_MESSAGE | NativeMethods.NIF_ICON | NativeMethods.NIF_TIP,
            uCallbackMessage = NativeMethods.WM_TRAYICON,
            hIcon = _icon,
            szTip = toolTip
        };
    }

    private static IntPtr LoadAppIcon(out bool ownsIcon)
    {
        ownsIcon = false;
        var path = Environment.ProcessPath;
        if (!string.IsNullOrEmpty(path))
        {
            var large = new IntPtr[1];
            var small = new IntPtr[1];
            if (NativeMethods.ExtractIconEx(path, 0, large, small, 1) > 0 && small[0] != IntPtr.Zero)
            {
                ownsIcon = true;
                if (large[0] != IntPtr.Zero)
                {
                    NativeMethods.DestroyIcon(large[0]);
                }

                return small[0];
            }
        }

        return NativeMethods.LoadIcon(IntPtr.Zero, NativeMethods.IDI_APPLICATION);
    }

    private IntPtr WndProc(IntPtr hWnd, uint message, IntPtr wParam, IntPtr lParam, UIntPtr uIdSubclass, UIntPtr dwRefData)
    {
        if (message == NativeMethods.WM_TRAYICON)
        {
            var mouse = lParam.ToInt32() & 0xFFFF;
            if (mouse == NativeMethods.WM_LBUTTONDBLCLK)
            {
                OpenRequested?.Invoke(this, EventArgs.Empty);
                return IntPtr.Zero;
            }

            if (mouse == NativeMethods.WM_RBUTTONUP)
            {
                ShowContextMenu();
                return IntPtr.Zero;
            }
        }
        else if (message == _taskbarCreatedMessage)
        {
            // 资源管理器重启后需要重建托盘图标。
            AddIcon(_toolTip);
        }

        return NativeMethods.DefSubclassProc(hWnd, message, wParam, lParam);
    }

    private void ShowContextMenu()
    {
        var menu = NativeMethods.CreatePopupMenu();
        if (menu == IntPtr.Zero)
        {
            return;
        }

        try
        {
            NativeMethods.AppendMenu(menu, NativeMethods.MF_STRING, IdOpen, "打开主界面");
            NativeMethods.AppendMenu(menu, NativeMethods.MF_STRING, IdOpenWeb, "打开网页");
            NativeMethods.AppendMenu(menu, NativeMethods.MF_SEPARATOR, 0, string.Empty);
            NativeMethods.AppendMenu(menu, NativeMethods.MF_STRING, IdExit, "退出");

            NativeMethods.GetCursorPos(out var point);

            // 必须先置前台，菜单才能在外部点击时正常关闭。
            NativeMethods.SetForegroundWindow(_hwnd);
            var command = NativeMethods.TrackPopupMenuEx(
                menu,
                NativeMethods.TPM_RETURNCMD | NativeMethods.TPM_NONOTIFY,
                point.X,
                point.Y,
                _hwnd,
                IntPtr.Zero);
            NativeMethods.PostMessage(_hwnd, NativeMethods.WM_NULL, IntPtr.Zero, IntPtr.Zero);

            switch (command)
            {
                case IdOpen:
                    OpenRequested?.Invoke(this, EventArgs.Empty);
                    break;
                case IdOpenWeb:
                    OpenWebRequested?.Invoke(this, EventArgs.Empty);
                    break;
                case IdExit:
                    ExitRequested?.Invoke(this, EventArgs.Empty);
                    break;
            }
        }
        finally
        {
            NativeMethods.DestroyMenu(menu);
        }
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;

        if (IsActive)
        {
            var data = new NativeMethods.NOTIFYICONDATAW
            {
                cbSize = Marshal.SizeOf<NativeMethods.NOTIFYICONDATAW>(),
                hWnd = _hwnd,
                uID = (uint)SubclassId
            };
            NativeMethods.Shell_NotifyIcon(NativeMethods.NIM_DELETE, ref data);
            IsActive = false;
        }

        if (_hwnd != IntPtr.Zero && _subclassProc is not null)
        {
            NativeMethods.RemoveWindowSubclass(_hwnd, _subclassProc, SubclassId);
        }

        if (_ownsIcon && _icon != IntPtr.Zero)
        {
            NativeMethods.DestroyIcon(_icon);
            _icon = IntPtr.Zero;
        }
    }

    private static class NativeMethods
    {
        public const int WM_NULL = 0x0000;
        public const int WM_LBUTTONDBLCLK = 0x0203;
        public const int WM_RBUTTONUP = 0x0205;
        public const int WM_APP = 0x8000;
        public const int WM_TRAYICON = WM_APP + 1;

        public const uint NIM_ADD = 0x0;
        public const uint NIM_MODIFY = 0x1;
        public const uint NIM_DELETE = 0x2;

        public const uint NIF_MESSAGE = 0x1;
        public const uint NIF_ICON = 0x2;
        public const uint NIF_TIP = 0x4;

        public const uint MF_STRING = 0x0;
        public const uint MF_SEPARATOR = 0x800;

        public const uint TPM_RETURNCMD = 0x100;
        public const uint TPM_NONOTIFY = 0x80;

        public const int IDI_APPLICATION = 32512;

        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        public struct NOTIFYICONDATAW
        {
            public int cbSize;
            public IntPtr hWnd;
            public uint uID;
            public uint uFlags;
            public uint uCallbackMessage;
            public IntPtr hIcon;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)]
            public string szTip;
            public uint dwState;
            public uint dwStateMask;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)]
            public string szInfo;
            public uint uTimeoutOrVersion;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)]
            public string szInfoTitle;
            public uint dwInfoFlags;
            public Guid guidItem;
            public IntPtr hBalloonIcon;
        }

        [StructLayout(LayoutKind.Sequential)]
        public struct POINT
        {
            public int X;
            public int Y;
        }

        public delegate IntPtr SUBCLASSPROC(IntPtr hWnd, uint uMsg, IntPtr wParam, IntPtr lParam, UIntPtr uIdSubclass, UIntPtr dwRefData);

        [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool Shell_NotifyIcon(uint dwMessage, ref NOTIFYICONDATAW lpData);

        [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
        public static extern uint ExtractIconEx(string lpszFile, int nIconIndex, IntPtr[]? phiconLarge, IntPtr[]? phiconSmall, uint nIcons);

        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        public static extern IntPtr LoadIcon(IntPtr hInstance, int lpIconName);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool DestroyIcon(IntPtr hIcon);

        [DllImport("user32.dll")]
        public static extern IntPtr CreatePopupMenu();

        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool AppendMenu(IntPtr hMenu, uint uFlags, nint uIDNewItem, string lpNewItem);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool DestroyMenu(IntPtr hMenu);

        [DllImport("user32.dll")]
        public static extern int TrackPopupMenuEx(IntPtr hMenu, uint uFlags, int x, int y, IntPtr hwnd, IntPtr lptpm);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool GetCursorPos(out POINT lpPoint);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool SetForegroundWindow(IntPtr hWnd);

        [DllImport("user32.dll", CharSet = CharSet.Unicode)]
        public static extern uint RegisterWindowMessage(string lpString);

        [DllImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool PostMessage(IntPtr hWnd, uint msg, IntPtr wParam, IntPtr lParam);

        [DllImport("comctl32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool SetWindowSubclass(IntPtr hWnd, SUBCLASSPROC pfnSubclass, UIntPtr uIdSubclass, UIntPtr dwRefData);

        [DllImport("comctl32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        public static extern bool RemoveWindowSubclass(IntPtr hWnd, SUBCLASSPROC pfnSubclass, UIntPtr uIdSubclass);

        [DllImport("comctl32.dll")]
        public static extern IntPtr DefSubclassProc(IntPtr hWnd, uint uMsg, IntPtr wParam, IntPtr lParam);
    }
}

using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.WindowsRuntime;
using LineGuard.Core;
using LineGuard.Server;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Controls.Primitives;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Animation;
using Microsoft.UI.Xaml.Media.Imaging;
using QRCoder;
using Windows.ApplicationModel.DataTransfer;
using Windows.Graphics;
using Windows.System;

namespace LineGuard.App;

public sealed partial class MainWindow : Window
{
    private readonly LineGuardHost _host;
    private readonly TrayService _tray = new();
    private bool _closed;
    private bool _exitStarted;
    private bool _syncingSettings;
    private string? _qrUrl;
    private bool _firewallKnown;
    private Storyboard? _busyPulse;

    public MainWindow(LineGuardHost host)
    {
        _host = host;
        InitializeComponent();

        Title = $"LineGuard · {ProductVersion}";
        AppWindow.Resize(new SizeInt32(1120, 840));
        if (AppWindow.Presenter is OverlappedPresenter presenter)
        {
            // 限制最小尺寸，避免窗口过窄时卡片内按钮与地址被挤压截断。
            presenter.PreferredMinimumWidth = 960;
            presenter.PreferredMinimumHeight = 640;
        }
        SetWindowIcon();

        _tray.Initialize(this, Title);
        _tray.OpenRequested += (_, _) => ShowFromTray();
        _tray.OpenWebRequested += async (_, _) => await OpenWebAsync();
        _tray.ExitRequested += (_, _) => RequestExit();

        RootGrid.ActualThemeChanged += (_, _) => UpdateUi();
        _host.StateChanged += OnHostStateChanged;
        AppWindow.Closing += OnAppWindowClosing;
        Closed += OnWindowClosed;

        UpdateUi();
    }

    public void ShowFromTray()
    {
        if (_closed)
        {
            return;
        }

        AppWindow.Show();
        Activate();
    }

    public void ShowStartupError(string message)
    {
        ErrorBar.Title = "启动失败";
        ErrorBar.Message = message;
        ErrorBar.IsOpen = true;
    }

    // 解包（非 MSIX）应用的窗口图标不会自动使用 exe 内嵌图标，需用 WM_SETICON 显式设置。
    private void SetWindowIcon()
    {
        var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(this);
        var path = Environment.ProcessPath;
        if (hwnd == IntPtr.Zero || string.IsNullOrEmpty(path))
        {
            return;
        }

        var large = new IntPtr[1];
        var small = new IntPtr[1];
        if (ExtractIconEx(path, 0, large, small, 1) == 0)
        {
            return;
        }

        // 图标句柄随窗口生命周期存续，无需主动销毁。
        if (large[0] != IntPtr.Zero)
        {
            SendMessage(hwnd, WM_SETICON, new IntPtr(1), large[0]);
        }

        if (small[0] != IntPtr.Zero)
        {
            SendMessage(hwnd, WM_SETICON, new IntPtr(0), small[0]);
        }
    }

    private const int WM_SETICON = 0x0080;

    [DllImport("shell32.dll", CharSet = CharSet.Unicode)]
    private static extern uint ExtractIconEx(string lpszFile, int nIconIndex, IntPtr[] phiconLarge, IntPtr[] phiconSmall, uint nIcons);

    [DllImport("user32.dll")]
    private static extern IntPtr SendMessage(IntPtr hWnd, int msg, IntPtr wParam, IntPtr lParam);

    // 侧栏目前只有一个菜单项，点击后保持选中，避免出现无选中项的状态。
    private void OnSidebarNavClick(object sender, RoutedEventArgs e)
    {
        if (sender is ToggleButton button)
        {
            button.IsChecked = true;
        }
    }

    private void OnHostStateChanged(object? sender, EventArgs e)
    {
        if (_closed)
        {
            return;
        }

        if (DispatcherQueue.HasThreadAccess)
        {
            UpdateUi();
        }
        else
        {
            DispatcherQueue.TryEnqueue(UpdateUi);
        }
    }

    private void UpdateUi()
    {
        if (_closed)
        {
            return;
        }

        var settings = _host.Settings;
        var status = _host.Status;
        var running = status == HostStatus.Running;
        var busy = status is HostStatus.Starting or HostStatus.Stopping;

        PortText.Text = settings.Port.ToString();

        var (statusText, detail, accent) = status switch
        {
            HostStatus.Running => ("运行中", "局域网设备已经可以访问，无需登录即可浏览、下载与上传。", ThemeBrush("SuccessBrush")),
            HostStatus.Starting => ("启动中", "正在启动本地服务，请稍候。", ThemeBrush("TextSecondary")),
            HostStatus.Stopping => ("停止中", "正在停止本地服务，请稍候。", ThemeBrush("TextSecondary")),
            HostStatus.Faulted => ("启动失败", _host.LastError ?? "服务未能启动，请检查端口占用与存储目录权限。", ThemeBrush("DangerBrush")),
            _ => ("已停止", "服务当前未运行，局域网设备无法访问。", ThemeBrush("TextSecondary"))
        };

        StatusText.Text = statusText;
        StatusDetail.Text = detail;

        if (accent is not null)
        {
            StatusDot.Fill = accent;
            StatusText.Foreground = accent;
        }

        SetBusyPulse(busy);

        StartStopButton.Content = running ? "停止服务" : "启动服务";
        StartStopButton.IsEnabled = !busy;
        OpenWebButton.IsEnabled = running;
        CopyAddressButton.IsEnabled = running;

        FirstRunCard.Visibility = _host.Auth.IsConfigured ? Visibility.Collapsed : Visibility.Visible;

        StorageText.Text = settings.StorageRoot;
        PermissionText.Text = settings.AnonymousUpload
            ? $"允许匿名上传到公开区（{settings.PublicFolder}）的任意已存在目录；新建、改名、移动与删除仅限管理员。"
            : "匿名上传已关闭，仅管理员登录后可上传文件。";

        _syncingSettings = true;
        try
        {
            AutoStartSwitch.IsOn = settings.StartWithWindows;
            PortBox.Value = settings.Port;
            StorageBox.Text = settings.StorageRoot;
        }
        finally
        {
            _syncingSettings = false;
        }

        UpdateAddressList(running);
        UpdateQrCode(running);
        UpdateFirewallBar(running);

        if (status == HostStatus.Faulted)
        {
            ErrorBar.Title = "服务启动失败";
            ErrorBar.Message = _host.LastError ?? "未知错误";
            ErrorBar.IsOpen = true;
        }
        else if (status == HostStatus.Running)
        {
            ErrorBar.IsOpen = false;
        }
    }

    private void UpdateAddressList(bool running)
    {
        AddressList.Children.Clear();

        if (!running)
        {
            AddressList.Children.Add(CreateText("服务未运行时没有可用地址。", "TextSecondary"));
            return;
        }

        AddAddress("本机", _host.LocalUrl);
        foreach (var url in _host.LanUrls)
        {
            AddAddress("局域网", url);
        }

        if (_host.LanUrls.Count == 0)
        {
            AddressList.Children.Add(CreateText("未检测到局域网 IPv4 地址，请检查网络连接。", "TextSecondary"));
        }
    }

    private void UpdateQrCode(bool running)
    {
        var url = running ? _host.LanUrls.FirstOrDefault() : null;

        if (url is null)
        {
            _qrUrl = null;
            QrImage.Source = null;
            QrPanel.Visibility = Visibility.Collapsed;
            return;
        }

        QrPanel.Visibility = Visibility.Visible;

        if (string.Equals(url, _qrUrl, StringComparison.Ordinal))
        {
            return;
        }

        _qrUrl = url;
        _ = RenderQrCodeAsync(url);
    }

    private async Task RenderQrCodeAsync(string url)
    {
        try
        {
            using var generator = new QRCodeGenerator();
            using var data = generator.CreateQrCode(url, QRCodeGenerator.ECCLevel.Q);
            var pngCode = new PngByteQRCode(data);
            var bytes = pngCode.GetGraphic(8);

            var image = new BitmapImage();
            using var stream = new MemoryStream(bytes);
            await image.SetSourceAsync(stream.AsRandomAccessStream());

            // 等待解码期间地址可能已变化，过期结果直接丢弃。
            if (!_closed && string.Equals(_qrUrl, url, StringComparison.Ordinal))
            {
                QrImage.Source = image;
            }
        }
        catch (Exception)
        {
            QrPanel.Visibility = Visibility.Collapsed;
        }
    }

    private void UpdateFirewallBar(bool running)
    {
        if (!running)
        {
            FirewallBar.IsOpen = false;
            _firewallKnown = false;
            return;
        }

        if (_firewallKnown)
        {
            return;
        }

        _firewallKnown = true;
        _ = CheckFirewallAsync();
    }

    private void SetBusyPulse(bool enable)
    {
        if (enable)
        {
            if (_busyPulse is not null)
            {
                return;
            }

            var storyboard = new Storyboard();
            var animation = new DoubleAnimation
            {
                From = 1.0,
                To = 0.2,
                Duration = new Duration(TimeSpan.FromMilliseconds(650)),
                AutoReverse = true,
                RepeatBehavior = RepeatBehavior.Forever,
                EasingFunction = new SineEase { EasingMode = EasingMode.EaseInOut }
            };
            Storyboard.SetTarget(animation, StatusDot);
            Storyboard.SetTargetProperty(animation, nameof(UIElement.Opacity));
            storyboard.Children.Add(animation);

            storyboard.Begin();
            _busyPulse = storyboard;
        }
        else
        {
            _busyPulse?.Stop();
            _busyPulse = null;
            StatusDot.Opacity = 1;
        }
    }

    private async Task CheckFirewallAsync()
    {
        var port = _host.Settings.Port;
        var ruleExists = await Task.Run(() => FirewallService.RuleExists(port));

        if (!_closed && _firewallKnown)
        {
            FirewallBar.IsOpen = !ruleExists;
        }
    }

    private async void OnAddFirewallRuleClick(object sender, RoutedEventArgs e)
    {
        FirewallFixButton.IsEnabled = false;
        try
        {
            if (await FirewallService.AddRuleAsync(_host.Settings.Port))
            {
                FirewallBar.IsOpen = false;
            }
        }
        finally
        {
            FirewallFixButton.IsEnabled = true;
        }
    }

    private void AddAddress(string label, string url)
    {
        var row = new StackPanel { Spacing = 2 };

        row.Children.Add(CreateText(label, "TextSecondary"));

        var link = new TextBlock
        {
            Text = url,
            FontFamily = new FontFamily("Cascadia Code, Consolas, monospace"),
            FontSize = 12,
            IsTextSelectionEnabled = true,
            TextWrapping = TextWrapping.Wrap
        };

        if (ThemeBrush("TextPrimary") is { } foreground)
        {
            link.Foreground = foreground;
        }

        row.Children.Add(link);
        AddressList.Children.Add(row);
    }

    private TextBlock CreateText(string text, string brushKey)
    {
        var block = new TextBlock
        {
            Text = text,
            FontSize = 12,
            TextWrapping = TextWrapping.Wrap,
            Foreground = ThemeBrush(brushKey)
        };

        return block;
    }

    private Brush? ThemeBrush(string key)
    {
        var themeKey = RootGrid.ActualTheme == ElementTheme.Dark ? "Dark" : "Light";
        if (Application.Current.Resources.ThemeDictionaries.TryGetValue(themeKey, out var dictionary)
            && dictionary is ResourceDictionary resources
            && resources.TryGetValue(key, out var value))
        {
            return value as Brush;
        }

        return null;
    }

    private static string ProductVersion =>
        typeof(App).Assembly.GetName().Version is { } version
            ? $"{version.Major}.{version.Minor}.{version.Build}"
            : "0.1.0";

    private async void OnStartStopClick(object sender, RoutedEventArgs e)
    {
        StartStopButton.IsEnabled = false;
        OpenWebButton.IsEnabled = false;

        try
        {
            if (_host.IsRunning)
            {
                await _host.StopAsync();
            }
            else
            {
                await _host.StartAsync();
            }
        }
        finally
        {
            UpdateUi();
        }
    }

    private async void OnOpenWebClick(object sender, RoutedEventArgs e)
    {
        await OpenWebAsync();
    }

    private async Task OpenWebAsync()
    {
        if (!_host.IsRunning)
        {
            await _host.StartAsync();
        }

        if (_host.IsRunning)
        {
            await Launcher.LaunchUriAsync(new Uri(_host.LocalUrl));
        }
    }

    private void OnCopyAddressClick(object sender, RoutedEventArgs e)
    {
        if (!_host.IsRunning)
        {
            return;
        }

        var address = _host.LanUrls.FirstOrDefault() ?? _host.LocalUrl;

        var package = new DataPackage();
        package.SetText(address);
        Clipboard.SetContent(package);
        Clipboard.Flush();

        CopyAddressButton.Content = "已复制";
        ResetCopyButtonLater();
    }

    private async void ResetCopyButtonLater()
    {
        var senderButton = CopyAddressButton;
        await Task.Delay(1500);
        if (!_closed)
        {
            senderButton.Content = "复制地址";
        }
    }

    private void OnOpenStorageClick(object sender, RoutedEventArgs e)
    {
        OpenInExplorer(_host.Settings.PublicRootPath);
    }

    private void OnOpenConfigClick(object sender, RoutedEventArgs e)
    {
        OpenInExplorer(AppPaths.ConfigDirectory);
    }

    private static void OpenInExplorer(string path)
    {
        try
        {
            Directory.CreateDirectory(path);
            Process.Start(new ProcessStartInfo(path) { UseShellExecute = true });
        }
        catch (Exception)
        {
            // 资源管理器不可用时静默忽略，避免打断桌面端操作。
        }
    }

    private async void OnAutoStartToggled(object sender, RoutedEventArgs e)
    {
        if (_syncingSettings)
        {
            return;
        }

        var enabled = AutoStartSwitch.IsOn;
        _host.Settings.StartWithWindows = enabled;
        AutoStartService.Apply(enabled);
        await _host.SaveSettingsAsync();
    }

    private async void OnBrowseStorageClick(object sender, RoutedEventArgs e)
    {
        var picker = new Windows.Storage.Pickers.FolderPicker();
        picker.FileTypeFilter.Add("*");
        WinRT.Interop.InitializeWithWindow.Initialize(picker, WinRT.Interop.WindowNative.GetWindowHandle(this));

        var folder = await picker.PickSingleFolderAsync();
        if (folder is not null)
        {
            StorageBox.Text = folder.Path;
        }
    }

    private async void OnApplySettingsClick(object sender, RoutedEventArgs e)
    {
        if (double.IsNaN(PortBox.Value))
        {
            SettingsHint.Text = "请输入端口。";
            return;
        }

        var port = (int)Math.Round(PortBox.Value);
        if (port is < 1 or > 65535)
        {
            SettingsHint.Text = "端口需在 1-65535 之间。";
            return;
        }

        var storage = StorageBox.Text.Trim();
        if (string.IsNullOrWhiteSpace(storage))
        {
            SettingsHint.Text = "请输入存储根目录。";
            return;
        }

        try
        {
            storage = Path.GetFullPath(storage);
        }
        catch (Exception)
        {
            SettingsHint.Text = "存储目录路径无效。";
            return;
        }

        var settings = _host.Settings;
        var portChanged = port != settings.Port;
        var storageChanged = !string.Equals(storage, settings.StorageRoot, StringComparison.OrdinalIgnoreCase);
        if (!portChanged && !storageChanged)
        {
            SettingsHint.Text = "设置未变化。";
            return;
        }

        ApplySettingsButton.IsEnabled = false;
        SettingsHint.Text = "正在保存并应用…";

        try
        {
            settings.Port = port;
            settings.StorageRoot = storage;
            await _host.SaveSettingsAsync();

            if (portChanged && (_host.IsRunning || _host.Status == HostStatus.Faulted))
            {
                await _host.RestartAsync();
            }

            SettingsHint.Text = portChanged && _host.Status == HostStatus.Faulted
                ? "已保存，但服务重启失败，请检查端口占用。"
                : "已保存并应用。";
        }
        catch (Exception exception)
        {
            SettingsHint.Text = $"保存失败：{exception.Message}";
        }
        finally
        {
            ApplySettingsButton.IsEnabled = true;
            UpdateUi();
        }
    }

    private void OnAppWindowClosing(AppWindow sender, AppWindowClosingEventArgs args)
    {
        if (!_exitStarted && _host.Settings.MinimizeToTray && _tray.IsActive)
        {
            // 关窗仅最小化到托盘，服务继续运行；托盘"退出"才真正停服。
            args.Cancel = true;
            sender.Hide();
        }
    }

    private void RequestExit()
    {
        if (_exitStarted)
        {
            return;
        }

        _exitStarted = true;
        _ = ShutdownAsync();
    }

    private async Task ShutdownAsync()
    {
        try
        {
            await _host.StopAsync();
        }
        catch (Exception)
        {
            // 退出阶段不再因停服失败而阻止退出。
        }

        if (!_closed)
        {
            Close();
        }
    }

    private void OnWindowClosed(object sender, WindowEventArgs args)
    {
        _closed = true;
        SetBusyPulse(false);
        _host.StateChanged -= OnHostStateChanged;
        _tray.Dispose();

        if (!_exitStarted)
        {
            _ = _host.StopAsync();
        }
    }
}

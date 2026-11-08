using LineGuard.Core;
using LineGuard.Server;
using Microsoft.UI.Xaml;

namespace LineGuard.App;

public partial class App : Application
{
    private SettingsService? _settings;
    private LineGuardHost? _host;
    private MainWindow? _window;
    private Mutex? _instanceMutex;
    private EventWaitHandle? _showEvent;
    private volatile bool _exitRequested;

    public App()
    {
        InitializeComponent();
        UnhandledException += (_, e) => LogStartupError(e.Exception);
    }

    protected override async void OnLaunched(LaunchActivatedEventArgs args)
    {
        // 单实例互斥：已有实例运行时，通知其弹出窗口后退出本进程。
        _instanceMutex = new Mutex(initiallyOwned: true, @"Local\LineGuard.SingleInstance", out var createdNew);
        if (!createdNew)
        {
            SignalExistingInstance();
            Environment.Exit(0);
            return;
        }

        try
        {
            _settings = new SettingsService();
            var settings = await _settings.LoadAsync();
            AutoStartService.Apply(settings.StartWithWindows);
            var auth = new AuthenticationService(sessionMinutes: settings.SessionTimeoutMinutes);
            _host = new LineGuardHost(_settings, auth);

            _window = new MainWindow(_host);
            _window.Activate();
            _window.Closed += OnMainWindowClosed;
            StartShowRequestListener();

            await _host.StartAsync();
        }
        catch (Exception exception)
        {
            LogStartupError(exception);

            // 启动失败时尽量把错误暴露给用户。
            if (_window is null)
            {
                _window = new MainWindow(new LineGuardHost(
                    _settings ?? new SettingsService(),
                    new AuthenticationService()));
                _window.Activate();
            }

            _window.ShowStartupError(exception.Message);
        }
    }

    private static void SignalExistingInstance()
    {
        try
        {
            using var showEvent = EventWaitHandle.OpenExisting(@"Local\LineGuard.ShowWindow");
            showEvent.Set();
        }
        catch (WaitHandleCannotBeOpenedException)
        {
            // 首个实例尚未创建通知事件，直接退出即可。
        }
    }

    private void StartShowRequestListener()
    {
        _showEvent = new EventWaitHandle(false, EventResetMode.AutoReset, @"Local\LineGuard.ShowWindow");
        var listener = new Thread(() =>
        {
            while (!_exitRequested)
            {
                try
                {
                    if (_showEvent.WaitOne(500))
                    {
                        _window?.DispatcherQueue.TryEnqueue(() => _window.ShowFromTray());
                    }
                }
                catch (Exception)
                {
                    break;
                }
            }
        })
        { IsBackground = true };
        listener.Start();
    }

    private void OnMainWindowClosed(object? sender, WindowEventArgs args)
    {
        _exitRequested = true;
        _showEvent?.Dispose();
        _instanceMutex?.Dispose();
    }

    private static void LogStartupError(Exception exception)
    {
        try
        {
            Directory.CreateDirectory(AppPaths.ConfigDirectory);
            File.AppendAllText(
                Path.Combine(AppPaths.ConfigDirectory, "startup.log"),
                $"[{DateTimeOffset.Now:yyyy-MM-dd HH:mm:ss}] {exception}{Environment.NewLine}");
        }
        catch (Exception)
        {
            // 日志写入失败时不再抛出，避免掩盖原始错误。
        }
    }
}

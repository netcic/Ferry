using System.Net;
using LineGuard.Core;
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Http;
using Microsoft.Extensions.Logging;

namespace LineGuard.Server;

public enum HostStatus
{
    Stopped,
    Starting,
    Running,
    Stopping,
    Faulted
}

public sealed record ServerContext(
    SettingsService Settings,
    AuthenticationService Auth,
    StorageService Storage,
    AuditService Audit,
    RateLimiter UploadLimiter);

public sealed class LineGuardHost
{
    private readonly SettingsService _settingsService;
    private readonly AuthenticationService _auth;
    private readonly StorageService _storage;
    private readonly AuditService _audit;
    private readonly RateLimiter _uploadLimiter = new();
    private WebApplication? _app;

    public LineGuardHost(SettingsService settingsService, AuthenticationService auth)
    {
        _settingsService = settingsService;
        _auth = auth;
        _storage = new StorageService(settingsService);
        _audit = new AuditService(settingsService.Current.StorageRoot);
    }

    public HostStatus Status { get; private set; } = HostStatus.Stopped;

    public string? LastError { get; private set; }

    public event EventHandler? StateChanged;

    public bool IsRunning => Status == HostStatus.Running;

    public AuthenticationService Auth => _auth;

    public int Port => _settingsService.Current.Port;

    public Settings Settings => _settingsService.Current;

    public Task SaveSettingsAsync() => _settingsService.SaveAsync(_settingsService.Current);

    public string LocalUrl => $"http://127.0.0.1:{Port}";

    public IReadOnlyList<string> LanUrls =>
        NetworkInfo.GetLanAddresses().Select(item => $"http://{item.Address}:{Port}").ToList();

    public async Task StartAsync()
    {
        if (_app is not null)
        {
            return;
        }

        LastError = null;
        SetStatus(HostStatus.Starting);

        try
        {
            var settings = _settingsService.Current;
            _settingsService.EnsureDirectories(settings);

            var builder = WebApplication.CreateBuilder(new WebApplicationOptions
            {
                ApplicationName = "LineGuard",
                ContentRootPath = System.AppContext.BaseDirectory
            });

            builder.Logging.ClearProviders();

            builder.WebHost.ConfigureKestrel(options =>
            {
                // ZipArchive 在写入条目尾部和中央目录时使用同步写入，需要放开同步 IO。
                options.AllowSynchronousIO = true;
                options.Limits.MaxRequestBodySize = Math.Max(settings.MaxUploadBytes + 1024 * 1024, 2 * 1024 * 1024);
                if (settings.BindAddress is "0.0.0.0" or "*")
                {
                    options.ListenAnyIP(settings.Port);
                }
                else
                {
                    options.Listen(IPAddress.Parse(settings.BindAddress), settings.Port);
                }
            });

            var app = builder.Build();

            app.Use(async (context, next) =>
            {
                var headers = context.Response.Headers;
                headers["X-Content-Type-Options"] = "nosniff";
                headers["X-Frame-Options"] = "SAMEORIGIN";
                headers["Referrer-Policy"] = "no-referrer";
                headers["Content-Security-Policy"] =
                    "default-src 'self'; img-src 'self' data: blob:; media-src 'self' blob:; " +
                    "style-src 'self' 'unsafe-inline'; script-src 'self'; frame-src 'self'; " +
                    "object-src 'none'; base-uri 'none'";
                await next();
            });

            ApiEndpoints.Map(app, new ServerContext(_settingsService, _auth, _storage, _audit, _uploadLimiter));

            await app.StartAsync();
            _app = app;
            SetStatus(HostStatus.Running);
        }
        catch (Exception exception)
        {
            LastError = exception.Message;
            SetStatus(HostStatus.Faulted);
        }
    }

    public async Task StopAsync()
    {
        if (_app is null)
        {
            return;
        }

        SetStatus(HostStatus.Stopping);
        var app = _app;
        _app = null;

        try
        {
            await app.StopAsync(CancellationToken.None);
        }
        catch (Exception)
        {
        }
        finally
        {
            await app.DisposeAsync();
            SetStatus(HostStatus.Stopped);
        }
    }

    public async Task RestartAsync()
    {
        await StopAsync();
        await Task.Delay(150);
        await StartAsync();
    }

    private void SetStatus(HostStatus status)
    {
        Status = status;
        StateChanged?.Invoke(this, EventArgs.Empty);
    }
}

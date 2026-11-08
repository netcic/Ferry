using System.Text.Json;
using LineGuard.Core;

namespace LineGuard.Server;

public sealed class SettingsService
{
    private static readonly JsonSerializerOptions JsonOptions = new(JsonSerializerDefaults.Web)
    {
        WriteIndented = true
    };

    private readonly string _configFile;
    private readonly object _gate = new();
    private Settings _settings = new();

    public SettingsService(string? configFile = null)
    {
        _configFile = configFile ?? AppPaths.ConfigFile;
    }

    public string ConfigFile => _configFile;

    public Settings Current
    {
        get
        {
            lock (_gate)
            {
                return _settings;
            }
        }
    }

    public async Task<Settings> LoadAsync()
    {
        Directory.CreateDirectory(Path.GetDirectoryName(_configFile)!);

        if (File.Exists(_configFile))
        {
            try
            {
                await using var stream = File.OpenRead(_configFile);
                var loaded = await JsonSerializer.DeserializeAsync<Settings>(stream, JsonOptions);
                if (loaded is not null)
                {
                    lock (_gate)
                    {
                        _settings = Sanitize(loaded);
                    }
                }
            }
            catch (JsonException)
            {
                // 配置损坏时保留默认值，下一次保存会覆盖。
            }
            catch (IOException)
            {
                // 文件被占用时保留默认值。
            }
        }
        else
        {
            await SaveAsync(Current);
        }

        EnsureDirectories(Current);
        return Current;
    }

    public async Task SaveAsync(Settings settings)
    {
        var sanitized = Sanitize(settings);
        lock (_gate)
        {
            _settings = sanitized;
        }

        EnsureDirectories(sanitized);

        var directory = Path.GetDirectoryName(_configFile)!;
        Directory.CreateDirectory(directory);

        var tempFile = _configFile + ".tmp";
        await File.WriteAllTextAsync(tempFile, JsonSerializer.Serialize(sanitized, JsonOptions));
        File.Move(tempFile, _configFile, true);
    }

    public void EnsureDirectories(Settings settings)
    {
        var legacyDir = Path.Combine(settings.StorageRoot, ".lineguard");
        Directory.CreateDirectory(settings.StorageRoot);
        Directory.CreateDirectory(settings.PublicRootPath);
        Directory.CreateDirectory(Path.Combine(legacyDir, "tmp"));
        Directory.CreateDirectory(Path.Combine(legacyDir, "trash"));
        Directory.CreateDirectory(Path.Combine(legacyDir, "audit"));

        var upload = Path.Combine(settings.PublicRootPath, settings.DefaultUploadFolder);
        Directory.CreateDirectory(upload);
    }

    private static Settings Sanitize(Settings settings)
    {
        if (string.IsNullOrWhiteSpace(settings.StorageRoot))
        {
            settings.StorageRoot = AppPaths.DefaultStorageRoot;
        }

        settings.StorageRoot = Path.GetFullPath(settings.StorageRoot);

        if (settings.Port is < 1 or > 65535)
        {
            settings.Port = 8109;
        }

        if (string.IsNullOrWhiteSpace(settings.BindAddress))
        {
            settings.BindAddress = "0.0.0.0";
        }

        if (string.IsNullOrWhiteSpace(settings.PublicFolder))
        {
            settings.PublicFolder = "共享";
        }

        if (string.IsNullOrWhiteSpace(settings.DefaultUploadFolder))
        {
            settings.DefaultUploadFolder = "上传";
        }

        if (settings.AnonymousUploadRatePerMinute <= 0)
        {
            settings.AnonymousUploadRatePerMinute = 60;
        }

        if (settings.SessionTimeoutMinutes is < 5 or > 43200)
        {
            settings.SessionTimeoutMinutes = 480;
        }

        return settings;
    }
}

namespace LineGuard.Core;

public sealed class Settings
{
    public string SiteName { get; set; } = "LineGuard";

    public string StorageRoot { get; set; } = AppPaths.DefaultStorageRoot;

    public int Port { get; set; } = 8109;

    public string BindAddress { get; set; } = "0.0.0.0";

    public string PublicFolder { get; set; } = "共享";

    public string DefaultUploadFolder { get; set; } = "上传";

    public bool AnonymousUpload { get; set; } = true;

    public int AnonymousUploadRatePerMinute { get; set; } = 60;

    public long MaxUploadBytes { get; set; } = 10L * 1024 * 1024 * 1024;

    public long StorageQuotaBytes { get; set; }

    public int TrashRetentionDays { get; set; } = 30;

    public int SessionTimeoutMinutes { get; set; } = 480;

    public bool StartWithWindows { get; set; }

    public bool MinimizeToTray { get; set; } = true;

    public string Theme { get; set; } = "system";

    public string PublicRootPath => Path.Combine(StorageRoot, PublicFolder);
}

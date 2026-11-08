namespace LineGuard.Core;

public static class AppPaths
{
    public static string ConfigDirectory =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "LineGuard");

    public static string ConfigFile => Path.Combine(ConfigDirectory, "config.json");

    public static string AuthFile => Path.Combine(ConfigDirectory, "auth.json");

    public static string DefaultStorageRoot =>
        Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "LineGuard", "Storage");
}

using Microsoft.Win32;

namespace LineGuard.App;

/// <summary>
/// 通过当前用户 Run 注册表项实现开机自启（非打包应用无法使用 StartupTask）。
/// </summary>
public static class AutoStartService
{
    private const string RunKeyPath = @"Software\Microsoft\Windows\CurrentVersion\Run";
    private const string ValueName = "LineGuard";

    public static void Apply(bool enabled)
    {
        try
        {
            using var key = Registry.CurrentUser.OpenSubKey(RunKeyPath, writable: true);
            if (key is null)
            {
                return;
            }

            var exePath = Environment.ProcessPath;
            if (enabled && !string.IsNullOrEmpty(exePath))
            {
                var expected = $"\"{exePath}\"";
                if (!string.Equals(key.GetValue(ValueName) as string, expected, StringComparison.OrdinalIgnoreCase))
                {
                    key.SetValue(ValueName, expected);
                }
            }
            else
            {
                key.DeleteValue(ValueName, throwOnMissingValue: false);
            }
        }
        catch (Exception)
        {
            // 注册表不可写（如受限账户）时静默忽略，不影响主流程。
        }
    }
}

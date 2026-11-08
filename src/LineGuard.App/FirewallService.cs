using System.Diagnostics;

namespace LineGuard.App;

/// <summary>
/// Windows 防火墙放行规则检测与添加（通过 netsh，添加规则需 UAC 提权）。
/// </summary>
public static class FirewallService
{
    public static string RuleName(int port) => $"LineGuard (TCP {port})";

    public static bool RuleExists(int port)
    {
        try
        {
            var startInfo = new ProcessStartInfo("netsh", $"advfirewall firewall show rule name=\"{RuleName(port)}\"")
            {
                RedirectStandardOutput = true,
                UseShellExecute = false,
                CreateNoWindow = true
            };

            using var process = Process.Start(startInfo);
            if (process is null)
            {
                return false;
            }

            var output = process.StandardOutput.ReadToEnd();
            process.WaitForExit(5000);
            return output.Contains(RuleName(port), StringComparison.Ordinal)
                && !output.Contains("No rules match", StringComparison.OrdinalIgnoreCase);
        }
        catch (Exception)
        {
            return false;
        }
    }

    public static async Task<bool> AddRuleAsync(int port)
    {
        try
        {
            // 局域网常被 Windows 标记为“公用”网络，规则须覆盖所有配置文件才能生效。
            var arguments = $"advfirewall firewall add rule name=\"{RuleName(port)}\" dir=in action=allow protocol=TCP localport={port} profile=any";
            var startInfo = new ProcessStartInfo("netsh", arguments)
            {
                Verb = "runas",
                UseShellExecute = true,
                CreateNoWindow = true
            };

            using var process = Process.Start(startInfo);
            if (process is null)
            {
                return false;
            }

            await process.WaitForExitAsync();
            return process.ExitCode == 0;
        }
        catch (Exception)
        {
            // 用户在 UAC 弹窗中取消等情况，视为未添加。
            return false;
        }
    }
}

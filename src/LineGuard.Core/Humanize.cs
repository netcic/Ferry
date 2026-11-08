namespace LineGuard.Core;

public static class Humanize
{
    public static string Size(long bytes)
    {
        if (bytes < 1024)
        {
            return $"{bytes} B";
        }

        var value = bytes / 1024d;
        var units = new[] { "KB", "MB", "GB", "TB" };

        foreach (var unit in units)
        {
            if (value < 1024 || unit == units[^1])
            {
                return $"{value:0.#} {unit}";
            }

            value /= 1024;
        }

        return $"{value:0.#} TB";
    }
}

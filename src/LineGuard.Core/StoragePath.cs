namespace LineGuard.Core;

public sealed record PathResult(bool Success, string FullPath, string RelativePath, string? Error)
{
    public static PathResult Fail(string error) => new(false, string.Empty, string.Empty, error);
}

/// <summary>
/// 将用户提供的相对路径安全地映射到存储根之下。
/// </summary>
public static class StoragePath
{
    private static readonly HashSet<string> ReservedNames = new(StringComparer.OrdinalIgnoreCase)
    {
        "CON", "PRN", "AUX", "NUL",
        "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8", "COM9",
        "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9"
    };

    public static string Normalize(string? relative)
    {
        if (string.IsNullOrWhiteSpace(relative))
        {
            return string.Empty;
        }

        var value = relative.Replace('\\', '/').Trim();
        var parts = value.Split('/', StringSplitOptions.RemoveEmptyEntries);
        return string.Join('/', parts);
    }

    public static PathResult Resolve(string root, string? relative)
    {
        var normalized = Normalize(relative);
        var rootFull = Path.GetFullPath(root)
            .TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);

        if (normalized.Length == 0)
        {
            return new PathResult(true, rootFull, string.Empty, null);
        }

        foreach (var segment in normalized.Split('/'))
        {
            var error = ValidateSegment(segment);
            if (error is not null)
            {
                return PathResult.Fail(error);
            }
        }

        var combined = Path.GetFullPath(Path.Combine(rootFull, normalized.Replace('/', Path.DirectorySeparatorChar)));
        if (!IsWithinRoot(rootFull, combined))
        {
            return PathResult.Fail("路径超出存储根范围");
        }

        return new PathResult(true, combined, normalized, null);
    }

    public static string? ValidateSegment(string segment)
    {
        if (segment.Length == 0)
        {
            return "路径段为空";
        }

        if (segment is "." or "..")
        {
            return "路径中包含相对跳转";
        }

        if (segment.StartsWith('.'))
        {
            return "隐藏目录不可访问";
        }

        if (segment.Length > 255)
        {
            return "文件名过长";
        }

        if (segment.EndsWith('.') || segment.EndsWith(' '))
        {
            return "文件名不能以点或空格结尾";
        }

        if (segment.StartsWith(' ') || segment.EndsWith('\t'))
        {
            return "文件名包含非法空白";
        }

        if (segment.IndexOf(':') >= 0)
        {
            return "文件名包含非法字符";
        }

        if (segment.Any(char.IsControl))
        {
            return "文件名包含控制字符";
        }

        if (segment.IndexOfAny(Path.GetInvalidFileNameChars()) >= 0)
        {
            return "文件名包含非法字符";
        }

        var stem = Path.GetFileNameWithoutExtension(segment);
        if (ReservedNames.Contains(stem))
        {
            return "文件名为系统保留名称";
        }

        return null;
    }

    public static bool IsWithinRoot(string root, string candidate)
    {
        var rootFull = Path.GetFullPath(root)
            .TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);
        var full = Path.GetFullPath(candidate)
            .TrimEnd(Path.DirectorySeparatorChar, Path.AltDirectorySeparatorChar);

        if (full.Equals(rootFull, StringComparison.OrdinalIgnoreCase))
        {
            return true;
        }

        return full.StartsWith(rootFull + Path.DirectorySeparatorChar, StringComparison.OrdinalIgnoreCase);
    }

    /// <summary>
    /// 为已存在的目标生成不冲突的路径：name.ext -> name (1).ext
    /// </summary>
    public static string MakeUnique(string fullPath)
    {
        if (!File.Exists(fullPath) && !Directory.Exists(fullPath))
        {
            return fullPath;
        }

        var directory = Path.GetDirectoryName(fullPath)!;
        var name = Path.GetFileNameWithoutExtension(fullPath);
        var extension = Path.GetExtension(fullPath);

        for (var index = 1; index < 10000; index++)
        {
            var candidate = Path.Combine(directory, $"{name} ({index}){extension}");
            if (!File.Exists(candidate) && !Directory.Exists(candidate))
            {
                return candidate;
            }
        }

        throw new IOException("无法生成不重名的文件名");
    }
}

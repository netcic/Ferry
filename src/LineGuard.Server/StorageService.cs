using LineGuard.Core;

namespace LineGuard.Server;

public sealed record FileEntryDto(
    string Name,
    string Path,
    bool IsDirectory,
    long Size,
    DateTimeOffset Modified,
    string Mime);

public sealed record ListingDto(
    string Path,
    string? Parent,
    IReadOnlyList<FileEntryDto> Entries);

public sealed record ResolvedFile(FileEntryDto Entry, string FullPath);

public sealed record TrashItemDto(
    string Id,
    string OriginalPath,
    bool IsDirectory,
    long Size,
    DateTimeOffset DeletedAt);

public sealed record StorageStats(long UsedBytes, long FreeBytes);

public sealed class StorageException : Exception
{
    public StorageException(string message, int statusCode = 400) : base(message)
    {
        StatusCode = statusCode;
    }

    public int StatusCode { get; }
}

public sealed class StorageService
{
    private readonly SettingsService _settings;
    private readonly object _usageGate = new();
    private long _usedBytes;
    private DateTimeOffset _usedAt = DateTimeOffset.MinValue;

    public StorageService(SettingsService settings)
    {
        _settings = settings;
    }

    public Settings Current => _settings.Current;

    private string Root => _settings.Current.PublicRootPath;

    private string TrashRoot => Path.Combine(_settings.Current.StorageRoot, ".lineguard", "trash");

    public string TempRoot => Path.Combine(_settings.Current.StorageRoot, ".lineguard", "tmp");

    public ListingDto List(string? relative)
    {
        var resolved = ResolveOrThrow(relative);
        if (!Directory.Exists(resolved.FullPath))
        {
            throw new StorageException("目录不存在", 404);
        }

        var entries = new List<FileEntryDto>();
        foreach (var info in new DirectoryInfo(resolved.FullPath).EnumerateFileSystemInfos())
        {
            try
            {
                if (info.Name.StartsWith('.'))
                {
                    continue;
                }

                if (IsReparsePoint(info))
                {
                    continue;
                }

                var childPath = Join(resolved.RelativePath, info.Name);
                if (info is DirectoryInfo)
                {
                    entries.Add(new FileEntryDto(info.Name, childPath, true, 0, info.LastWriteTimeUtc, string.Empty));
                }
                else if (info is FileInfo file)
                {
                    entries.Add(new FileEntryDto(file.Name, childPath, false, file.Length, file.LastWriteTimeUtc, MimeTypes.ForName(file.Name)));
                }
            }
            catch (IOException)
            {
                // 文件在枚举过程中消失时跳过。
            }
            catch (UnauthorizedAccessException)
            {
                // 无权限的项跳过。
            }
        }

        entries.Sort(CompareEntries);
        return new ListingDto(resolved.RelativePath, ParentOf(resolved.RelativePath), entries);
    }

    public ResolvedFile GetFile(string? relative)
    {
        var resolved = ResolveOrThrow(relative);
        if (Directory.Exists(resolved.FullPath))
        {
            throw new StorageException("目标是目录", 400);
        }

        var file = new FileInfo(resolved.FullPath);
        if (!file.Exists)
        {
            throw new StorageException("文件不存在", 404);
        }

        if (IsReparsePoint(file))
        {
            throw new StorageException("不允许访问符号链接", 403);
        }

        return new ResolvedFile(
            new FileEntryDto(file.Name, resolved.RelativePath, false, file.Length, file.LastWriteTimeUtc, MimeTypes.ForName(file.Name)),
            file.FullName);
    }

    public FileEntryDto CreateFolder(string? parentRelative, string name)
    {
        var parent = ResolveOrThrow(parentRelative);
        if (!Directory.Exists(parent.FullPath))
        {
            throw new StorageException("上级目录不存在", 404);
        }

        var error = StoragePath.ValidateSegment(name);
        if (error is not null)
        {
            throw new StorageException(error, 400);
        }

        var target = Path.Combine(parent.FullPath, name);
        if (Directory.Exists(target) || File.Exists(target))
        {
            throw new StorageException("同名文件或目录已存在", 409);
        }

        Directory.CreateDirectory(target);
        var info = new DirectoryInfo(target);
        return new FileEntryDto(info.Name, Join(parent.RelativePath, info.Name), true, 0, info.LastWriteTimeUtc, string.Empty);
    }

    public FileEntryDto Rename(string? relative, string newName)
    {
        var source = ResolveOrThrow(relative);
        if (source.RelativePath.Length == 0)
        {
            throw new StorageException("不能重命名根目录", 400);
        }

        var error = StoragePath.ValidateSegment(newName);
        if (error is not null)
        {
            throw new StorageException(error, 400);
        }

        var info = GetExistingInfo(source.FullPath);
        if (IsReparsePoint(info))
        {
            throw new StorageException("不允许操作符号链接", 403);
        }

        var target = Path.Combine(Path.GetDirectoryName(source.FullPath)!, newName);
        if (Directory.Exists(target) || File.Exists(target))
        {
            throw new StorageException("同名文件或目录已存在", 409);
        }

        MoveInfo(info, target);
        var renamed = GetExistingInfo(target);
        var parent = ParentOf(source.RelativePath) ?? string.Empty;
        return new FileEntryDto(renamed.Name, Join(parent, renamed.Name), renamed is DirectoryInfo, renamed is FileInfo f ? f.Length : 0, renamed.LastWriteTimeUtc, renamed is DirectoryInfo ? string.Empty : MimeTypes.ForName(renamed.Name));
    }

    public FileEntryDto Move(string? relative, string? targetDirectoryRelative)
    {
        var source = ResolveOrThrow(relative);
        if (source.RelativePath.Length == 0)
        {
            throw new StorageException("不能移动根目录", 400);
        }

        var targetDirectory = ResolveOrThrow(targetDirectoryRelative);
        if (!Directory.Exists(targetDirectory.FullPath))
        {
            throw new StorageException("目标目录不存在", 404);
        }

        var info = GetExistingInfo(source.FullPath);
        if (IsReparsePoint(info))
        {
            throw new StorageException("不允许操作符号链接", 403);
        }

        if (info is DirectoryInfo && StoragePath.IsWithinRoot(source.FullPath, targetDirectory.FullPath))
        {
            throw new StorageException("不能移动到自身或子目录", 400);
        }

        var destination = Path.Combine(targetDirectory.FullPath, info.Name);
        if (Directory.Exists(destination) || File.Exists(destination))
        {
            throw new StorageException("目标目录已存在同名项", 409);
        }

        MoveInfo(info, destination);
        var moved = GetExistingInfo(destination);
        return new FileEntryDto(moved.Name, Join(targetDirectory.RelativePath, moved.Name), moved is DirectoryInfo, moved is FileInfo f ? f.Length : 0, moved.LastWriteTimeUtc, moved is DirectoryInfo ? string.Empty : MimeTypes.ForName(moved.Name));
    }

    public TrashItemDto Trash(string? relative)
    {
        var source = ResolveOrThrow(relative);
        if (source.RelativePath.Length == 0)
        {
            throw new StorageException("不能删除根目录", 400);
        }

        var info = GetExistingInfo(source.FullPath);
        if (IsReparsePoint(info))
        {
            throw new StorageException("不允许操作符号链接", 403);
        }

        var deletedAt = DateTimeOffset.Now;
        var id = $"{deletedAt:yyyyMMdd_HHmmss}_{Guid.NewGuid().ToString("N")[..8]}";
        var itemDirectory = Path.Combine(TrashRoot, id);
        Directory.CreateDirectory(itemDirectory);

        var meta = new TrashMeta
        {
            Id = id,
            OriginalPath = source.RelativePath,
            IsDirectory = info is DirectoryInfo,
            DeletedAt = deletedAt
        };

        try
        {
            File.WriteAllText(Path.Combine(itemDirectory, "meta.json"), System.Text.Json.JsonSerializer.Serialize(meta));
            MoveInfo(info, Path.Combine(itemDirectory, "data"));
            InvalidateUsage();
        }
        catch
        {
            try
            {
                Directory.Delete(itemDirectory, true);
            }
            catch (IOException)
            {
            }

            throw;
        }

        var size = info is FileInfo file ? file.Length : 0;
        return new TrashItemDto(id, source.RelativePath, meta.IsDirectory, size, deletedAt);
    }

    public IReadOnlyList<TrashItemDto> ListTrash()
    {
        var items = new List<TrashItemDto>();
        if (!Directory.Exists(TrashRoot))
        {
            return items;
        }

        foreach (var directory in new DirectoryInfo(TrashRoot).EnumerateDirectories())
        {
            var meta = ReadMeta(directory.FullName);
            if (meta is null)
            {
                continue;
            }

            var data = Path.Combine(directory.FullName, "data");
            var size = File.Exists(data) ? new FileInfo(data).Length : 0;
            items.Add(new TrashItemDto(meta.Id, meta.OriginalPath, meta.IsDirectory, size, meta.DeletedAt));
        }

        return items.OrderByDescending(item => item.DeletedAt).ToList();
    }

    public string Restore(string id)
    {
        var directory = TrashDirectory(id);
        var meta = ReadMeta(directory);
        if (meta is null)
        {
            throw new StorageException("回收站项目不存在", 404);
        }

        var original = StoragePath.Resolve(Root, meta.OriginalPath);
        if (!original.Success || original.RelativePath.Length == 0)
        {
            throw new StorageException(original.Error ?? "原始路径无效", 400);
        }

        var data = Path.Combine(directory, "data");
        if (!File.Exists(data) && !Directory.Exists(data))
        {
            throw new StorageException("回收站数据缺失", 404);
        }

        var parent = Path.GetDirectoryName(original.FullPath)!;
        Directory.CreateDirectory(parent);
        var destination = StoragePath.MakeUnique(original.FullPath);
        MoveInfo(GetExistingInfo(data), destination);
        Directory.Delete(directory, true);
        InvalidateUsage();
        return Path.GetRelativePath(Root, destination).Replace('\\', '/');
    }

    public void Purge(string id)
    {
        var directory = TrashDirectory(id);
        if (!Directory.Exists(directory))
        {
            throw new StorageException("回收站项目不存在", 404);
        }

        Directory.Delete(directory, true);
        InvalidateUsage();
    }

    public FileEntryDto CommitUpload(string? directoryRelative, string tempFile, string rawFileName)
    {
        if (!File.Exists(tempFile))
        {
            throw new StorageException("上传数据不完整", 400);
        }

        var directory = ResolveOrThrow(directoryRelative);
        if (!Directory.Exists(directory.FullPath))
        {
            throw new StorageException("上传目录不存在", 404);
        }

        var name = SanitizeFileName(rawFileName);
        var target = StoragePath.MakeUnique(Path.Combine(directory.FullPath, name));
        File.Move(tempFile, target, false);

        var info = new FileInfo(target);
        InvalidateUsage();
        return new FileEntryDto(info.Name, Join(directory.RelativePath, info.Name), false, info.Length, info.LastWriteTimeUtc, MimeTypes.ForName(info.Name));
    }

    public IReadOnlyList<(string RelativePath, string FullPath)> CollectFilesForZip(IEnumerable<string> relativePaths)
    {
        var files = new List<(string, string)>();

        foreach (var path in relativePaths)
        {
            Collect(path);
        }

        return files;

        void Collect(string? relative)
        {
            if (files.Count > 20000)
            {
                throw new StorageException("压缩项过多", 400);
            }

            var resolved = ResolveOrThrow(relative);
            if (Directory.Exists(resolved.FullPath))
            {
                foreach (var info in new DirectoryInfo(resolved.FullPath).EnumerateFileSystemInfos())
                {
                    if (info.Name.StartsWith('.') || IsReparsePoint(info))
                    {
                        continue;
                    }

                    Collect(Join(resolved.RelativePath, info.Name));
                }

                return;
            }

            var file = new FileInfo(resolved.FullPath);
            if (!file.Exists)
            {
                throw new StorageException("文件不存在", 404);
            }

            files.Add((resolved.RelativePath, file.FullName));
        }
    }

    public StorageStats GetStats()
    {
        return new StorageStats(GetUsedBytes(), GetFreeBytes());
    }

    private long GetUsedBytes()
    {
        lock (_usageGate)
        {
            if (DateTimeOffset.UtcNow - _usedAt < TimeSpan.FromSeconds(30))
            {
                return _usedBytes;
            }

            _usedBytes = MeasureDirectory(new DirectoryInfo(Root));
            _usedAt = DateTimeOffset.UtcNow;
            return _usedBytes;
        }
    }

    private static long MeasureDirectory(DirectoryInfo directory)
    {
        long total = 0;
        try
        {
            foreach (var info in directory.EnumerateFileSystemInfos())
            {
                if (info.Name.StartsWith('.') || IsReparsePoint(info))
                {
                    continue;
                }

                if (info is FileInfo file)
                {
                    total += file.Length;
                }
                else if (info is DirectoryInfo child)
                {
                    total += MeasureDirectory(child);
                }
            }
        }
        catch (IOException)
        {
        }
        catch (UnauthorizedAccessException)
        {
        }

        return total;
    }

    private long GetFreeBytes()
    {
        try
        {
            var root = Path.GetPathRoot(Current.StorageRoot);
            return string.IsNullOrEmpty(root) ? 0 : new DriveInfo(root).AvailableFreeSpace;
        }
        catch (IOException)
        {
            return 0;
        }
    }

    private void InvalidateUsage()
    {
        lock (_usageGate)
        {
            _usedAt = DateTimeOffset.MinValue;
        }
    }

    private PathResult ResolveOrThrow(string? relative)
    {
        var result = StoragePath.Resolve(Root, relative);
        if (!result.Success)
        {
            throw new StorageException(result.Error ?? "路径非法", 400);
        }

        return result;
    }

    private string TrashDirectory(string id)
    {
        if (string.IsNullOrWhiteSpace(id) || id != Path.GetFileName(id) || id.Contains(".."))
        {
            throw new StorageException("回收站标识非法", 400);
        }

        var directory = Path.Combine(TrashRoot, id);
        if (!StoragePath.IsWithinRoot(TrashRoot, directory))
        {
            throw new StorageException("回收站标识非法", 400);
        }

        return directory;
    }

    private static TrashMeta? ReadMeta(string directory)
    {
        try
        {
            var file = Path.Combine(directory, "meta.json");
            if (!File.Exists(file))
            {
                return null;
            }

            return System.Text.Json.JsonSerializer.Deserialize<TrashMeta>(File.ReadAllText(file));
        }
        catch (Exception)
        {
            return null;
        }
    }

    private static string SanitizeFileName(string raw)
    {
        var name = raw.Replace('\\', '/');
        name = name[(name.LastIndexOf('/') + 1)..].Trim();
        var error = StoragePath.ValidateSegment(name);
        if (error is not null)
        {
            throw new StorageException(error, 400);
        }

        return name;
    }

    private static FileSystemInfo GetExistingInfo(string fullPath)
    {
        if (Directory.Exists(fullPath))
        {
            return new DirectoryInfo(fullPath);
        }

        var file = new FileInfo(fullPath);
        if (!file.Exists)
        {
            throw new StorageException("文件或目录不存在", 404);
        }

        return file;
    }

    private static void MoveInfo(FileSystemInfo info, string destination)
    {
        if (info is DirectoryInfo directory)
        {
            Directory.Move(directory.FullName, destination);
        }
        else
        {
            File.Move(info.FullName, destination);
        }
    }

    private static bool IsReparsePoint(FileSystemInfo info)
    {
        return (info.Attributes & FileAttributes.ReparsePoint) != 0;
    }

    private static int CompareEntries(FileEntryDto left, FileEntryDto right)
    {
        if (left.IsDirectory != right.IsDirectory)
        {
            return left.IsDirectory ? -1 : 1;
        }

        return string.Compare(left.Name, right.Name, StringComparison.CurrentCultureIgnoreCase);
    }

    private static string Join(string parent, string name)
    {
        return string.IsNullOrEmpty(parent) ? name : $"{parent}/{name}";
    }

    private static string? ParentOf(string relative)
    {
        if (string.IsNullOrEmpty(relative))
        {
            return null;
        }

        var index = relative.LastIndexOf('/');
        return index < 0 ? string.Empty : relative[..index];
    }

    private sealed class TrashMeta
    {
        public string Id { get; set; } = string.Empty;
        public string OriginalPath { get; set; } = string.Empty;
        public bool IsDirectory { get; set; }
        public DateTimeOffset DeletedAt { get; set; }
    }
}

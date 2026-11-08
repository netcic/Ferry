using LineGuard.Core;
using LineGuard.Server;

namespace LineGuard.Tests;

public class StorageServiceTests : IDisposable
{
    private readonly string _dir = Path.Combine(Path.GetTempPath(), "lg-storage-" + Guid.NewGuid().ToString("N"));
    private readonly StorageService _storage;

    public StorageServiceTests()
    {
        var settings = new SettingsService(Path.Combine(_dir, "config", "settings.json"));
        settings.LoadAsync().GetAwaiter().GetResult();
        settings.SaveAsync(new Settings { StorageRoot = Path.Combine(_dir, "storage") }).GetAwaiter().GetResult();
        _storage = new StorageService(settings);
    }

    public void Dispose()
    {
        try { Directory.Delete(_dir, true); } catch (IOException) { }
    }

    private string CreateFile(string relative, string content = "data")
    {
        var full = Path.Combine(_storage.Current.PublicRootPath, relative.Replace('/', Path.DirectorySeparatorChar));
        Directory.CreateDirectory(Path.GetDirectoryName(full)!);
        File.WriteAllText(full, content);
        return full;
    }

    [Fact]
    public void List_ContainsDefaultUploadFolder()
    {
        var listing = _storage.List(null);
        Assert.Contains(listing.Entries, e => e.IsDirectory && e.Name == "上传");
    }

    [Fact]
    public void List_HidesDotFiles()
    {
        CreateFile(".hidden");
        CreateFile("visible.txt");
        var listing = _storage.List(null);

        Assert.DoesNotContain(listing.Entries, e => e.Name.StartsWith('.'));
        Assert.Contains(listing.Entries, e => e.Name == "visible.txt");
    }

    [Fact]
    public void List_MissingDirectoryThrows404()
    {
        var ex = Assert.Throws<StorageException>(() => _storage.List("nope"));
        Assert.Equal(404, ex.StatusCode);
    }

    [Fact]
    public void CreateFolder_AndRejectDuplicate()
    {
        var entry = _storage.CreateFolder(null, "资料");
        Assert.True(entry.IsDirectory);

        var ex = Assert.Throws<StorageException>(() => _storage.CreateFolder(null, "资料"));
        Assert.Equal(409, ex.StatusCode);
    }

    [Fact]
    public void CreateFolder_RejectsInvalidName()
    {
        Assert.Throws<StorageException>(() => _storage.CreateFolder(null, ".."));
        Assert.Throws<StorageException>(() => _storage.CreateFolder(null, ".secret"));
        Assert.Throws<StorageException>(() => _storage.CreateFolder(null, "CON"));
    }

    [Fact]
    public void Rename_Works()
    {
        CreateFile("a.txt");
        var renamed = _storage.Rename("a.txt", "b.txt");
        Assert.Equal("b.txt", renamed.Path);
        Assert.Throws<StorageException>(() => _storage.GetFile("a.txt"));
    }

    [Fact]
    public void Rename_RootRejected()
    {
        var ex = Assert.Throws<StorageException>(() => _storage.Rename(null, "x"));
        Assert.Equal(400, ex.StatusCode);
    }

    [Fact]
    public void Move_IntoOwnSubdirectoryRejected()
    {
        _storage.CreateFolder(null, "parent");
        _storage.CreateFolder("parent", "child");

        var ex = Assert.Throws<StorageException>(() => _storage.Move("parent", "parent/child"));
        Assert.Equal(400, ex.StatusCode);
    }

    [Fact]
    public void Trash_SoftDeletesAndLists()
    {
        CreateFile("上传/doomed.txt", "bye");
        var item = _storage.Trash("上传/doomed.txt");

        Assert.False(File.Exists(Path.Combine(_storage.Current.PublicRootPath, "上传", "doomed.txt")));
        Assert.Contains(_storage.ListTrash(), t => t.Id == item.Id && t.OriginalPath == "上传/doomed.txt");
    }

    [Fact]
    public void Trash_RootRejected()
    {
        var ex = Assert.Throws<StorageException>(() => _storage.Trash(""));
        Assert.Equal(400, ex.StatusCode);
    }

    [Fact]
    public void Restore_RecoversFile()
    {
        CreateFile("上传/note.txt", "hello");
        var item = _storage.Trash("上传/note.txt");

        var restored = _storage.Restore(item.Id);
        Assert.Equal("上传/note.txt", restored);
        Assert.Equal("hello", File.ReadAllText(Path.Combine(_storage.Current.PublicRootPath, "上传", "note.txt")));
        Assert.DoesNotContain(_storage.ListTrash(), t => t.Id == item.Id);
    }

    [Fact]
    public void Restore_RenamesOnConflict()
    {
        CreateFile("上传/note.txt", "old");
        var item = _storage.Trash("上传/note.txt");
        CreateFile("上传/note.txt", "new");

        var restored = _storage.Restore(item.Id);
        Assert.Equal("上传/note (1).txt", restored);
    }

    [Fact]
    public void Purge_RemovesTrashItem()
    {
        CreateFile("上传/gone.txt");
        var item = _storage.Trash("上传/gone.txt");
        _storage.Purge(item.Id);
        Assert.DoesNotContain(_storage.ListTrash(), t => t.Id == item.Id);
    }

    [Fact]
    public void Trash_RejectsInvalidId()
    {
        Assert.Throws<StorageException>(() => _storage.Restore("../.."));
        Assert.Throws<StorageException>(() => _storage.Purge("a/b"));
    }

    [Fact]
    public void CommitUpload_AutoRenamesOnConflict()
    {
        CreateFile("上传/dup.txt", "first");

        var temp = Path.Combine(_storage.TempRoot, Guid.NewGuid() + ".part");
        Directory.CreateDirectory(_storage.TempRoot);
        File.WriteAllText(temp, "second");

        var entry = _storage.CommitUpload("上传", temp, "dup.txt");
        Assert.Equal("dup (1).txt", entry.Name);
        Assert.False(File.Exists(temp)); // 临时文件已被移动
    }

    [Fact]
    public void CommitUpload_SanitizesTraversalName()
    {
        var temp = Path.Combine(_storage.TempRoot, Guid.NewGuid() + ".part");
        Directory.CreateDirectory(_storage.TempRoot);
        File.WriteAllText(temp, "x");

        var entry = _storage.CommitUpload("上传", temp, @"..\..\evil.txt");
        Assert.Equal("evil.txt", entry.Name);
        Assert.True(File.Exists(Path.Combine(_storage.Current.PublicRootPath, "上传", "evil.txt")));
    }

    [Fact]
    public void CommitUpload_MissingTempThrows()
    {
        var ex = Assert.Throws<StorageException>(() => _storage.CommitUpload("上传", @"C:\no\such.part", "a.txt"));
        Assert.Equal(400, ex.StatusCode);
    }

    [Fact]
    public void GetFile_RejectsDirectoryAndMissing()
    {
        var dirEx = Assert.Throws<StorageException>(() => _storage.GetFile("上传"));
        Assert.Equal(400, dirEx.StatusCode);

        var missingEx = Assert.Throws<StorageException>(() => _storage.GetFile("nope.txt"));
        Assert.Equal(404, missingEx.StatusCode);
    }

    [Fact]
    public void CollectFilesForZip_RecursesAndSkipsHidden()
    {
        CreateFile("上传/a.txt");
        CreateFile("上传/sub/b.txt");
        CreateFile("上传/.secret.txt");

        var files = _storage.CollectFilesForZip(new[] { "上传" });
        Assert.Equal(2, files.Count);
        Assert.Contains(files, f => f.RelativePath == "上传/a.txt");
        Assert.Contains(files, f => f.RelativePath == "上传/sub/b.txt");
    }
}

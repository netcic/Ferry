using LineGuard.Core;

namespace LineGuard.Tests;

public class StoragePathTests
{
    private static readonly string Root = Path.Combine(Path.GetTempPath(), "lg-root");

    [Theory]
    // 相对跳转
    [InlineData("..")]
    [InlineData("../secret")]
    [InlineData("a/../../b")]
    [InlineData("..\\..\\Windows")]
    [InlineData("a/./b")]
    [InlineData(".")]
    // 盘符 / ADS（含冒号）
    [InlineData("C:/Windows/System32")]
    [InlineData("C:\\Windows")]
    [InlineData("a/b:c")]
    [InlineData("file.txt:stream")]
    [InlineData("::$DATA")]
    // 保留名
    [InlineData("CON")]
    [InlineData("con")]
    [InlineData("PRN")]
    [InlineData("AUX")]
    [InlineData("NUL")]
    [InlineData("COM1")]
    [InlineData("com5.log")]
    [InlineData("LPT9")]
    [InlineData("dir/PRN.txt")]
    // 结尾点 / 段内非法空白
    [InlineData("file.")]
    [InlineData("dir./x")]
    [InlineData("dir /x")]
    [InlineData("a/\tb")]
    // 隐藏项
    [InlineData(".lineguard")]
    [InlineData(".hidden")]
    [InlineData("a/.secret/x")]
    // 非法字符
    [InlineData("a<b")]
    [InlineData("a>b")]
    [InlineData("a|b")]
    [InlineData("a?b")]
    [InlineData("a*b")]
    [InlineData("a\"b")]
    // 控制字符
    [InlineData("line\nbreak")]
    [InlineData("carriage\rreturn")]
    public void Resolve_RejectsMaliciousPaths(string input)
    {
        var result = StoragePath.Resolve(Root, input);
        Assert.False(result.Success, $"应当拒绝: {input}");
        Assert.NotNull(result.Error);
    }

    [Fact]
    public void Resolve_RejectsTooLongSegment()
    {
        var result = StoragePath.Resolve(Root, new string('a', 256));
        Assert.False(result.Success);
    }

    [Fact]
    public void Resolve_RejectsEmbeddedNull()
    {
        var result = StoragePath.Resolve(Root, "ab\0cd");
        Assert.False(result.Success);
    }

    [Theory]
    [InlineData(null)]
    [InlineData("")]
    [InlineData("   ")]
    [InlineData("a")]
    [InlineData("a/b/c")]
    [InlineData("a\\b\\c")]
    [InlineData("文档/报告 v2.txt")]
    [InlineData("/etc/passwd")] // 归一化后按相对路径处理，仍在根内
    public void Resolve_AcceptsSafePaths(string? input)
    {
        var result = StoragePath.Resolve(Root, input);
        Assert.True(result.Success, $"应当接受: {input}，错误: {result.Error}");
        Assert.True(StoragePath.IsWithinRoot(Root, result.FullPath));
    }

    [Fact]
    public void Resolve_TrimsOuterWhitespace()
    {
        // 整体首尾空白被裁剪（URL 查询参数常见），裁剪后按合法路径处理
        Assert.Equal("file", StoragePath.Resolve(Root, "file ").RelativePath);
        Assert.Equal("leading", StoragePath.Resolve(Root, " leading").RelativePath);
        Assert.Equal("tab", StoragePath.Resolve(Root, "tab\t").RelativePath);
    }

    [Fact]
    public void Resolve_BackslashesBecomeForwardSlash()
    {
        var result = StoragePath.Resolve(Root, "a\\b\\c.txt");
        Assert.True(result.Success);
        Assert.Equal("a/b/c.txt", result.RelativePath);
    }

    [Fact]
    public void Resolve_RootPathResolvesToEmptyRelative()
    {
        var result = StoragePath.Resolve(Root, "");
        Assert.True(result.Success);
        Assert.Equal(string.Empty, result.RelativePath);
    }

    [Fact]
    public void IsWithinRoot_Boundaries()
    {
        var root = Path.Combine(Path.GetTempPath(), "lg-a");
        Assert.True(StoragePath.IsWithinRoot(root, root));
        Assert.True(StoragePath.IsWithinRoot(root, Path.Combine(root, "child")));
        Assert.False(StoragePath.IsWithinRoot(root, Path.Combine(Path.GetTempPath(), "lg-a2")));
        Assert.False(StoragePath.IsWithinRoot(root, Path.GetTempPath()));
    }

    [Fact]
    public void MakeUnique_AppendsCounter()
    {
        var dir = Directory.CreateTempSubdirectory("lg-test-");
        try
        {
            var file = Path.Combine(dir.FullName, "a.txt");
            File.WriteAllText(file, "x");

            var first = StoragePath.MakeUnique(file);
            Assert.Equal("a (1).txt", Path.GetFileName(first));

            File.WriteAllText(first, "x");
            var second = StoragePath.MakeUnique(file);
            Assert.Equal("a (2).txt", Path.GetFileName(second));
        }
        finally
        {
            dir.Delete(true);
        }
    }

    [Fact]
    public void MakeUnique_ReturnsSameWhenFree()
    {
        var dir = Directory.CreateTempSubdirectory("lg-test-");
        try
        {
            var file = Path.Combine(dir.FullName, "free.txt");
            Assert.Equal(file, StoragePath.MakeUnique(file));
        }
        finally
        {
            dir.Delete(true);
        }
    }
}

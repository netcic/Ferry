using LineGuard.Core;
using LineGuard.Server;

namespace LineGuard.Tests;

public class RateLimiterTests
{
    [Fact]
    public void EnforcesLimitWithinWindow()
    {
        var limiter = new RateLimiter();
        var window = TimeSpan.FromMinutes(1);

        Assert.True(limiter.TryAcquire("ip", 3, window));
        Assert.True(limiter.TryAcquire("ip", 3, window));
        Assert.True(limiter.TryAcquire("ip", 3, window));
        Assert.False(limiter.TryAcquire("ip", 3, window));
    }

    [Fact]
    public void KeysAreIndependent()
    {
        var limiter = new RateLimiter();
        var window = TimeSpan.FromMinutes(1);

        Assert.True(limiter.TryAcquire("a", 1, window));
        Assert.False(limiter.TryAcquire("a", 1, window));
        Assert.True(limiter.TryAcquire("b", 1, window));
    }

    [Fact]
    public void NonPositiveLimitAlwaysAllows()
    {
        var limiter = new RateLimiter();
        for (var i = 0; i < 100; i++)
        {
            Assert.True(limiter.TryAcquire("ip", 0, TimeSpan.FromMinutes(1)));
        }
    }

    [Fact]
    public async Task WindowExpiryResetsCount()
    {
        var limiter = new RateLimiter();
        var window = TimeSpan.FromMilliseconds(150);

        Assert.True(limiter.TryAcquire("ip", 1, window));
        Assert.False(limiter.TryAcquire("ip", 1, window));

        await Task.Delay(300);
        Assert.True(limiter.TryAcquire("ip", 1, window));
    }
}

public class HumanizeTests
{
    [Theory]
    [InlineData(0, "0 B")]
    [InlineData(512, "512 B")]
    [InlineData(1023, "1023 B")]
    [InlineData(1024, "1 KB")]
    [InlineData(1536, "1.5 KB")]
    [InlineData(1048576, "1 MB")]
    [InlineData(1073741824, "1 GB")]
    [InlineData(1099511627776, "1 TB")]
    public void Size_Formats(long bytes, string expected)
    {
        Assert.Equal(expected, Humanize.Size(bytes));
    }
}

public class MimeTypesTests
{
    [Theory]
    [InlineData("photo.PNG", "image/png")]
    [InlineData("doc.pdf", "application/pdf")]
    [InlineData("noext", "application/octet-stream")]
    [InlineData("archive.zip", "application/zip")]
    public void ForName_Maps(string name, string expected)
    {
        Assert.Equal(expected, MimeTypes.ForName(name));
    }

    [Theory]
    // 危险类型预览时降级
    [InlineData("text/html", "")]
    [InlineData("image/svg+xml", "")]
    [InlineData("text/javascript", "")]
    // 安全类型可预览
    [InlineData("image/png", "image/png")]
    [InlineData("application/pdf", "application/pdf")]
    [InlineData("video/mp4", "video/mp4")]
    [InlineData("text/plain", "text/plain; charset=utf-8")]
    public void ForPreview_Filters(string mime, string expected)
    {
        Assert.Equal(expected, MimeTypes.ForPreview(mime));
    }

    [Theory]
    [InlineData("text/html", "application/octet-stream")]
    [InlineData("image/svg+xml", "application/octet-stream")]
    [InlineData("image/png", "image/png")]
    public void ForDownload_RewritesDangerous(string mime, string expected)
    {
        Assert.Equal(expected, MimeTypes.ForDownload(mime));
    }
}

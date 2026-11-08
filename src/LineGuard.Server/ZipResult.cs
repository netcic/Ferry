using System.IO.Compression;
using Microsoft.AspNetCore.Http;
using Microsoft.Net.Http.Headers;

namespace LineGuard.Server;

public sealed class ZipResult : IResult
{
    private readonly IReadOnlyList<(string RelativePath, string FullPath)> _files;
    private readonly string _downloadName;

    public ZipResult(IReadOnlyList<(string RelativePath, string FullPath)> files, string downloadName)
    {
        _files = files;
        _downloadName = downloadName;
    }

    public async Task ExecuteAsync(HttpContext httpContext)
    {
        var response = httpContext.Response;
        response.ContentType = "application/zip";

        var disposition = new ContentDispositionHeaderValue("attachment");
        disposition.SetHttpFileName(_downloadName);
        response.Headers.ContentDisposition = disposition.ToString();

        using var archive = new ZipArchive(response.Body, ZipArchiveMode.Create, leaveOpen: true);

        foreach (var (relativePath, fullPath) in _files)
        {
            var entryName = relativePath.Replace('\\', '/').TrimStart('/');
            if (entryName.Length == 0)
            {
                continue;
            }

            var entry = archive.CreateEntry(entryName, CompressionLevel.Fastest);
            await using var source = new FileStream(fullPath, FileMode.Open, FileAccess.Read, FileShare.ReadWrite, 81920, useAsync: true);
            await using var target = entry.Open();
            await source.CopyToAsync(target, httpContext.RequestAborted);
        }
    }
}

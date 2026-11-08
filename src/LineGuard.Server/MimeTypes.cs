namespace LineGuard.Server;

public static class MimeTypes
{
    private static readonly Dictionary<string, string> Map = new(StringComparer.OrdinalIgnoreCase)
    {
        [".txt"] = "text/plain",
        [".log"] = "text/plain",
        [".md"] = "text/plain",
        [".csv"] = "text/plain",
        [".ini"] = "text/plain",
        [".json"] = "application/json",
        [".xml"] = "application/xml",
        [".html"] = "text/html",
        [".htm"] = "text/html",
        [".css"] = "text/css",
        [".js"] = "text/javascript",
        [".mjs"] = "text/javascript",
        [".svg"] = "image/svg+xml",
        [".png"] = "image/png",
        [".jpg"] = "image/jpeg",
        [".jpeg"] = "image/jpeg",
        [".gif"] = "image/gif",
        [".webp"] = "image/webp",
        [".bmp"] = "image/bmp",
        [".ico"] = "image/x-icon",
        [".avif"] = "image/avif",
        [".pdf"] = "application/pdf",
        [".mp3"] = "audio/mpeg",
        [".wav"] = "audio/wav",
        [".ogg"] = "audio/ogg",
        [".flac"] = "audio/flac",
        [".m4a"] = "audio/mp4",
        [".mp4"] = "video/mp4",
        [".m4v"] = "video/mp4",
        [".webm"] = "video/webm",
        [".ogv"] = "video/ogg",
        [".mov"] = "video/quicktime",
        [".zip"] = "application/zip",
        [".7z"] = "application/x-7z-compressed",
        [".rar"] = "application/vnd.rar",
        [".gz"] = "application/gzip",
        [".exe"] = "application/octet-stream",
        [".doc"] = "application/msword",
        [".docx"] = "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        [".xls"] = "application/vnd.ms-excel",
        [".xlsx"] = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        [".ppt"] = "application/vnd.ms-powerpoint",
        [".pptx"] = "application/vnd.openxmlformats-officedocument.presentationml.presentation"
    };

    private static readonly HashSet<string> DangerousForDownload = new(StringComparer.OrdinalIgnoreCase)
    {
        "text/html",
        "application/xhtml+xml",
        "image/svg+xml",
        "application/xml",
        "text/xml",
        "text/css",
        "text/javascript",
        "application/javascript"
    };

    public static string ForName(string name)
    {
        var extension = Path.GetExtension(name);
        return Map.TryGetValue(extension, out var mime) ? mime : "application/octet-stream";
    }

    public static string ForPreview(string mime)
    {
        if (mime == "application/pdf")
        {
            return mime;
        }

        if (mime.StartsWith("image/", StringComparison.OrdinalIgnoreCase) && mime != "image/svg+xml")
        {
            return mime;
        }

        if (mime.StartsWith("audio/", StringComparison.OrdinalIgnoreCase) ||
            mime.StartsWith("video/", StringComparison.OrdinalIgnoreCase))
        {
            return mime;
        }

        if (mime == "text/plain")
        {
            return "text/plain; charset=utf-8";
        }

        return string.Empty;
    }

    public static string ForDownload(string mime)
    {
        return DangerousForDownload.Contains(mime) ? "application/octet-stream" : mime;
    }
}

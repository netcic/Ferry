using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using LineGuard.Core;
using Microsoft.AspNetCore.Builder;
using Microsoft.AspNetCore.Http;
using Microsoft.AspNetCore.WebUtilities;
using Microsoft.Net.Http.Headers;

namespace LineGuard.Server;

public static class ApiEndpoints
{
    public static void Map(WebApplication app, ServerContext services)
    {
        var settingsService = services.Settings;
        var auth = services.Auth;
        var storage = services.Storage;
        var audit = services.Audit;
        var uploadLimiter = services.UploadLimiter;

        app.MapGet("/", () => Embedded("index.html", "text/html; charset=utf-8"));
        app.MapGet("/index.html", () => Embedded("index.html", "text/html; charset=utf-8"));
        app.MapGet("/app.css", () => Embedded("app.css", "text/css; charset=utf-8"));
        app.MapGet("/app.js", () => Embedded("app.js", "text/javascript; charset=utf-8"));
        app.MapGet("/favicon.ico", () => Results.StatusCode(204));

        app.MapGet("/api/system/health", () =>
            Results.Json(new { status = "ok", version = VersionText }));

        app.MapGet("/api/system/info", () =>
        {
            var settings = settingsService.Current;
            var stats = storage.GetStats();
            return Results.Json(new
            {
                version = VersionText,
                siteName = settings.SiteName,
                anonymousUpload = settings.AnonymousUpload,
                requiresSetup = !auth.IsConfigured,
                maxUploadBytes = settings.MaxUploadBytes,
                defaultUploadFolder = settings.DefaultUploadFolder,
                storageRoot = settings.StorageRoot,
                usedBytes = stats.UsedBytes,
                freeBytes = stats.FreeBytes,
                localUrl = $"http://127.0.0.1:{settings.Port}",
                lanUrls = NetworkInfo.GetLanAddresses()
                    .Select(item => $"http://{item.Address}:{settings.Port}")
                    .ToArray()
            });
        });

        app.MapGet("/api/auth/me", (HttpContext context) =>
        {
            var session = auth.Validate(context.Request.Cookies[AuthenticationService.CookieName]);
            if (session is null)
            {
                return Results.Json(new { configured = auth.IsConfigured, authenticated = false });
            }

            return Results.Json(new
            {
                configured = true,
                authenticated = true,
                csrf = session.Csrf,
                expiresAt = session.ExpiresAt
            });
        });

        app.MapPost("/api/auth/setup", async (HttpContext context) =>
        {
            if (!IsLoopback(context))
            {
                return JsonError("请在主机上通过 127.0.0.1 完成初始化", StatusCodes.Status403Forbidden);
            }

            var request = await ReadJsonAsync<PasswordRequest>(context);
            if (request is null || string.IsNullOrWhiteSpace(request.Password))
            {
                return JsonError("密码不能为空", StatusCodes.Status400BadRequest);
            }

            if (request.Password.Length is < 8 or > 128)
            {
                return JsonError("密码长度需为 8–128 个字符", StatusCodes.Status400BadRequest);
            }

            if (!auth.Setup(request.Password))
            {
                return JsonError("管理员已初始化", StatusCodes.Status409Conflict);
            }

            await audit.WriteAsync("setup", "admin", "success", ClientIp(context), UserAgent(context));
            return Results.Json(new { ok = true });
        });

        app.MapPost("/api/auth/login", async (HttpContext context) =>
        {
            var request = await ReadJsonAsync<PasswordRequest>(context);
            if (request is null || string.IsNullOrEmpty(request.Password))
            {
                return JsonError("密码不能为空", StatusCodes.Status400BadRequest);
            }

            var result = auth.Login(request.Password, ClientIp(context));

            switch (result.Status)
            {
                case LoginStatus.NotConfigured:
                    return JsonError("管理员尚未初始化", StatusCodes.Status409Conflict);
                case LoginStatus.Locked:
                    await audit.WriteAsync("login", "admin", "locked", ClientIp(context), UserAgent(context));
                    return JsonError("登录失败次数过多，请 5 分钟后再试", StatusCodes.Status429TooManyRequests);
                case LoginStatus.Invalid:
                    await audit.WriteAsync("login", "admin", "invalid", ClientIp(context), UserAgent(context));
                    return JsonError("密码不正确", StatusCodes.Status401Unauthorized);
            }

            var session = result.Session!;
            context.Response.Cookies.Append(
                AuthenticationService.CookieName,
                session.Token,
                new CookieOptions
                {
                    HttpOnly = true,
                    SameSite = Microsoft.AspNetCore.Http.SameSiteMode.Strict,
                    Path = "/",
                    Expires = session.ExpiresAt,
                    IsEssential = true
                });

            await audit.WriteAsync("login", "admin", "success", ClientIp(context), UserAgent(context));
            return Results.Json(new { ok = true, csrf = session.Csrf, expiresAt = session.ExpiresAt });
        });

        app.MapPost("/api/auth/logout", async (HttpContext context) =>
        {
            var token = context.Request.Cookies[AuthenticationService.CookieName];
            auth.Logout(token);
            context.Response.Cookies.Delete(AuthenticationService.CookieName, new CookieOptions { Path = "/" });
            await audit.WriteAsync("logout", "admin", "success", ClientIp(context), UserAgent(context));
            return Results.Json(new { ok = true });
        });

        app.MapGet("/api/files", (HttpContext context) =>
        {
            try
            {
                return Results.Json(storage.List(Query(context, "path")));
            }
            catch (StorageException exception)
            {
                return JsonError(exception.Message, exception.StatusCode);
            }
        });

        app.MapGet("/api/files/download", (HttpContext context) =>
        {
            try
            {
                var file = storage.GetFile(Query(context, "path"));
                return Results.File(
                    file.FullPath,
                    MimeTypes.ForDownload(file.Entry.Mime),
                    file.Entry.Name,
                    enableRangeProcessing: true);
            }
            catch (StorageException exception)
            {
                return JsonError(exception.Message, exception.StatusCode);
            }
        });

        app.MapGet("/api/files/preview", (HttpContext context) =>
        {
            try
            {
                var file = storage.GetFile(Query(context, "path"));
                var previewType = MimeTypes.ForPreview(file.Entry.Mime);
                if (string.IsNullOrEmpty(previewType))
                {
                    return JsonError("该文件类型不支持预览", StatusCodes.Status415UnsupportedMediaType);
                }

                return Results.File(file.FullPath, previewType, enableRangeProcessing: true);
            }
            catch (StorageException exception)
            {
                return JsonError(exception.Message, exception.StatusCode);
            }
        });

        app.MapGet("/api/files/zip", (HttpContext context) =>
        {
            try
            {
                var paths = context.Request.Query["path"]
                    .Select(value => value ?? string.Empty)
                    .ToArray();
                if (paths.Length == 0)
                {
                    paths = new[] { string.Empty };
                }

                var files = storage.CollectFilesForZip(paths);
                if (files.Count == 0)
                {
                    return JsonError("没有可压缩的文件", StatusCodes.Status404NotFound);
                }

                var name = paths.Length == 1 && paths[0].Length > 0
                    ? Path.GetFileName(paths[0]) + ".zip"
                    : $"LineGuard-{DateTime.Now:yyyyMMdd-HHmm}.zip";

                return new ZipResult(files, name);
            }
            catch (StorageException exception)
            {
                return JsonError(exception.Message, exception.StatusCode);
            }
        });

        app.MapPost("/api/files/folder", async (HttpContext context) =>
        {
            var guard = RequireAdmin(context, auth, requireCsrf: true);
            if (guard.Error is not null)
            {
                return guard.Error;
            }

            var request = await ReadJsonAsync<FolderRequest>(context);
            if (request is null || string.IsNullOrWhiteSpace(request.Name))
            {
                return JsonError("目录名不能为空", StatusCodes.Status400BadRequest);
            }

            try
            {
                var entry = storage.CreateFolder(request.Path, request.Name);
                await audit.WriteAsync("mkdir", entry.Path, "success", ClientIp(context), UserAgent(context));
                return Results.Json(new { ok = true, entry });
            }
            catch (StorageException exception)
            {
                await audit.WriteAsync("mkdir", request.Path ?? string.Empty, "fail", ClientIp(context), UserAgent(context));
                return JsonError(exception.Message, exception.StatusCode);
            }
        });

        app.MapPost("/api/files/rename", async (HttpContext context) =>
        {
            var guard = RequireAdmin(context, auth, requireCsrf: true);
            if (guard.Error is not null)
            {
                return guard.Error;
            }

            var request = await ReadJsonAsync<RenameRequest>(context);
            if (request is null || string.IsNullOrWhiteSpace(request.Path) || string.IsNullOrWhiteSpace(request.Name))
            {
                return JsonError("重命名参数不完整", StatusCodes.Status400BadRequest);
            }

            try
            {
                var entry = storage.Rename(request.Path, request.Name);
                await audit.WriteAsync("rename", entry.Path, "success", ClientIp(context), UserAgent(context));
                return Results.Json(new { ok = true, entry });
            }
            catch (StorageException exception)
            {
                return JsonError(exception.Message, exception.StatusCode);
            }
        });

        app.MapPost("/api/files/move", async (HttpContext context) =>
        {
            var guard = RequireAdmin(context, auth, requireCsrf: true);
            if (guard.Error is not null)
            {
                return guard.Error;
            }

            var request = await ReadJsonAsync<MoveRequest>(context);
            if (request is null || string.IsNullOrWhiteSpace(request.Path))
            {
                return JsonError("移动参数不完整", StatusCodes.Status400BadRequest);
            }

            try
            {
                var entry = storage.Move(request.Path, request.Target ?? string.Empty);
                await audit.WriteAsync("move", entry.Path, "success", ClientIp(context), UserAgent(context));
                return Results.Json(new { ok = true, entry });
            }
            catch (StorageException exception)
            {
                return JsonError(exception.Message, exception.StatusCode);
            }
        });

        app.MapPost("/api/files/delete", async (HttpContext context) =>
        {
            var guard = RequireAdmin(context, auth, requireCsrf: true);
            if (guard.Error is not null)
            {
                return guard.Error;
            }

            var request = await ReadJsonAsync<DeleteRequest>(context);
            if (request?.Paths is null || request.Paths.Length == 0)
            {
                return JsonError("请选择要删除的文件", StatusCodes.Status400BadRequest);
            }

            var results = new List<object>();
            foreach (var path in request.Paths)
            {
                try
                {
                    var item = storage.Trash(path);
                    await audit.WriteAsync("delete", path, "success", ClientIp(context), UserAgent(context), item.Size);
                    results.Add(new { path, ok = true, item });
                }
                catch (StorageException exception)
                {
                    await audit.WriteAsync("delete", path, "fail", ClientIp(context), UserAgent(context));
                    results.Add(new { path, ok = false, error = exception.Message });
                }
            }

            return Results.Json(new { ok = true, items = results });
        });

        app.MapPost("/api/files/upload", async (HttpContext context) =>
        {
            var settings = settingsService.Current;
            var session = auth.Validate(context.Request.Cookies[AuthenticationService.CookieName]);

            if (session is null && !settings.AnonymousUpload)
            {
                return JsonError("匿名上传已关闭", StatusCodes.Status401Unauthorized);
            }

            if (session is null)
            {
                if (!uploadLimiter.TryAcquire(ClientIp(context), settings.AnonymousUploadRatePerMinute, TimeSpan.FromMinutes(1)))
                {
                    await audit.WriteAsync("upload", string.Empty, "ratelimited", ClientIp(context), UserAgent(context));
                    return JsonError("上传过于频繁，请稍后再试", StatusCodes.Status429TooManyRequests);
                }
            }
            else if (!CsrfOk(context, session))
            {
                return JsonError("CSRF 校验失败", StatusCodes.Status403Forbidden);
            }

            var contentType = context.Request.ContentType;
            if (contentType is null || !contentType.StartsWith("multipart/form-data", StringComparison.OrdinalIgnoreCase))
            {
                return JsonError("需要 multipart/form-data 请求", StatusCodes.Status415UnsupportedMediaType);
            }

            string? tempFile = null;
            string? uploadedName = null;
            string? directory = null;
            long written = 0;

            try
            {
                var boundary = HeaderUtilities.RemoveQuotes(MediaTypeHeaderValue.Parse(contentType).Boundary).Value;
                if (string.IsNullOrWhiteSpace(boundary))
                {
                    return JsonError("缺少 multipart 边界", StatusCodes.Status400BadRequest);
                }

                Directory.CreateDirectory(storage.TempRoot);
                tempFile = Path.Combine(storage.TempRoot, Guid.NewGuid().ToString("N") + ".part");

                var reader = new MultipartReader(boundary, context.Request.Body);
                while (true)
                {
                    var section = await reader.ReadNextSectionAsync(context.RequestAborted);
                    if (section is null)
                    {
                        break;
                    }

                    var disposition = section.GetContentDispositionHeader();
                    if (disposition is null)
                    {
                        continue;
                    }

                    if (disposition.Name.HasValue && disposition.Name.Value == "path")
                    {
                        directory = (await ReadSectionText(section, context.RequestAborted)).Trim();
                        continue;
                    }

                    if (disposition.FileName.HasValue || disposition.FileNameStar.HasValue)
                    {
                        uploadedName = DecodeFileName(disposition);
                        await using var output = new FileStream(tempFile, FileMode.Create, FileAccess.Write, FileShare.None, 81920, useAsync: true);
                        var buffer = new byte[81920];
                        while (true)
                        {
                            var read = await section.Body.ReadAsync(buffer.AsMemory(0, buffer.Length), context.RequestAborted);
                            if (read <= 0)
                            {
                                break;
                            }

                            written += read;
                            if (settings.MaxUploadBytes > 0 && written > settings.MaxUploadBytes)
                            {
                                return JsonError("文件超过单文件大小限制", StatusCodes.Status413PayloadTooLarge);
                            }

                            await output.WriteAsync(buffer.AsMemory(0, read), context.RequestAborted);
                        }
                    }
                }

                if (uploadedName is null)
                {
                    return JsonError("未找到上传文件", StatusCodes.Status400BadRequest);
                }

                var entry = storage.CommitUpload(directory, tempFile, uploadedName);
                tempFile = null;
                await audit.WriteAsync("upload", entry.Path, "success", ClientIp(context), UserAgent(context), entry.Size);
                return Results.Json(new { ok = true, entry });
            }
            catch (StorageException exception)
            {
                await audit.WriteAsync("upload", directory ?? string.Empty, "fail", ClientIp(context), UserAgent(context), written);
                return JsonError(exception.Message, exception.StatusCode);
            }
            catch (IOException exception)
            {
                return JsonError("上传失败：" + exception.Message, StatusCodes.Status500InternalServerError);
            }
            catch (FormatException)
            {
                return JsonError("multipart 请求格式错误", StatusCodes.Status400BadRequest);
            }
            finally
            {
                if (tempFile is not null)
                {
                    TryDelete(tempFile);
                }
            }
        });

        app.MapGet("/api/trash", (HttpContext context) =>
        {
            var guard = RequireAdmin(context, auth, requireCsrf: false);
            if (guard.Error is not null)
            {
                return guard.Error;
            }

            return Results.Json(new { items = storage.ListTrash() });
        });

        app.MapPost("/api/trash/restore", async (HttpContext context) =>
        {
            var guard = RequireAdmin(context, auth, requireCsrf: true);
            if (guard.Error is not null)
            {
                return guard.Error;
            }

            var request = await ReadJsonAsync<TrashIdRequest>(context);
            if (request is null || string.IsNullOrWhiteSpace(request.Id))
            {
                return JsonError("回收站标识不能为空", StatusCodes.Status400BadRequest);
            }

            try
            {
                var restored = storage.Restore(request.Id);
                await audit.WriteAsync("restore", restored, "success", ClientIp(context), UserAgent(context));
                return Results.Json(new { ok = true, path = restored });
            }
            catch (StorageException exception)
            {
                return JsonError(exception.Message, exception.StatusCode);
            }
        });

        app.MapPost("/api/trash/purge", async (HttpContext context) =>
        {
            var guard = RequireAdmin(context, auth, requireCsrf: true);
            if (guard.Error is not null)
            {
                return guard.Error;
            }

            var request = await ReadJsonAsync<TrashIdRequest>(context);
            if (request is null || string.IsNullOrWhiteSpace(request.Id))
            {
                return JsonError("回收站标识不能为空", StatusCodes.Status400BadRequest);
            }

            try
            {
                storage.Purge(request.Id);
                await audit.WriteAsync("purge", request.Id, "success", ClientIp(context), UserAgent(context));
                return Results.Json(new { ok = true });
            }
            catch (StorageException exception)
            {
                return JsonError(exception.Message, exception.StatusCode);
            }
        });

        app.MapPost("/api/trash/clear", async (HttpContext context) =>
        {
            var guard = RequireAdmin(context, auth, requireCsrf: true);
            if (guard.Error is not null)
            {
                return guard.Error;
            }

            var items = storage.ListTrash();
            foreach (var item in items)
            {
                try
                {
                    storage.Purge(item.Id);
                }
                catch (StorageException)
                {
                }
            }

            await audit.WriteAsync("purge-all", $"{items.Count} items", "success", ClientIp(context), UserAgent(context));
            return Results.Json(new { ok = true, count = items.Count });
        });

        app.MapGet("/api/audit", async (HttpContext context) =>
        {
            var guard = RequireAdmin(context, auth, requireCsrf: false);
            if (guard.Error is not null)
            {
                return guard.Error;
            }

            var limit = int.TryParse(Query(context, "limit"), out var parsed) ? parsed : 200;
            var entries = await audit.ReadRecentAsync(limit);
            return Results.Json(new { entries });
        });

        app.MapFallback("/api/{**path}", () =>
            JsonError("接口不存在", StatusCodes.Status404NotFound));
    }

    private static string VersionText
    {
        get
        {
            var assembly = typeof(ApiEndpoints).Assembly;
            var informational = assembly.GetCustomAttribute<AssemblyInformationalVersionAttribute>()?.InformationalVersion;
            if (!string.IsNullOrWhiteSpace(informational))
            {
                return informational.Split('+')[0];
            }

            return assembly.GetName().Version?.ToString(3) ?? "0.1.0";
        }
    }

    private static IResult Embedded(string name, string contentType)
    {
        var stream = typeof(ApiEndpoints).Assembly.GetManifestResourceStream($"wwwroot/{name}");
        if (stream is null)
        {
            return Results.NotFound();
        }

        return Results.Stream(stream, contentType);
    }

    private sealed record PasswordRequest(string Password);

    private sealed record FolderRequest(string? Path, string Name);

    private sealed record RenameRequest(string Path, string Name);

    private sealed record MoveRequest(string Path, string? Target);

    private sealed record DeleteRequest(string[] Paths);

    private sealed record TrashIdRequest(string Id);

    private sealed record GuardResult(Session? Session, IResult? Error);

    private static GuardResult RequireAdmin(HttpContext context, AuthenticationService auth, bool requireCsrf)
    {
        var session = auth.Validate(context.Request.Cookies[AuthenticationService.CookieName]);
        if (session is null)
        {
            return new GuardResult(null, JsonError("需要管理员登录", StatusCodes.Status401Unauthorized));
        }

        if (requireCsrf && !CsrfOk(context, session))
        {
            return new GuardResult(null, JsonError("CSRF 校验失败", StatusCodes.Status403Forbidden));
        }

        return new GuardResult(session, null);
    }

    private static bool CsrfOk(HttpContext context, Session session)
    {
        var header = context.Request.Headers["X-LG-CSRF"].ToString();
        return !string.IsNullOrEmpty(header) && header == session.Csrf;
    }

    private static bool IsLoopback(HttpContext context)
    {
        var remote = context.Connection.RemoteIpAddress;
        if (remote is null)
        {
            return false;
        }

        if (remote.AddressFamily == AddressFamily.InterNetworkV6 && remote.IsIPv4MappedToIPv6)
        {
            remote = remote.MapToIPv4();
        }

        return remote.Equals(IPAddress.Loopback) || remote.Equals(IPAddress.IPv6Loopback);
    }

    private static string ClientIp(HttpContext context)
    {
        return context.Connection.RemoteIpAddress?.ToString() ?? "unknown";
    }

    private static string UserAgent(HttpContext context)
    {
        return context.Request.Headers.UserAgent.ToString();
    }

    private static string Query(HttpContext context, string name)
    {
        return context.Request.Query.TryGetValue(name, out var value) ? value.ToString() : string.Empty;
    }

    private static async Task<T?> ReadJsonAsync<T>(HttpContext context)
    {
        try
        {
            return await context.Request.ReadFromJsonAsync<T>(context.RequestAborted);
        }
        catch (Exception)
        {
            return default;
        }
    }

    private static async Task<string> ReadSectionText(MultipartSection section, CancellationToken cancellationToken)
    {
        using var reader = new StreamReader(section.Body, Encoding.UTF8);
        return await reader.ReadToEndAsync(cancellationToken);
    }

    private static string DecodeFileName(ContentDispositionHeaderValue disposition)
    {
        var value = disposition.FileNameStar.HasValue
            ? disposition.FileNameStar.Value
            : disposition.FileName.Value;

        if (string.IsNullOrWhiteSpace(value))
        {
            return "unnamed";
        }

        value = value.Trim('"');
        try
        {
            return Uri.UnescapeDataString(value);
        }
        catch (Exception)
        {
            return value;
        }
    }

    private static void TryDelete(string path)
    {
        try
        {
            if (File.Exists(path))
            {
                File.Delete(path);
            }
        }
        catch (IOException)
        {
        }
    }

    private static IResult JsonError(string message, int statusCode)
    {
        return Results.Json(new { error = message }, statusCode: statusCode);
    }
}

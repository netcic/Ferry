using System.Text.Json;

namespace LineGuard.Server;

public sealed record AuditEntry(
    DateTimeOffset Time,
    string Action,
    string Target,
    string Result,
    string Ip,
    string UserAgent,
    long Bytes);

public sealed class AuditService
{
    private static readonly JsonSerializerOptions JsonOptions = new(JsonSerializerDefaults.Web);
    private readonly string _directory;
    private readonly SemaphoreSlim _gate = new(1, 1);

    public AuditService(string storageRoot)
    {
        _directory = Path.Combine(storageRoot, ".lineguard", "audit");
        Directory.CreateDirectory(_directory);
    }

    public async Task WriteAsync(
        string action,
        string target,
        string result,
        string ip,
        string userAgent,
        long bytes = 0,
        CancellationToken cancellationToken = default)
    {
        var now = DateTimeOffset.Now;
        var entry = new AuditEntry(now, action, target, result, ip, userAgent, bytes);
        var file = Path.Combine(_directory, $"{now:yyyyMM}.jsonl");
        var line = JsonSerializer.Serialize(entry, JsonOptions) + Environment.NewLine;

        await _gate.WaitAsync(cancellationToken);
        try
        {
            await File.AppendAllTextAsync(file, line, cancellationToken);
        }
        catch (IOException)
        {
            // 审计写入失败不应影响主流程。
        }
        finally
        {
            _gate.Release();
        }
    }

    public async Task<IReadOnlyList<AuditEntry>> ReadRecentAsync(int limit, CancellationToken cancellationToken = default)
    {
        var file = Path.Combine(_directory, $"{DateTimeOffset.Now:yyyyMM}.jsonl");
        if (!File.Exists(file))
        {
            return Array.Empty<AuditEntry>();
        }

        string[] lines;
        try
        {
            lines = await File.ReadAllLinesAsync(file, cancellationToken);
        }
        catch (IOException)
        {
            return Array.Empty<AuditEntry>();
        }

        var entries = new List<AuditEntry>();
        foreach (var line in lines.TakeLast(Math.Clamp(limit, 1, 1000)))
        {
            try
            {
                var entry = JsonSerializer.Deserialize<AuditEntry>(line, JsonOptions);
                if (entry is not null)
                {
                    entries.Add(entry);
                }
            }
            catch (JsonException)
            {
                // 跳过损坏的行。
            }
        }

        entries.Reverse();
        return entries;
    }
}

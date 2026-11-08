using System.Collections.Concurrent;
using System.Text.Json;
using LineGuard.Core;

namespace LineGuard.Server;

public sealed record Session(string Token, string Csrf, DateTimeOffset ExpiresAt);

public sealed record LoginResult(LoginStatus Status, Session? Session);

public enum LoginStatus
{
    Ok,
    NotConfigured,
    Invalid,
    Locked
}

public sealed class AuthState
{
    public string Hash { get; set; } = string.Empty;
    public DateTimeOffset CreatedAt { get; set; } = DateTimeOffset.UtcNow;
}

public sealed class AuthenticationService
{
    public const string CookieName = "lg_session";

    private const int MaxFailures = 5;
    private static readonly TimeSpan LockDuration = TimeSpan.FromMinutes(5);

    private readonly string _authFile;
    private readonly int _sessionMinutes;
    private readonly ConcurrentDictionary<string, Session> _sessions = new();
    private readonly ConcurrentDictionary<string, Attempt> _attempts = new();
    private readonly object _fileGate = new();
    private AuthState? _state;

    public AuthenticationService(string? authFile = null, int sessionMinutes = 480)
    {
        _authFile = authFile ?? AppPaths.AuthFile;
        _sessionMinutes = sessionMinutes;
        Load();
    }

    public bool IsConfigured
    {
        get
        {
            lock (_fileGate)
            {
                return _state is not null;
            }
        }
    }

    public bool Setup(string password)
    {
        lock (_fileGate)
        {
            if (_state is not null)
            {
                return false;
            }

            var state = new AuthState
            {
                Hash = Crypto.HashPassword(password),
                CreatedAt = DateTimeOffset.UtcNow
            };

            Directory.CreateDirectory(Path.GetDirectoryName(_authFile)!);
            var temp = _authFile + ".tmp";
            File.WriteAllText(temp, JsonSerializer.Serialize(state, new JsonSerializerOptions(JsonSerializerDefaults.Web) { WriteIndented = true }));
            File.Move(temp, _authFile, true);
            _state = state;
            return true;
        }
    }

    public LoginResult Login(string password, string clientKey)
    {
        var now = DateTimeOffset.UtcNow;
        var attempt = _attempts.GetOrAdd(clientKey, _ => new Attempt());

        lock (attempt)
        {
            if (attempt.LockedUntil > now)
            {
                return new LoginResult(LoginStatus.Locked, null);
            }

            if (!IsConfigured)
            {
                return new LoginResult(LoginStatus.NotConfigured, null);
            }

            var state = _state!;
            if (!Crypto.VerifyPassword(state.Hash, password))
            {
                attempt.Failures++;
                if (attempt.Failures >= MaxFailures)
                {
                    attempt.Failures = 0;
                    attempt.LockedUntil = now.Add(LockDuration);
                }

                return new LoginResult(LoginStatus.Invalid, null);
            }

            attempt.Failures = 0;
        }

        var session = new Session(
            Crypto.NewToken(),
            Crypto.NewToken(),
            now.AddMinutes(_sessionMinutes));

        _sessions[session.Token] = session;
        CleanupExpired(now);
        return new LoginResult(LoginStatus.Ok, session);
    }

    public Session? Validate(string? token)
    {
        if (string.IsNullOrEmpty(token))
        {
            return null;
        }

        if (!_sessions.TryGetValue(token, out var session))
        {
            return null;
        }

        if (session.ExpiresAt <= DateTimeOffset.UtcNow)
        {
            _sessions.TryRemove(token, out _);
            return null;
        }

        return session;
    }

    public void Logout(string? token)
    {
        if (!string.IsNullOrEmpty(token))
        {
            _sessions.TryRemove(token, out _);
        }
    }

    private void Load()
    {
        try
        {
            if (!File.Exists(_authFile))
            {
                return;
            }

            var json = File.ReadAllText(_authFile);
            _state = JsonSerializer.Deserialize<AuthState>(json, new JsonSerializerOptions(JsonSerializerDefaults.Web));
        }
        catch (Exception)
        {
            _state = null;
        }
    }

    private void CleanupExpired(DateTimeOffset now)
    {
        foreach (var entry in _sessions)
        {
            if (entry.Value.ExpiresAt <= now)
            {
                _sessions.TryRemove(entry.Key, out _);
            }
        }

        if (_attempts.Count > 10000)
        {
            _attempts.Clear();
        }
    }

    private sealed class Attempt
    {
        public int Failures;
        public DateTimeOffset LockedUntil;
    }
}

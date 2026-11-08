using LineGuard.Server;

namespace LineGuard.Tests;

public class AuthServiceTests : IDisposable
{
    private readonly string _dir = Path.Combine(Path.GetTempPath(), "lg-auth-" + Guid.NewGuid().ToString("N"));
    private readonly AuthenticationService _auth;

    public AuthServiceTests()
    {
        Directory.CreateDirectory(_dir);
        _auth = new AuthenticationService(Path.Combine(_dir, "auth.json"), sessionMinutes: 30);
    }

    public void Dispose()
    {
        try { Directory.Delete(_dir, true); } catch (IOException) { }
    }

    [Fact]
    public void Login_BeforeSetup_ReturnsNotConfigured()
    {
        Assert.False(_auth.IsConfigured);
        Assert.Equal(LoginStatus.NotConfigured, _auth.Login("pw", "ip1").Status);
    }

    [Fact]
    public void Setup_OnlyOnce()
    {
        Assert.True(_auth.Setup("password123"));
        Assert.False(_auth.Setup("other"));
        Assert.True(_auth.IsConfigured);
    }

    [Fact]
    public void Login_Success_ReturnsValidSession()
    {
        _auth.Setup("password123");
        var result = _auth.Login("password123", "ip1");

        Assert.Equal(LoginStatus.Ok, result.Status);
        Assert.NotNull(result.Session);
        Assert.NotNull(_auth.Validate(result.Session!.Token));
        Assert.NotEqual(result.Session.Token, result.Session.Csrf);
    }

    [Fact]
    public void Login_WrongPassword_ReturnsInvalid()
    {
        _auth.Setup("password123");
        Assert.Equal(LoginStatus.Invalid, _auth.Login("nope", "ip1").Status);
    }

    [Fact]
    public void Login_LocksAfterFiveFailures()
    {
        _auth.Setup("password123");
        for (var i = 0; i < 5; i++)
        {
            Assert.Equal(LoginStatus.Invalid, _auth.Login("bad", "ip1").Status);
        }

        // 锁定后即使密码正确也拒绝
        Assert.Equal(LoginStatus.Locked, _auth.Login("password123", "ip1").Status);
        // 其他来源不受影响
        Assert.Equal(LoginStatus.Ok, _auth.Login("password123", "ip2").Status);
    }

    [Fact]
    public void Logout_InvalidatesSession()
    {
        _auth.Setup("password123");
        var session = _auth.Login("password123", "ip1").Session!;
        _auth.Logout(session.Token);
        Assert.Null(_auth.Validate(session.Token));
    }

    [Fact]
    public void Validate_UnknownTokenReturnsNull()
    {
        Assert.Null(_auth.Validate("does-not-exist"));
        Assert.Null(_auth.Validate(null));
    }

    [Fact]
    public void State_PersistsAcrossInstances()
    {
        _auth.Setup("password123");
        var reloaded = new AuthenticationService(Path.Combine(_dir, "auth.json"));
        Assert.True(reloaded.IsConfigured);
        Assert.Equal(LoginStatus.Ok, reloaded.Login("password123", "ip1").Status);
    }
}

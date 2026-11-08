using LineGuard.Core;

namespace LineGuard.Tests;

public class CryptoTests
{
    [Fact]
    public void HashAndVerify_RoundTrip()
    {
        var hash = Crypto.HashPassword("p@ssw0rd-测试");
        Assert.True(Crypto.VerifyPassword(hash, "p@ssw0rd-测试"));
    }

    [Fact]
    public void Verify_WrongPasswordFails()
    {
        var hash = Crypto.HashPassword("correct");
        Assert.False(Crypto.VerifyPassword(hash, "wrong"));
    }

    [Fact]
    public void Hash_UsesRandomSalt()
    {
        var a = Crypto.HashPassword("same");
        var b = Crypto.HashPassword("same");
        Assert.NotEqual(a, b);
    }

    [Theory]
    [InlineData("")]
    [InlineData("garbage")]
    [InlineData("pbkdf2-sha256$abc$!!$xx")]
    [InlineData("md5$210000$c2FsdA==$aGFzaA==")]
    [InlineData("pbkdf2-sha256$500$c2FsdA==$aGFzaGFzaGFzaGFzaGFzaGFzaGFzaGFzaGE=")] // 迭代次数过低
    public void Verify_MalformedStoredFails(string stored)
    {
        Assert.False(Crypto.VerifyPassword(stored, "any"));
    }

    [Fact]
    public void NewToken_IsUrlSafeAndUnique()
    {
        var a = Crypto.NewToken();
        var b = Crypto.NewToken();
        Assert.NotEqual(a, b);
        Assert.DoesNotContain('+', a);
        Assert.DoesNotContain('/', a);
        Assert.DoesNotContain('=', a);
        Assert.True(a.Length >= 40);
    }
}

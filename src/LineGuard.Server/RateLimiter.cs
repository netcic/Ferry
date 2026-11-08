using System.Collections.Concurrent;

namespace LineGuard.Server;

public sealed class RateLimiter
{
    private readonly ConcurrentDictionary<string, Counter> _counters = new();

    public bool TryAcquire(string key, int limit, TimeSpan window)
    {
        if (limit <= 0)
        {
            return true;
        }

        if (_counters.Count > 10000)
        {
            _counters.Clear();
        }

        var counter = _counters.GetOrAdd(key, _ => new Counter { Start = DateTimeOffset.UtcNow });

        lock (counter)
        {
            var now = DateTimeOffset.UtcNow;
            if (now - counter.Start >= window)
            {
                counter.Start = now;
                counter.Count = 0;
            }

            if (counter.Count >= limit)
            {
                return false;
            }

            counter.Count++;
            return true;
        }
    }

    private sealed class Counter
    {
        public DateTimeOffset Start;
        public int Count;
    }
}

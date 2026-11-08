using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;

namespace LineGuard.Core;

public sealed record LanAddress(string InterfaceName, string Address);

public static class NetworkInfo
{
    public static IReadOnlyList<LanAddress> GetLanAddresses()
    {
        var addresses = new List<LanAddress>();

        foreach (var adapter in NetworkInterface.GetAllNetworkInterfaces())
        {
            if (adapter.OperationalStatus != OperationalStatus.Up)
            {
                continue;
            }

            if (adapter.NetworkInterfaceType is NetworkInterfaceType.Loopback or NetworkInterfaceType.Tunnel)
            {
                continue;
            }

            foreach (var unicast in adapter.GetIPProperties().UnicastAddresses)
            {
                if (unicast.Address.AddressFamily != AddressFamily.InterNetwork)
                {
                    continue;
                }

                if (IPAddress.IsLoopback(unicast.Address))
                {
                    continue;
                }

                var address = unicast.Address.ToString();
                if (address.StartsWith("169.254.", StringComparison.Ordinal))
                {
                    continue;
                }

                addresses.Add(new LanAddress(adapter.Name, address));
            }
        }

        return addresses
            .DistinctBy(item => item.Address)
            .OrderBy(item => item.InterfaceName)
            .ToList();
    }
}

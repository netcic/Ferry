use std::net::IpAddr;

use serde::Serialize;

/// 一张可用网卡：网卡名称 + 局域网 IPv4 地址。
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LanInterface {
    pub name: String,
    pub address: String,
}

/// 与 .NET `NetworkInfo.GetLanAddresses` 对齐：IPv4、非回环、排除 169.254 链路本地地址。
pub fn lan_interfaces() -> Vec<LanInterface> {
    let Ok(interfaces) = if_addrs::get_if_addrs() else {
        return Vec::new();
    };

    let mut result: Vec<LanInterface> = interfaces
        .into_iter()
        .filter(|interface| !interface.is_loopback())
        .filter_map(|interface| match interface.ip() {
            IpAddr::V4(address) => {
                let text = address.to_string();
                if text.starts_with("169.254.") {
                    None
                } else {
                    Some(LanInterface {
                        name: interface.name.clone(),
                        address: text,
                    })
                }
            }
            IpAddr::V6(_) => None,
        })
        .collect();

    result.sort_by(|left, right| left.address.cmp(&right.address));
    result.dedup_by(|left, right| left.address == right.address);
    result
}

/// 仅返回局域网 IPv4 地址列表。
pub fn lan_addresses() -> Vec<String> {
    lan_interfaces()
        .into_iter()
        .map(|interface| interface.address)
        .collect()
}

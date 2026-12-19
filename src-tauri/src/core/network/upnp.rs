use serde::{Deserialize, Serialize};
use std::net::SocketAddrV4;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpnpPortMappingResult {
    pub success: bool,
    pub external_ip: Option<String>,
    pub port: u16,
    pub message: String,
}

fn is_non_public_ipv4(ip: std::net::Ipv4Addr) -> bool {
    let octets = ip.octets();
    ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || (octets[0] == 100 && (octets[1] & 0b1100_0000) == 0b0100_0000)
}

fn gateway_search_options(local_ip: Option<std::net::Ipv4Addr>) -> igd_next::SearchOptions {
    let mut opts = igd_next::SearchOptions::default();
    if let Some(ip) = local_ip {
        opts.bind_addr = std::net::SocketAddr::V4(SocketAddrV4::new(ip, 0));
    }
    opts
}

pub async fn open_port_upnp(local_port: u16, lease_duration_secs: u32) -> UpnpPortMappingResult {
    tokio::task::spawn_blocking(move || {
        let local_ip = match local_ip_address() {
            Some(ip) => ip,
            None => {
                return UpnpPortMappingResult {
                    success: false,
                    external_ip: None,
                    port: local_port,
                    message: "Não foi possível determinar o endereço IP local".into(),
                };
            }
        };
        let gateway = match igd_next::search_gateway(gateway_search_options(Some(local_ip)))
            .or_else(|_| igd_next::search_gateway(Default::default()))
        {
            Ok(gw) => gw,
            Err(e) => {
                return UpnpPortMappingResult {
                    success: false,
                    external_ip: None,
                    port: local_port,
                    message: format!("Roteador/Gateway UPnP não encontrado: {e}"),
                };
            }
        };

        let local_addr = SocketAddrV4::new(local_ip, local_port);
        let desc = "Luxmc Minecraft server";
        let add_result = gateway
            .add_port(
                igd_next::PortMappingProtocol::TCP,
                local_port,
                std::net::SocketAddr::V4(local_addr),
                lease_duration_secs,
                desc,
            )
            .or_else(|err| match err {
                igd_next::AddPortError::OnlyPermanentLeasesSupported => gateway.add_port(
                    igd_next::PortMappingProtocol::TCP,
                    local_port,
                    std::net::SocketAddr::V4(local_addr),
                    0,
                    desc,
                ),
                other => Err(other),
            });

        match add_result {
            Ok(()) => {
                let raw_ip = gateway.get_external_ip().ok();
                let ext_ip = raw_ip.map(|ip| ip.to_string());
                let cgnat_warning = match raw_ip {
                    Some(std::net::IpAddr::V4(v4)) if is_non_public_ipv4(v4) => {
                        " (Aviso: sua operadora usa CGNAT/duplo NAT; prefira a Sala LAN P2P do Luxmc para jogar sem abrir portas)"
                    }
                    _ => "",
                };
                UpnpPortMappingResult {
                    success: true,
                    external_ip: ext_ip,
                    port: local_port,
                    message: format!("Porta {} aberta com sucesso via UPnP!{}", local_port, cgnat_warning),
                }
            }
            Err(e) => UpnpPortMappingResult {
                success: false,
                external_ip: None,
                port: local_port,
                message: format!("Falha ao adicionar redirecionamento UPnP: {e}"),
            },
        }
    })
    .await
    .unwrap_or_else(|e| UpnpPortMappingResult {
        success: false,
        external_ip: None,
        port: local_port,
        message: format!("Erro interno ao executar UPnP: {e}"),
    })
}

pub async fn close_port_upnp(port: u16) -> bool {
    tokio::task::spawn_blocking(move || {
        if let Ok(gateway) = igd_next::search_gateway(Default::default()) {
            gateway
                .remove_port(igd_next::PortMappingProtocol::TCP, port)
                .is_ok()
        } else {
            false
        }
    })
    .await
    .unwrap_or(false)
}

pub async fn close_owned_minecraft_port_upnp(port: u16) -> bool {
    tokio::task::spawn_blocking(move || {
        let Ok(gateway) = igd_next::search_gateway(Default::default()) else {
            return false;
        };
        let local_ip = local_ip_address().map(|ip| ip.to_string());
        for index in 0..4096 {
            match gateway.get_generic_port_mapping_entry(index) {
                Ok(entry)
                    if entry.protocol == igd_next::PortMappingProtocol::TCP
                        && entry.external_port == port
                        && entry.internal_port == port
                        && entry.port_mapping_description == "Luxmc Minecraft server"
                        && entry.enabled
                        && local_ip.as_deref() == Some(entry.internal_client.as_str()) =>
                {
                    return gateway
                        .remove_port(igd_next::PortMappingProtocol::TCP, port)
                        .is_ok();
                }
                Ok(_) => {}
                Err(igd_next::GetGenericPortMappingEntryError::SpecifiedArrayIndexInvalid) => {
                    return true
                }
                Err(_) => return false,
            }
        }
        true
    })
    .await
    .unwrap_or(false)
}

fn local_ip_address() -> Option<std::net::Ipv4Addr> {
    let socket = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ipv4) => Some(ipv4),
        _ => None,
    }
}

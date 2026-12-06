//! LAN v9: bounded binary protocol, TCP transport and optional UDP discovery.
//! Trusted local networks only. No encryption, authentication, file paths or code execution.
mod live;
pub use live::LiveState;
mod belt_result;
pub use belt_result::{BeltFailure, BeltOutcome, BeltResult, BeltResultKind, RESULT_MATERIALS};
mod belt_removal;
pub use belt_removal::BeltRemovalRequest;
mod belt_route;
pub use belt_route::{BeltRouteRequest, MAX_ROUTE_CELLS};
pub mod delta;
pub mod discovery;
mod machine_settings;
mod metrics;
pub mod protocol;
mod settings;
pub use machine_settings::MachineSettings;
pub use metrics::Traffic;
pub mod transport;
pub use protocol::{Command, Packet, Pose, MAX_FRAME, VERSION};
pub use settings::Setting;
pub use transport::Peer;
pub const GAME_PORT: u16 = 45835;
pub const DISCOVERY_PORT: u16 = 45834;

/// IPv4 LAN only, including loopback contracts. No public/WAN destination support.
pub fn local_address(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(ip) => ip.is_private() || ip.is_loopback() || ip.is_link_local(),
        _ => false,
    }
}

#[cfg(test)]
mod machine_settings_tests;

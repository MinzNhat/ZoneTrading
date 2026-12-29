//! Embeds the Windows icon and version metadata into the ZoneTrading Admin binary.
include!("../../packaging/windows/windows_resource.rs");

fn main() {
    windows_resource(
        "ZoneTrading Admin",
        "ZoneTrading server and connector",
        "../zt-app/resources/zonetrading.ico",
    );
}

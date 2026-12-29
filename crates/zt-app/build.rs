//! Embeds the Windows icon and version metadata into the ZoneTrading binary.
include!("../../packaging/windows/windows_resource.rs");

fn main() {
    windows_resource(
        "ZoneTrading",
        "ZoneTrading trading charts",
        "resources/zonetrading.ico",
    );
}

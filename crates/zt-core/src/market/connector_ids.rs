//! Connector symbol id helpers (`conn-<connector>:<broker symbol>`).

/// A connector's symbols are named `conn-<connector>:<broker symbol>`.
pub const CONNECTOR_PREFIX: &str = "conn-";

/// `conn-<connector>:<symbol>` as the connector and the broker's symbol.
pub fn connector_symbol(id: &str) -> Option<(&str, &str)> {
    let (source, code) = id.split_once(':')?;
    let connector = source.strip_prefix(CONNECTOR_PREFIX)?;
    let plain = |text: &str| {
        !text.is_empty() && text.len() <= 80 && !text.contains(['/', '\\', ':', '?', '%', '#', ' '])
    };
    (plain(connector) && plain(code)).then_some((connector, code))
}

/// The symbol id of a connector's own symbol.
pub fn connector_id(connector: &str, code: &str) -> String {
    format!("{CONNECTOR_PREFIX}{connector}:{code}")
}

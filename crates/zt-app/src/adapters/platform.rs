use zt_application::runtime::policy::ResourcePolicy;

/// Compiled from the selected dev-config profile. No platform API leaks into domain.
pub fn resource_policy() -> Result<ResourcePolicy, &'static str> {
    let mut policy = ResourcePolicy::current();
    for (field, value) in [
        (&mut policy.buffer_bytes, option_env!("ZT_BUFFER_BYTES")),
        (
            &mut policy.max_payload_bytes,
            option_env!("ZT_PAYLOAD_BYTES"),
        ),
        (&mut policy.queue_bytes, option_env!("ZT_QUEUE_BYTES")),
        (&mut policy.queue_items, option_env!("ZT_QUEUE_ITEMS")),
    ] {
        if let Some(value) = value {
            *field = value
                .parse()
                .map_err(|_| "Invalid compiled resource policy")?;
        }
    }
    policy.validate()
}

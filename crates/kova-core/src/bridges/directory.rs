use matrix_sdk::ruma::{OwnedUserId, ServerName, UserId};

use super::BridgeMethod;

pub(super) struct Service {
    pub id: &'static str,
    pub name: &'static str,
    pub warning: Option<&'static str>,
    pub scan_hint: &'static str,
    pub methods: &'static [BridgeMethod],
}

const SCAN: BridgeMethod = BridgeMethod {
    id: "qr",
    label: "Scan a QR code",
};
const PHONE_NUMBER: BridgeMethod = BridgeMethod {
    id: "phone",
    label: "Use my phone number",
};
const EMAIL: BridgeMethod = BridgeMethod {
    id: "email",
    label: "Use my email address",
};

const DISCORD: Service = Service {
    id: "discord",
    name: "Discord",
    warning: Some(
        "Discord does not allow other apps to use your account, and may suspend it for this.",
    ),
    scan_hint: "On your phone, open Discord, tap your picture, then Settings and Scan QR Code. Scan this code and confirm.",
    methods: &[SCAN],
};
const WHATSAPP: Service = Service {
    id: "whatsapp",
    name: "WhatsApp",
    warning: None,
    scan_hint: "On your phone, open the settings of WhatsApp, then Linked devices and Link a device. Scan this code.",
    methods: &[SCAN, PHONE_NUMBER],
};
const TELEGRAM: Service = Service {
    id: "telegram",
    name: "Telegram",
    warning: None,
    scan_hint: "On your phone, open the settings of Telegram, then Devices and Link Desktop Device. Scan this code.",
    methods: &[SCAN, PHONE_NUMBER],
};
const SIGNAL: Service = Service {
    id: "signal",
    name: "Signal",
    warning: None,
    scan_hint: "On your phone, open the settings of Signal, then Linked devices and Link a new device. Scan this code.",
    methods: &[SCAN],
};
const SLACK: Service = Service {
    id: "slack",
    name: "Slack",
    warning: None,
    scan_hint: "",
    methods: &[EMAIL],
};

struct Homeserver {
    name: &'static str,
    bots: &'static [(&'static Service, &'static str)],
}

const HOMESERVERS: [Homeserver; 1] = [Homeserver {
    name: "unredacted.org",
    bots: &[
        (&DISCORD, "bot.discord"),
        (&WHATSAPP, "bot.whatsapp"),
        (&TELEGRAM, "bot.telegram"),
        (&SIGNAL, "bot.signal"),
        (&SLACK, "bot.slack"),
    ],
}];

pub(super) fn bots(server: &ServerName) -> Vec<(&'static Service, OwnedUserId)> {
    HOMESERVERS
        .iter()
        .filter(|known| known.name == server.as_str())
        .flat_map(|known| known.bots)
        .filter_map(|(service, name)| {
            let bot = UserId::parse(format!("@{name}:{server}")).ok()?;
            Some((*service, bot))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use matrix_sdk::ruma::server_name;

    use super::*;

    #[test]
    fn only_listed_homeservers_have_bots_and_every_bot_lives_there() {
        for known in &HOMESERVERS {
            let server = ServerName::parse(known.name).unwrap();
            let found = bots(&server);
            assert_eq!(found.len(), known.bots.len());
            assert!(found.iter().all(|(_, bot)| bot.server_name() == server));
        }
        assert!(bots(server_name!("unredacted.org.example.com")).is_empty());
    }
}

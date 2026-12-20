use super::*;

record! {
    out LoginMethods {
        homeserver: String,
        password: bool,
        oauth: bool,
        device_code: bool,
        qr_code: bool,
        sso_preferred: bool,
        registration: bool,
        providers: Vec<LoginProvider>,
    }
}

record! {
    out LoginProvider {
        id: String,
        name: String,
        brand: Option<String>,
        icon: Option<MediaRef>,
    }
}

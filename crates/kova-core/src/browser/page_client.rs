use matrix_sdk::{authentication::oauth::registration::ApplicationType, reqwest::Url};

const LOOPBACK: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];

pub(super) struct PageClient {
    pub application: ApplicationType,
    pub client_uri: Url,
    pub redirect: Url,
}

// A homeserver only sends a login back to a site that the client names as its own. It takes a
// page on this computer for an installed app, whose port may change and so stays out (RFC 8252).
pub(super) fn identity(mut login: Url, project: Url) -> PageClient {
    if login
        .host_str()
        .is_some_and(|host| LOOPBACK.contains(&host))
    {
        login
            .set_port(None)
            .expect("a page with a host can have a port");
        return PageClient {
            application: ApplicationType::Native,
            client_uri: project,
            redirect: login,
        };
    }
    PageClient {
        application: ApplicationType::Web,
        client_uri: login.join(".").expect("the folder of a page is a url"),
        redirect: login,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity_of(login: &str) -> PageClient {
        let project = Url::parse("https://example.com/project").unwrap();
        identity(Url::parse(login).unwrap(), project)
    }

    #[test]
    fn a_site_names_itself_with_its_port() {
        let client = identity_of("https://kova.example.org:8443/app/login.html");
        assert!(matches!(client.application, ApplicationType::Web));
        assert_eq!(
            client.client_uri.as_str(),
            "https://kova.example.org:8443/app/"
        );
        assert_eq!(
            client.redirect.as_str(),
            "https://kova.example.org:8443/app/login.html"
        );
    }

    #[test]
    fn a_local_page_is_an_app_without_a_port() {
        for (login, redirect) in [
            (
                "http://localhost:8090/login.html",
                "http://localhost/login.html",
            ),
            ("http://[::1]:8090/login.html", "http://[::1]/login.html"),
        ] {
            let client = identity_of(login);
            assert!(matches!(client.application, ApplicationType::Native));
            assert_eq!(client.client_uri.as_str(), "https://example.com/project");
            assert_eq!(client.redirect.as_str(), redirect);
        }
    }
}

use matrix_sdk::ruma::ServerName;
use url::{Host, Url};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct InvalidHomeserverInput;

pub(crate) fn validate_homeserver_input(input: &str) -> Result<&str, InvalidHomeserverInput> {
    let input = input.trim();
    if input.is_empty() || input.chars().any(char::is_control) {
        return Err(InvalidHomeserverInput);
    }

    if let Ok(url) = Url::parse(input) {
        validate_url(&url)?;
    } else {
        ServerName::parse(input).map_err(|_| InvalidHomeserverInput)?;
    }

    Ok(input)
}

fn validate_url(url: &Url) -> Result<(), InvalidHomeserverInput> {
    if !url.username().is_empty()
        || url.password().is_some()
        || url.query().is_some()
        || url.fragment().is_some()
        || !matches!(url.path(), "" | "/")
    {
        return Err(InvalidHomeserverInput);
    }

    match url.scheme() {
        "https" => Ok(()),
        "http" if is_loopback(url.host()) => Ok(()),
        _ => Err(InvalidHomeserverInput),
    }
}

fn is_loopback(host: Option<Host<&str>>) -> bool {
    match host {
        Some(Host::Domain(domain)) => domain.eq_ignore_ascii_case("localhost"),
        Some(Host::Ipv4(address)) => address.is_loopback(),
        Some(Host::Ipv6(address)) => address.is_loopback(),
        None => false,
    }
}

use std::{net::SocketAddr, time::Duration};

#[cfg(not(target_os = "android"))]
const SERVICE: &str = "_mocon._tcp.local.";
const DISCOVERY_TIME: Duration = Duration::from_secs(3);

fn instance(pin: &str) -> String {
    format!("mocon-{}", pin[..32].to_ascii_lowercase())
}

pub(super) async fn find(pin: &str, port: u16) -> Vec<SocketAddr> {
    if pin.len() != 64 || !pin.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Vec::new();
    }
    tokio::time::timeout(DISCOVERY_TIME, addresses(instance(pin), port))
        .await
        .unwrap_or_default()
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
pub(super) struct Announcement(mdns_sd::ServiceDaemon);

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl Announcement {
    pub(super) fn start(address: SocketAddr, pin: &str) -> anyhow::Result<Self> {
        use mdns_sd::{IfKind, ServiceDaemon, ServiceInfo};

        let daemon = Self(ServiceDaemon::new()?);
        daemon.0.disable_interface(IfKind::All)?;
        daemon.0.enable_interface(IfKind::Addr(address.ip()))?;
        let name = instance(pin);
        let service = ServiceInfo::new(
            SERVICE,
            &name,
            &format!("{name}.local."),
            address.ip(),
            address.port(),
            None::<std::collections::HashMap<String, String>>,
        )?;
        daemon.0.register(service)?;
        Ok(daemon)
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
impl Drop for Announcement {
    fn drop(&mut self) {
        let _ = self.0.shutdown();
    }
}

#[cfg(not(any(target_os = "ios", target_os = "android")))]
async fn addresses(name: String, _: u16) -> Vec<SocketAddr> {
    use mdns_sd::{ServiceDaemon, ServiceEvent};

    let Ok(daemon) = ServiceDaemon::new() else {
        return Vec::new();
    };
    let daemon = Announcement(daemon);
    #[cfg(test)]
    let _ = daemon
        .0
        .enable_interface(mdns_sd::IfKind::Addr(std::net::Ipv4Addr::LOCALHOST.into()));
    let Ok(events) = daemon.0.browse(SERVICE) else {
        return Vec::new();
    };
    let fullname = format!("{name}.{SERVICE}");
    while let Ok(event) = events.recv_async().await {
        if let ServiceEvent::ServiceResolved(service) = event
            && service.get_fullname().eq_ignore_ascii_case(&fullname)
        {
            return service
                .get_addresses_v4()
                .iter()
                .take(4)
                .map(|ip| SocketAddr::from((*ip, service.get_port())))
                .collect();
        }
    }
    Vec::new()
}

#[cfg(target_os = "android")]
async fn addresses(name: String, port: u16) -> Vec<SocketAddr> {
    // Android's foreground UI uses NSD for SRV. The Rust worker also tries the system's .local resolver.
    resolve_host(format!("{name}.local."), port).await
}

#[cfg(target_os = "ios")]
async fn addresses(name: String, _: u16) -> Vec<SocketAddr> {
    if let Ok(Some((host, port))) =
        tokio::task::spawn_blocking(move || bonjour::endpoint(name)).await
    {
        return resolve_host(host, port).await;
    }
    Vec::new()
}

#[cfg(any(target_os = "ios", target_os = "android"))]
async fn resolve_host(host: String, port: u16) -> Vec<SocketAddr> {
    if !host.ends_with(".local.") {
        return Vec::new();
    }
    match tokio::net::lookup_host((host.as_str(), port)).await {
        Ok(addresses) => addresses.filter(SocketAddr::is_ipv4).take(4).collect(),
        Err(_) => Vec::new(),
    }
}

#[cfg(target_os = "ios")]
mod bonjour {
    use std::{
        ffi::{CStr, CString, c_char, c_void},
        ptr,
    };

    type ServiceRef = *mut c_void;
    type ResolveCallback = unsafe extern "C" fn(
        ServiceRef,
        u32,
        u32,
        i32,
        *const c_char,
        *const c_char,
        u16,
        u16,
        *const u8,
        *mut c_void,
    );

    unsafe extern "C" {
        fn DNSServiceResolve(
            service: *mut ServiceRef,
            flags: u32,
            interface_index: u32,
            name: *const c_char,
            service_type: *const c_char,
            domain: *const c_char,
            callback: ResolveCallback,
            context: *mut c_void,
        ) -> i32;
        fn DNSServiceRefSockFD(service: ServiceRef) -> i32;
        fn DNSServiceProcessResult(service: ServiceRef) -> i32;
        fn DNSServiceRefDeallocate(service: ServiceRef);
    }

    pub(super) fn endpoint(name: String) -> Option<(String, u16)> {
        let name = CString::new(name).ok()?;
        let mut service = ptr::null_mut();
        let mut result: Option<(String, u16)> = None;
        // SAFETY: the C strings and callback context stay alive until the service reference is freed.
        unsafe {
            if DNSServiceResolve(
                &mut service,
                0,
                0,
                name.as_ptr(),
                c"_mocon._tcp".as_ptr(),
                c"local.".as_ptr(),
                resolved,
                ptr::from_mut(&mut result).cast(),
            ) != 0
            {
                return None;
            }
            let mut socket = libc::pollfd {
                fd: DNSServiceRefSockFD(service),
                events: libc::POLLIN,
                revents: 0,
            };
            if socket.fd >= 0
                && libc::poll(&mut socket, 1, 1900) > 0
                && socket.revents & libc::POLLIN != 0
            {
                let _ = DNSServiceProcessResult(service);
            }
            DNSServiceRefDeallocate(service);
        }
        result
    }

    unsafe extern "C" fn resolved(
        _: ServiceRef,
        _: u32,
        _: u32,
        error: i32,
        _: *const c_char,
        host: *const c_char,
        port: u16,
        _: u16,
        _: *const u8,
        context: *mut c_void,
    ) {
        if error == 0 && !host.is_null() {
            // SAFETY: Bonjour supplies a NUL-terminated hostname and calls back synchronously.
            let host = unsafe { CStr::from_ptr(host) }
                .to_string_lossy()
                .into_owned();
            *unsafe { &mut *context.cast::<Option<(String, u16)>>() } =
                Some((host, u16::from_be(port)));
        }
    }
}

#[cfg(all(test, not(any(target_os = "ios", target_os = "android"))))]
#[tokio::test]
async fn lan_only_pairing_rediscovers_the_same_home_without_a_relay() -> anyhow::Result<()> {
    use super::{Host, lan, pairing, serve};
    use axum::http::HeaderValue;
    use reqwest::Method;
    use std::net::Ipv4Addr;
    use tokio::{net::TcpListener, sync::oneshot};

    let root = tempfile::tempdir()?;
    let home = root.path().join("home");
    let peer = root.path().join("peer");
    let start = |host: Host, local: lan::Lan| async {
        let admin = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let (stop, stopped) = oneshot::channel();
        let running = tokio::spawn(serve(
            admin,
            HeaderValue::from_static("Bearer lan-rediscovery-test-owner"),
            host,
            Some(local),
            None,
            async {
                let _ = stopped.await;
            },
        ));
        Ok::<_, anyhow::Error>((stop, running))
    };
    let mut host = Host::open(home.clone())?;
    let old = lan::Lan::bind(&home, Ipv4Addr::new(127, 0, 0, 2), 0).await?;
    let old_pin = old.site.fingerprint.clone();
    let old_address = old.site.address;
    let (code, _) = host
        .new_device_invite()
        .map_err(|error| anyhow::anyhow!(error.message))?;
    let mut invite = lan::invite_link(&code, Some(&old.site), None, None)?;
    invite.query_pairs_mut().append_pair("local", "1");
    let (stop, running) = start(host, old).await?;
    let id = pairing::pair(&peer, invite.as_str(), "LAN peer").await?;
    let original = std::fs::read(peer.join("paired-device.json"))?;
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), running).await???;

    let new = lan::Lan::bind(&home, Ipv4Addr::LOCALHOST, 0)
        .await?
        .announce();
    assert_ne!(new.site.address, old_address);
    assert_eq!(new.site.fingerprint, old_pin);
    let new_url = new.site.remote().url.join("v1/tasks")?;
    let (stop, running) = start(Host::open(home)?, new).await?;
    let connection = pairing::saved_connection(&peer)?;
    let response = connection
        .send(Method::GET, "v1/tasks", |request| request)
        .await?
        .error_for_status()?;
    assert_eq!(response.url(), &new_url);
    let (restored, device) = pairing::saved_device(&peer)?;
    let response = restored
        .send(Method::GET, "v1/tasks", |request| request)
        .await?
        .error_for_status()?;
    assert_eq!(response.url(), &new_url);
    assert_eq!(device.as_deref(), Some(id.as_str()));
    assert_eq!(std::fs::read(peer.join("paired-device.json"))?, original);
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(8), running).await???;
    Ok(())
}

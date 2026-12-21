//! Integration tests of the classroom network switch: a teacher opens the
//! app on the PC's addresses without a restart and closes it again; a QR
//! code only for an open address; students cannot touch it. The tests list
//! `127.0.0.2` as the PC's address, so a real listener opens without a
//! firewall asking.

mod common;

use std::{
    io,
    net::{Ipv4Addr, SocketAddr},
    time::Duration,
};

use axum::{
    body::{Body, to_bytes},
    http::{Request, StatusCode, header},
};
use common::App;
use serde_json::{Value, json};
use server::{
    db,
    network::{Interface, Network},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

/// The address the tests give the "PC".
const TEST_IP: Ipv4Addr = Ipv4Addr::new(127, 0, 0, 2);

/// The PC's addresses in these tests: [`TEST_IP`] only.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of `server::network::ListInterfaces`"
)]
fn test_interfaces() -> io::Result<Vec<Interface>> {
    Ok(vec![Interface {
        name: "test".to_owned(),
        ip: TEST_IP,
    }])
}

/// A PC without a network.
#[expect(
    clippy::unnecessary_wraps,
    reason = "the signature of `server::network::ListInterfaces`"
)]
fn no_interfaces() -> io::Result<Vec<Interface>> {
    Ok(Vec::new())
}

/// An app whose server "listens" on `local`, with the addresses `list`.
async fn start(
    list: server::network::ListInterfaces,
    local: Option<SocketAddr>,
) -> Result<App, db::Error> {
    let network = Network::new(list);
    if let Some(local) = local {
        network.set_local(local);
    }
    App::start_with_network(network).await
}

/// A port free on `127.0.0.1` at the moment of the call.
fn free_port() -> io::Result<u16> {
    Ok(std::net::TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?
        .local_addr()?
        .port())
}

/// `GET /health` sent over TCP to `addr`; the status line of the answer.
async fn health_over_tcp(addr: SocketAddr) -> io::Result<String> {
    let mut stream = TcpStream::connect(addr).await?;
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: classroom\r\nConnection: close\r\n\r\n")
        .await?;
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await?;
    Ok(answer.lines().next().unwrap_or_default().to_owned())
}

/// Waits until `addr` refuses connections; `false` after two seconds.
async fn refused(addr: SocketAddr) -> bool {
    for _ in 0..40 {
        if TcpStream::connect(addr).await.is_err() {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

/// Flips the switch as `cookie`; the status and the new state.
async fn switch(app: &App, cookie: &str, open: bool) -> Result<(StatusCode, Value), db::Error> {
    let (status, body, _) = app
        .call(
            "PUT",
            "/api/network",
            Some(cookie),
            Some(json!({ "open": open })),
        )
        .await?;
    Ok((status, body))
}

/// `GET /api/network/qr?ip=…` as `cookie`; the status, the content type
/// and the body.
async fn qr(app: &App, cookie: &str, ip: &str) -> Result<(StatusCode, String, String), db::Error> {
    let request = Request::get(format!("/api/network/qr?ip={ip}"))
        .header(header::COOKIE, cookie)
        .body(Body::empty())?;
    let response = app.send(request).await?;
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let body = to_bytes(response.into_body(), 1 << 20).await?;
    Ok((status, content_type, String::from_utf8(body.to_vec())?))
}

/// An app with [`TEST_IP`] as the PC's address, its server "listening" on
/// `ip` at a free port; the app and the port.
async fn start_on(ip: Ipv4Addr) -> Result<(App, u16), db::Error> {
    let port = free_port()?;
    let app = start(test_interfaces, Some(SocketAddr::from((ip, port)))).await?;
    Ok((app, port))
}

/// The state of a closed app.
fn closed_state() -> Value {
    json!({ "open": false, "fixed": false, "addresses": [] })
}

/// The state of an app open on [`TEST_IP`] at `port`.
fn open_state(port: u16, fixed: bool) -> Value {
    json!({
        "open": true,
        "fixed": fixed,
        "addresses": [{
            "interface": "test",
            "ip": "127.0.0.2",
            "url": format!("http://127.0.0.2:{port}/login"),
        }],
    })
}

/// An open address gets an SVG QR code; any other address `404`.
async fn assert_qr_codes(app: &App, teacher: &str) -> Result<(), db::Error> {
    let (status, content_type, svg) = qr(app, teacher, "127.0.0.2").await?;
    assert_eq!(
        (status, content_type.as_str()),
        (StatusCode::OK, "image/svg+xml")
    );
    assert!(svg.contains("<svg"), "{svg}");
    assert_eq!(qr(app, teacher, "10.0.0.1").await?.0, StatusCode::NOT_FOUND);
    Ok(())
}

#[tokio::test]
async fn a_teacher_opens_the_app_to_the_network_and_closes_it() -> Result<(), db::Error> {
    let (app, port) = start_on(Ipv4Addr::LOCALHOST).await?;
    let teacher = app.login("teacher").await?;
    let classroom = SocketAddr::from((TEST_IP, port));

    let (status, body, _) = app
        .call("GET", "/api/network", Some(&teacher), None)
        .await?;
    assert_eq!((status, body), (StatusCode::OK, closed_state()));
    assert!(refused(classroom).await);

    let opened = (StatusCode::OK, open_state(port, false));
    assert_eq!(switch(&app, &teacher, true).await?, opened);
    assert_eq!(health_over_tcp(classroom).await?, "HTTP/1.1 200 OK");
    // Opening an open app changes nothing.
    assert_eq!(switch(&app, &teacher, true).await?, opened);
    assert_qr_codes(&app, &teacher).await?;

    let closed = switch(&app, &teacher, false).await?;
    assert_eq!(closed, (StatusCode::OK, closed_state()));
    assert!(
        refused(classroom).await,
        "the address still takes connections"
    );
    let (status, _, _) = qr(&app, &teacher, "127.0.0.2").await?;
    assert_eq!(status, StatusCode::NOT_FOUND);
    app.stop().await
}

#[tokio::test]
async fn only_a_teacher_sees_and_flips_the_switch() -> Result<(), db::Error> {
    let (app, port) = start_on(Ipv4Addr::LOCALHOST).await?;
    let student = app.login("student").await?;

    let (status, _, _) = app.call("GET", "/api/network", None, None).await?;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _, _) = app
        .call("GET", "/api/network", Some(&student), None)
        .await?;
    assert_eq!(status, StatusCode::FORBIDDEN);
    assert_eq!(switch(&app, &student, true).await?.0, StatusCode::FORBIDDEN);
    assert_eq!(
        qr(&app, &student, "127.0.0.2").await?.0,
        StatusCode::FORBIDDEN
    );
    assert!(refused(SocketAddr::from((TEST_IP, port))).await);
    app.stop().await
}

#[tokio::test]
async fn without_an_address_the_app_stays_closed() -> Result<(), db::Error> {
    let local = SocketAddr::from((Ipv4Addr::LOCALHOST, free_port()?));
    for (list, local) in [
        (no_interfaces as _, Some(local)),
        (test_interfaces as _, None),
    ] {
        let app = start(list, local).await?;
        let teacher = app.login("teacher").await?;
        assert_eq!(switch(&app, &teacher, true).await?.0, StatusCode::CONFLICT);
        let (_, body, _) = app
            .call("GET", "/api/network", Some(&teacher), None)
            .await?;
        assert_eq!(body, closed_state());
        app.stop().await?;
    }
    Ok(())
}

#[tokio::test]
async fn a_server_on_every_address_stays_open() -> Result<(), db::Error> {
    let (app, port) = start_on(Ipv4Addr::UNSPECIFIED).await?;
    let teacher = app.login("teacher").await?;
    let fixed = (StatusCode::OK, open_state(port, true));
    assert_eq!(switch(&app, &teacher, false).await?, fixed);
    app.stop().await
}

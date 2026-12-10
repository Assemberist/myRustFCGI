use std::collections::HashSet;
use std::env;

use crate::client::Client;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Addr {
    Ip(IpAddr),
    Path(String),
}

pub trait Listener<Proto: Client> {
    fn accept_fcgi(&self, allowed_ips: &Option<HashSet<Addr>>) -> Result<Proto, std::io::Error>;
    // Listener obtaining is one of first steps and the step is mandatory.
    // So environment parsing is placed here, since it also depend on use protocol.
    fn get_allowed_addrs(&self) -> Option<HashSet<Addr>>;
}

/// TCP listener

use std::net::{TcpListener, TcpStream, IpAddr};
use std::io::{Error, ErrorKind};

impl Listener<TcpStream> for TcpListener {
    fn accept_fcgi(&self, allowed_ips: &Option<HashSet<Addr>> ) -> Result<TcpStream, std::io::Error> {
        let (socket, addr) = (self as &TcpListener).accept()?;

        println!("{socket:?}");

        match allowed_ips {
            None => Ok(socket),
            Some(allowed) => {
                if allowed.contains(&Addr::Ip(addr.ip())) { Ok(socket) }
                else { Err(Error::from(ErrorKind::ConnectionRefused)) }
            }
        }
    }


    fn get_allowed_addrs(&self) -> Option<HashSet<Addr>> {
        let value = env::var("FCGI_WEB_SERVER_ADDRS").ok()?;

        let ips: HashSet<IpAddr> = value
            .split(',')
            .filter_map(|s| s.trim().parse::<IpAddr>().ok())
            .collect();

        let ips: HashSet<Addr> = ips.iter().map(|a| Addr::Ip(*a)).collect();

        if ips.is_empty() { None }
        else { Some(ips) }
    }

}

/// UNIX listener

use std::os::unix::net::{UnixListener, UnixStream};

/*

impl Listener<UnixStream, UnixStream> for UnixListener {
    fn accept_fcgi(&self, allowed_ips: Option<HashSet<IpAddr>>) -> Result<UnixStream, std::io::Error> {}
}

pub struct ClientUnix { }

*/

pub fn get_allowed_addrs() -> Option<HashSet<String>> {
    let value = env::var("FCGI_WEB_SERVER_ADDRS").ok()?;

    let paths: HashSet<String> = value
        .split(',')
        .map(|s| String::from(s))
        .collect();

    Some(paths)
}

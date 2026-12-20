use std::collections::HashSet;
use std::env;
use std::io::{Read, Write};

use crate::records::{Record, Header};

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Addr {
    Ip(IpAddr),
    Path(String),
}

///////////////////////////////////////////////////////////////////////////////
//// Listenet                                                                //
///////////////////////////////////////////////////////////////////////////////

pub trait Listener<Proto: Connection> {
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

///////////////////////////////////////////////////////////////////////////////
//// Connection                                                              //
///////////////////////////////////////////////////////////////////////////////

const HEADER_LENGTH: usize = 8;

pub trait Connection where Self: Read + Write {
    fn read_fcgi_record(&mut self) -> Result<Record, Error> {
        let mut header = [0; HEADER_LENGTH];

        self.read_exact(&mut header)?;

        let content_length = u16::from_be_bytes([header[4], header[5]]) as usize; // see Header::get_content_length()
        let mut data = vec![0; content_length];

        self.read_exact(&mut data)?;

        let pad_size = header[6] as usize;
        if pad_size > 0 {
            let mut pad = vec![0u8; pad_size];
            let _ = self.read_exact(&mut pad);
        }

        let record = Record {
            header: Header { data: header },
            data: data
        };

        Ok(record)
    }

    /*fn read_fcgi_record_part(&mut self) -> Result<Vec<u8>, Error> {
        let mut header = [0; HEADER_LENGTH];

        let header_len = self.read(&mut header)?;

        if header_len == HEADER_LENGTH {
            let content_length = u16::from_be_bytes([header[4], header[5]]) as usize; // see Header::get_content_length()
            let mut buffer = Vec::<u8>::with_capacity(content_length + 8);
            buffer.copy_from_slice(&header);
            
            let data_len = self.read(&mut buffer[8..])?;

            if data_len == content_length {
                let mut pad = vec![0u8; header[6] as usize];
                self.read(&mut pad);
            }

            Ok(buffer)
        }
        else {
            let (head, _) = header.split_at(header_len);
            Ok(Vec::from(head))
        }
    }*/

    //fn read_fcgi_record_continue(&self, part: PartialRequest) -> RequestReadResult;
}

impl Connection for TcpStream { }
impl Connection for UnixStream { }
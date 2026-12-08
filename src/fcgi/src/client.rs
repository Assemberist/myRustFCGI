use std::net::TcpStream;
use std::os::unix::net::UnixStream;
use std::result::Result;
use std::io::{Read, Write, Error};

use crate::records::{Header, Record, RecordType};

const HEADER_LENGTH: usize = 8;

pub trait Client where Self: Read + Write {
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

    fn wait_record(&mut self, record_type: RecordType) -> Option<Record> {
        loop {
            match self.read_fcgi_record() {
                Ok(record) => {
                    if record.header.get_type() == record_type {
                        return Some(record)
                    }
                }

                Err(_) => break
            }
        }

        None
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

impl Client for TcpStream { }
impl Client for UnixStream { }
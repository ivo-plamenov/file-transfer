use std::net::{ToSocketAddrs, UdpSocket};
use std::io;

pub fn bind_udp(addr: &str, rcvbuf: Option<usize>) -> io::Result<(UdpSocket, usize)> {
    use socket2::{Domain, Protocol, Socket, Type};

    let addr = addr
        .to_socket_addrs()?
        .next()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "no usable address"))?;

    let socket = Socket::new(Domain::for_address(addr), Type::DGRAM, Some(Protocol::UDP))?;

    if let Some(n) = rcvbuf {
        socket.set_recv_buffer_size(n)?;
    }

    socket.bind(&addr.into())?;

    let actual = socket.recv_buffer_size()?;
    let udp: UdpSocket = socket.into();

    Ok((udp, actual))
}

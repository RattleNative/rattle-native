//! Optional completion hints. The request pipe remains the only way to fetch
//! a frame, and only the producer can decide which generation is current.
use sdl3::event::Event;

#[cfg(target_os = "linux")]
pub use linux::{Channel, spawn};

pub struct Relay {
    id: u32,
    #[cfg(target_os = "linux")]
    _listener: linux::Listener,
}

impl Relay {
    pub fn matches(&self, event: &Event) -> bool {
        matches!(event, Event::User { type_, .. } if *type_ == self.id)
    }
}

#[cfg(not(target_os = "linux"))]
pub struct Channel;

#[cfg(not(target_os = "linux"))]
pub fn spawn(
    mut command: std::process::Command,
) -> std::io::Result<(std::process::Child, Channel)> {
    Ok((command.spawn()?, Channel))
}

#[cfg(not(target_os = "linux"))]
impl Channel {
    pub fn start(self, _: &sdl3::Sdl) -> Option<Relay> {
        None
    }
}

#[cfg(target_os = "linux")]
mod linux {
    use super::Relay;
    use sdl3::event::Event;
    use std::io::{self, Read};
    use std::net::Shutdown;
    use std::os::fd::AsRawFd;
    use std::os::unix::{net::UnixStream, process::CommandExt};
    use std::process::{Child, Command};
    use std::thread::{self, JoinHandle};

    const FD: &str = "RTN_QUERY_FD";

    pub struct Channel(Option<UnixStream>);

    pub fn spawn(mut command: Command) -> io::Result<(Child, Channel)> {
        command.env_remove(FD);
        let pair = UnixStream::pair()
            .ok()
            .filter(|_| std::env::var_os("RTN_TABLE_POLL").is_none());
        if let Some((_, writer)) = &pair {
            let fd = writer.as_raw_fd();
            command.env(FD, fd.to_string());
            // Clear CLOEXEC in this child only. fcntl is async-signal-safe.
            // On failure exec closes the descriptor and we retain normal polling.
            unsafe {
                command.pre_exec(move || {
                    unsafe extern "C" {
                        fn fcntl(fd: i32, cmd: i32, ...) -> i32;
                    }
                    const F_SETFD: i32 = 2; // Linux
                    fcntl(fd, F_SETFD, 0i32);
                    Ok(())
                });
            }
        }
        let child = command.spawn()?;
        Ok((child, Channel(pair.map(|(reader, _)| reader))))
    }

    fn handshake(socket: &mut UnixStream) -> io::Result<bool> {
        // The producer announces support before its initial frame. Never wait
        // for a legacy child that knows nothing about this descriptor.
        socket.set_nonblocking(true)?;
        let mut byte = [0];
        socket.read_exact(&mut byte)?;
        socket.set_nonblocking(false)?;
        Ok(byte == [b'!'])
    }

    pub struct Listener {
        socket: UnixStream,
        thread: Option<JoinHandle<()>>,
    }

    impl Channel {
        pub fn start(self, sdl: &sdl3::Sdl) -> Option<Relay> {
            let mut socket = self.0?;
            if !handshake(&mut socket).ok()? {
                return None;
            }
            let events = sdl.event().ok()?;
            // We use a unique type without passing pointers through the queue.
            let id = unsafe { events.register_event().ok()? };
            let sender = events.event_sender();
            let mut reader = socket.try_clone().ok()?;
            let thread = thread::Builder::new()
                .spawn(move || {
                    let mut bytes = [0; 128];
                    loop {
                        match reader.read(&mut bytes) {
                            Ok(0) => break,
                            Ok(_) => {
                                let _ = sender.push_event(Event::User {
                                    timestamp: 0,
                                    window_id: 0,
                                    type_: id,
                                    code: 0,
                                    data1: std::ptr::null_mut(),
                                    data2: std::ptr::null_mut(),
                                });
                            }
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                            Err(_) => break,
                        }
                    }
                })
                .ok()?;
            Some(Relay {
                id,
                _listener: Listener {
                    socket,
                    thread: Some(thread),
                },
            })
        }
    }

    impl Drop for Listener {
        fn drop(&mut self) {
            // The child can still be waiting for input. Stop before SDL teardown.
            let _ = self.socket.shutdown(Shutdown::Both);
            let _ = self.thread.take().unwrap().join();
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use std::io::Write;

        #[test]
        fn legacy_or_unrecognized_producer_never_blocks_startup() {
            let (mut rx, mut tx) = UnixStream::pair().unwrap();
            assert_eq!(
                handshake(&mut rx).unwrap_err().kind(),
                io::ErrorKind::WouldBlock
            );
            tx.write_all(b"?").unwrap();
            assert!(!handshake(&mut rx).unwrap());
        }

        #[test]
        fn handshake_preserves_early_completion() {
            let (mut rx, mut tx) = UnixStream::pair().unwrap();
            tx.write_all(b"!+").unwrap();
            assert!(handshake(&mut rx).unwrap());
            let mut byte = [0];
            rx.read_exact(&mut byte).unwrap();
            assert_eq!(byte, [b'+']);
        }
    }
}

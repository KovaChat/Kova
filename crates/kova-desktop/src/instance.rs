use std::{
    fs::{self, File, TryLockError},
    hash::{BuildHasher, Hasher, RandomState},
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    thread,
    time::Duration,
};

use tokio::sync::mpsc::UnboundedSender;

const LOCK_FILE: &str = "instance.lock";
const ADDRESS_FILE: &str = "instance.address";
const ATTEMPTS: u32 = 50;
const RETRY_DELAY: Duration = Duration::from_millis(100);
const READ_TIMEOUT: Duration = Duration::from_secs(1);

pub enum Instance {
    First(Guard),
    Running,
}

pub struct Guard {
    _lock: File,
}

pub fn claim(directory: &Path, show: bool, launches: UnboundedSender<()>) -> io::Result<Instance> {
    fs::create_dir_all(directory)?;
    let lock = File::create(directory.join(LOCK_FILE))?;
    let address = directory.join(ADDRESS_FILE);
    for _ in 0..ATTEMPTS {
        match lock.try_lock() {
            Ok(()) => {
                listen(&address, launches)?;
                return Ok(Instance::First(Guard { _lock: lock }));
            }
            Err(TryLockError::WouldBlock) => {
                if !show || activate(&address).is_ok() {
                    return Ok(Instance::Running);
                }
            }
            Err(TryLockError::Error(error)) => return Err(error),
        }
        thread::sleep(RETRY_DELAY);
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "another instance holds the data directory and does not answer",
    ))
}

fn listen(address: &Path, launches: UnboundedSender<()>) -> io::Result<()> {
    let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
    let port = listener.local_addr()?.port();
    let token = format!("{:016x}", RandomState::new().build_hasher().finish());
    fs::write(address, format!("{port} {token}"))?;
    thread::Builder::new()
        .name("instance".into())
        .spawn(move || accept(&listener, &token, &launches))?;
    Ok(())
}

fn accept(listener: &TcpListener, token: &str, launches: &UnboundedSender<()>) {
    for stream in listener.incoming().flatten() {
        answer(stream, token, launches);
    }
}

fn answer(mut stream: TcpStream, token: &str, launches: &UnboundedSender<()>) {
    let mut received = vec![0; token.len()];
    if stream.set_read_timeout(Some(READ_TIMEOUT)).is_ok()
        && stream.read_exact(&mut received).is_ok()
        && received == token.as_bytes()
        && launches.send(()).is_ok()
    {
        let _ = stream.write_all(&[1]);
    }
}

fn activate(address: &Path) -> io::Result<()> {
    let text = fs::read_to_string(address)?;
    let (port, token) = text
        .split_once(' ')
        .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
    let port: u16 = port
        .parse()
        .map_err(|_| io::Error::from(io::ErrorKind::InvalidData))?;
    let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
    stream.set_read_timeout(Some(READ_TIMEOUT))?;
    stream.write_all(token.as_bytes())?;
    stream.read_exact(&mut [0])
}

#[cfg(test)]
mod tests {
    use tokio::sync::mpsc;

    use super::*;

    #[test]
    fn a_second_launch_wakes_the_first_and_a_background_one_does_not() {
        let directory = std::env::temp_dir().join(format!("kova-instance-{}", std::process::id()));
        let (sender, mut launches) = mpsc::unbounded_channel();
        let claim = |show| claim(&directory, show, sender.clone()).unwrap();
        let Instance::First(guard) = claim(true) else {
            panic!("the first claim owns the directory");
        };
        assert!(matches!(claim(true), Instance::Running));
        assert!(launches.blocking_recv().is_some());
        assert!(matches!(claim(false), Instance::Running));
        assert!(launches.try_recv().is_err());
        drop(guard);
        assert!(matches!(claim(true), Instance::First(_)));
        fs::remove_dir_all(directory).unwrap();
    }
}

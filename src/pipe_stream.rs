//! Flux Read + Seek alimenté par la sortie standard d'un processus (yt-dlp -o -).
//! Les octets sont gardés en mémoire ; une lecture au-delà de ce qui est reçu attend.

use std::io::{self, Read, Seek, SeekFrom};
use std::process::{Child, ChildStdout};
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

struct State {
    data: Vec<u8>,
    done: bool,
    error: Option<String>,
}

struct Shared {
    state: Mutex<State>,
    cv: Condvar,
    child: Mutex<Option<Child>>,
    stderr: Arc<Mutex<String>>,
}

pub struct PipeStream {
    sh: Arc<Shared>,
    pos: u64,
    /// Taille annoncée (yt-dlp « filesize »), si connue.
    expected: Option<u64>,
}

impl PipeStream {
    pub fn spawn(mut child: Child, expected: Option<u64>) -> io::Result<Self> {
        let stdout: ChildStdout = child.stdout.take().ok_or_else(|| io::Error::new(io::ErrorKind::Other, "pas de stdout"))?;
        let stderr_buf = Arc::new(Mutex::new(String::new()));
        if let Some(mut err) = child.stderr.take() {
            let buf = stderr_buf.clone();
            std::thread::spawn(move || {
                let mut s = String::new();
                let _ = err.read_to_string(&mut s);
                *buf.lock().unwrap() = s;
            });
        }
        let sh = Arc::new(Shared {
            state: Mutex::new(State { data: Vec::with_capacity(expected.unwrap_or(4 << 20) as usize), done: false, error: None }),
            cv: Condvar::new(),
            child: Mutex::new(Some(child)),
            stderr: stderr_buf,
        });
        let s2 = sh.clone();
        std::thread::Builder::new().name("pipe-reader".into()).spawn(move || reader(s2, stdout))?;
        Ok(Self { sh, pos: 0, expected })
    }

    pub fn set_expected(&mut self, n: Option<u64>) {
        self.expected = n;
        // réserver tout de suite : évite les grosses réallocations (sous verrou)
        // pendant que le thread audio lit
        if let Some(n) = n {
            let mut st = self.sh.state.lock().unwrap();
            let have = st.data.len();
            st.data.reserve((n as usize).saturating_sub(have) + 64 * 1024);
        }
    }

    pub fn expected(&self) -> Option<u64> {
        self.expected
    }

    /// Attend que `n` octets soient disponibles (ou la fin). Renvoie le nombre reçu.
    pub fn wait_for(&self, n: u64, timeout: Duration) -> Result<u64, String> {
        let deadline = std::time::Instant::now() + timeout;
        let mut st = self.sh.state.lock().unwrap();
        loop {
            if st.data.len() as u64 >= n || st.done {
                if st.data.is_empty() {
                    return Err(st.error.clone().unwrap_or_else(|| "flux vide".into()));
                }
                return Ok(st.data.len() as u64);
            }
            let now = std::time::Instant::now();
            if now >= deadline {
                return Err("délai dépassé en attendant YouTube".into());
            }
            st = self.sh.cv.wait_timeout(st, deadline - now).unwrap().0;
        }
    }
}

fn reader(sh: Arc<Shared>, mut out: ChildStdout) {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match out.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                sh.state.lock().unwrap().data.extend_from_slice(&buf[..n]);
                sh.cv.notify_all();
            }
            Err(e) => {
                sh.state.lock().unwrap().error = Some(e.to_string());
                break;
            }
        }
    }
    let status = sh.child.lock().unwrap().as_mut().and_then(|c| c.wait().ok());
    // laisse le thread stderr finir
    std::thread::sleep(Duration::from_millis(50));
    let mut st = sh.state.lock().unwrap();
    if status.is_some_and(|s| !s.success()) && st.error.is_none() {
        let err = sh.stderr.lock().unwrap();
        let line = err.lines().rev().find(|l| !l.trim().is_empty()).unwrap_or("yt-dlp a échoué").trim().to_string();
        st.error = Some(line);
    }
    st.done = true;
    sh.cv.notify_all();
}

impl Read for PipeStream {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        if out.is_empty() {
            return Ok(0);
        }
        let mut st = self.sh.state.lock().unwrap();
        loop {
            let len = st.data.len() as u64;
            if self.pos < len {
                let start = self.pos as usize;
                let n = out.len().min(len as usize - start);
                out[..n].copy_from_slice(&st.data[start..start + n]);
                self.pos += n as u64;
                return Ok(n);
            }
            if st.done {
                return match (&st.error, len) {
                    (Some(e), 0) => Err(io::Error::new(io::ErrorKind::Other, e.clone())),
                    _ => Ok(0),
                };
            }
            st = self.sh.cv.wait(st).unwrap();
        }
    }
}

impl Seek for PipeStream {
    fn seek(&mut self, from: SeekFrom) -> io::Result<u64> {
        let p = match from {
            SeekFrom::Start(p) => p as i64,
            SeekFrom::Current(o) => self.pos as i64 + o,
            SeekFrom::End(o) => {
                let len = match self.expected {
                    Some(l) => l,
                    None => {
                        // taille inconnue : il faut attendre la fin du téléchargement
                        let mut st = self.sh.state.lock().unwrap();
                        while !st.done {
                            st = self.sh.cv.wait(st).unwrap();
                        }
                        st.data.len() as u64
                    }
                };
                len as i64 + o
            }
        };
        if p < 0 {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "seek négatif"));
        }
        self.pos = p as u64;
        Ok(self.pos)
    }
}

impl Drop for PipeStream {
    fn drop(&mut self) {
        if let Some(c) = self.sh.child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }
}

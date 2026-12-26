//! What the crate `kinds` has of `loopback`, which itself is in `sync`



/// A side of the pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Server,
    Client,
}

impl Side {
    pub fn name(self) -> &'static str {
        match self {
            Side::Server => "server",
            Side::Client => "client",
        }
    }

    #[inline]
    pub fn index(self) -> usize {
        self as usize
    }

    #[inline]
    pub fn other(self) -> Side {
        match self {
            Side::Server => Side::Client,
            Side::Client => Side::Server,
        }
    }
}

/// What a loopback client's server took since its host last asked ([`Engine::take_server_times`]): measurement only
#[derive(Debug, Default)]
pub struct ServerTimes {
    /// Seconds of the server's steps, on whichever thread it steps
    pub step: f64,
    /// Seconds the client's thread stood waiting for a server on a thread of its own: at the frame's two boundaries, in a look at the
    /// server during its step and in a host's between frames. 0 for a server on the client's thread
    pub wait: f64,
    /// The steps' buckets and counts (crate::profile) of a server on a thread of its own, while the client's frames are profiled. A
    /// server on the client's thread charges the client's own profile
    pub detail: Option<crate::profile::Report>,
}

impl ServerTimes {
    #[doc(hidden)]
    pub fn stepped(&mut self, seconds: f64, detail: Option<crate::profile::Report>) {
        self.step += seconds;
        if let Some(detail) = detail {
            self.detail.get_or_insert_default().merge(detail);
        }
    }
}

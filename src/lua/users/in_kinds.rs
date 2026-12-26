//! What the crate `kinds` has of `lua::users`, which itself is in `script`



#[derive(Clone, Copy, Debug)]
pub struct LUser {
    #[doc(hidden)]
    pub domain: u8,
    #[doc(hidden)]
    pub domain_id: i64,
    #[doc(hidden)]
    pub id: i64,
    /// What a method's "User" argument takes the value for (the module's notes)
    #[doc(hidden)]
    pub user_id: i64,
}

impl LUser {
    #[doc(hidden)]
    pub fn same(&self, other: &LUser) -> bool {
        (self.domain, self.domain_id, self.id) == (other.domain, other.domain_id, other.id)
    }

    #[doc(hidden)]
    pub fn text(&self) -> String {
        let mut bytes = [0; 17];
        bytes[0] = self.domain;
        bytes[1..9].copy_from_slice(&self.domain_id.to_be_bytes());
        bytes[9..].copy_from_slice(&self.id.to_be_bytes());
        format!("U1.{}", base64::encode_config(bytes, base64::URL_SAFE_NO_PAD))
    }

    /// What a method's "User" argument takes it for
    pub fn user_id(&self) -> i64 {
        self.user_id
    }

    /// The numbers a remote sends it as (loopback/wire.rs)
    pub fn sent(&self) -> [i64; 3] {
        [self.domain_id, self.id, self.user_id]
    }
}

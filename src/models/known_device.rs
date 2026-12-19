// SPDX-FileCopyrightText: OpenHospi
// SPDX-License-Identifier: MIT

//! The devices a user signed in from, and the notice of a sign-in from another one.

use aws_lc_rs::digest::{SHA256, digest};
use aws_lc_rs::rand::{SecureRandom, SystemRandom};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use laravel::cookie::Cookie;
use laravel::model::{model, update};
use laravel::time::{SignedDuration, Timestamp};

use crate::mail::UnknownDeviceNotice;
use crate::models::{PasskeyError, User, UserId, VerenigingId};

/// The cookie that names the browser a user signs in from.
pub const DEVICE_COOKIE: &str = "opencash_device";

/// How long a device stays known after its last sign-in.
// NOTE: decision on #445 (2026-12-17): a known device is kept 90 days after its last use.
const KEPT: SignedDuration = SignedDuration::from_hours(90 * 24);

/// A browser a user signed in from, kept as a hash of the random id in its cookie and the user's
/// id, so the same browser is a different row for every account and the id is never stored.
#[model]
pub struct KnownDevice {
    pub id: i64,
    #[default]
    pub vereniging_id: VerenigingId,
    pub user_id: UserId,
    pub hash: Vec<u8>,
    #[default]
    pub last_used_at: Timestamp,
}

/// Whether a sign-in from a device the user never used tells the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Notice {
    /// A sign-in with a passkey the user already held.
    Send,
    /// The first passkey of an account, or a recovery, which has its own notice.
    Skip,
}

impl KnownDevice {
    /// Records that `user` signed in from the browser whose cookie holds `device`, and returns the
    /// cookie to send back, which keeps the browser known for another 90 days.
    ///
    /// A browser the user did not sign in from in the last 90 days becomes known, and with
    /// [`Notice::Send`] the user is told of the sign-in.
    ///
    /// # Errors
    ///
    /// Returns the database's error, and the queue's when the notice cannot be queued.
    // NOTE: ASVS 5.0 6.3.5: users are notified of suspicious authentication attempts, such as one
    // from an unusual client. The cookie is HttpOnly, Secure and SameSite=Lax from the session
    // configuration (laravel-rust 0.4 cookies.md, "Cookie attributes") and encrypted by the web group.
    pub async fn signed_in(user: &User, device: Option<String>, notice: Notice) -> laravel::Result<Cookie> {
        let device = match device {
            Some(device) => device,
            None => new_device()?,
        };
        let hash = hash(user.id, &device);
        user.vereniging_id
            .scope(async || {
                let now = laravel::now().timestamp();
                let known = Self::query()
                    .filter(Self::user_id.eq(user.id))
                    .filter(Self::hash.eq(&hash))
                    .filter(Self::last_used_at.gt(now - KEPT))
                    .first()
                    .await?;
                match known {
                    Some(mut known) => update!(known { last_used_at: now }).await.map(drop)?,
                    None => {
                        Self::query()
                            .filter(Self::user_id.eq(user.id))
                            .filter(Self::last_used_at.le(now - KEPT))
                            .delete()
                            .await?;
                        laravel::db::query!(
                            "INSERT INTO known_devices (user_id, hash, last_used_at) VALUES ({user.id}, {hash}, {now})
                             ON CONFLICT (vereniging_id, user_id, hash) DO UPDATE SET last_used_at = {now}"
                        )
                        .insert()
                        .await?;
                        if notice == Notice::Send {
                            UnknownDeviceNotice {
                                vereniging: user.vereniging_id,
                                user: user.id,
                                at: now,
                            }
                            .dispatch()
                            .await?;
                        }
                    }
                }

                Ok(())
            })
            .await?;

        Ok(Cookie::new(DEVICE_COOKIE, device).max_age(KEPT))
    }
}

/// Draws a new device id of 256 bits.
fn new_device() -> laravel::Result<String> {
    let mut bytes = [0_u8; 32];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| PasskeyError::Refused)?;

    Ok(URL_SAFE_NO_PAD.encode(bytes))
}

fn hash(user: UserId, device: &str) -> Vec<u8> {
    let input = [&i64::from(user).to_be_bytes()[..], device.as_bytes()].concat();

    digest(&SHA256, &input).as_ref().to_vec()
}

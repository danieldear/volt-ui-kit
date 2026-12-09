//! Device-bound signing keys: P-256 keys made inside the Secure Enclave that
//! never leave it, and that can require the person at the device (Touch ID,
//! Face ID or the device password) for every signature.
//!
//! A [`crate::local_auth`] confirmation is a gate in your app. A signature
//! is verifiable against an enrolled public key, but does not itself attest
//! key provenance, the presence policy or the user's intent. For remote
//! approvals, enroll via a trusted flow and sign a one-time server challenge
//! bound to the action and user.
//!
//! - Keys are ECDSA P-256 over SHA-256. The message is hashed inside the call;
//!   there is no way to sign a caller-supplied digest.
//! - Signatures are raw 64-byte `r‖s` ([`Signature::raw`]), or X9.62 DER
//!   ([`Signature::to_der`]). Low-S is not enforced: verifiers must accept
//!   both, as standard P-256 verifiers do.
//! - Public keys are the 65-byte uncompressed SEC1 point, with the affine
//!   coordinates for JWK `x` / `y`.
//!
//! **macOS requires a provisioned app.** Apple treats Secure Enclave keys like
//! data-protection Keychain items, so the app needs an App ID authorised by a
//! provisioning profile and must run in a user session. [`entitled`] is an
//! App ID preflight, not a Keychain capability probe; ordinary `cargo run`
//! builds get [`SigningError::NotEntitled`]. Package
//! with `cargo volt release --entitlements … --provisioning-profile …`.
//! Other platforms report [`SigningError::Unsupported`].
//!
//! Every operation runs in order on one background worker, and callbacks run
//! there: forward results to the UI with a message (`UiSender`).
//!
//! ```no_run
//! use volt_ui_kit_security::signing::{self, KeyId, Presence};
//!
//! fn enroll_and_approve(envelope: Vec<u8>) -> Result<(), signing::SigningError> {
//!     let key = KeyId::new("com.example.terminal", "governance")?;
//!     signing::create(&key, Presence::BiometricsOrPassword, |public| {
//!         // Send public.map(|k| k.coordinates()) to your server once.
//!         let _ = public;
//!     })?;
//!     signing::sign(&key, envelope, "approve the new risk limits", |signature| {
//!         // Ok(signature): signature.raw() is r‖s, 64 bytes.
//!         let _ = signature;
//!     })
//! }
//! ```
use std::{
    fmt,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender, TrySendError},
        Mutex, OnceLock,
    },
};

/// The largest message accepted, in bytes.
pub const MAX_MESSAGE_LEN: usize = 64 * 1024;
/// The longest service or label accepted, in bytes.
pub const MAX_NAME_LEN: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SigningCapabilities {
    /// Secure Enclave keys are compiled in for this platform. Whether this
    /// device and build can use them is [`check`]'s answer.
    pub secure_enclave: bool,
    /// Keys can require the person at the device for each signature.
    pub presence: bool,
}

/// What this build can do, not whether this device or app may use it.
pub fn capabilities() -> SigningCapabilities {
    let apple = cfg!(target_os = "macos");
    SigningCapabilities {
        secure_enclave: apple,
        presence: apple,
    }
}

/// Whether the running task has a nonempty App ID entitlement. This is a
/// preflight, not verification of a profile, hardware or Keychain access.
/// Ordinary unpackaged (`cargo run`) builds return false.
pub fn entitled() -> bool {
    backend::entitled()
}

/// Whether a key with `presence` can be used right now and which sensor
/// confirms it. Shows nothing; ask again when you need it.
pub fn check(presence: Presence) -> Result<crate::local_auth::Biometry, SigningError> {
    use crate::local_auth::{self, Biometry, Policy};
    supported()?;
    if !entitled() {
        return Err(SigningError::NotEntitled);
    }
    let policy = match presence {
        Presence::None => return Ok(Biometry::None),
        Presence::BiometricsOrPassword => Policy::BiometricsOrPassword,
        Presence::CurrentBiometrics => Policy::Biometrics,
    };
    local_auth::check(policy).map_err(SigningError::from)
}

/// Names one key: a service, normally the app's reverse-DNS id, and a label.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct KeyId {
    service: String,
    label: String,
}
impl KeyId {
    /// Names must be 1 to 128 bytes, not blank and without control characters.
    pub fn new(service: impl Into<String>, label: impl Into<String>) -> Result<Self, SigningError> {
        let id = Self {
            service: service.into(),
            label: label.into(),
        };
        for name in [&id.service, &id.label] {
            if name.trim().is_empty()
                || name.len() > MAX_NAME_LEN
                || name.chars().any(char::is_control)
            {
                return Err(SigningError::InvalidKeyId);
            }
        }
        Ok(id)
    }
    pub fn service(&self) -> &str {
        &self.service
    }
    pub fn label(&self) -> &str {
        &self.label
    }
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    /// The Keychain application tag: service, a NUL separator (names can't
    /// contain control characters), label.
    fn tag(&self) -> Vec<u8> {
        let mut tag = Vec::with_capacity(self.service.len() + 1 + self.label.len());
        tag.extend_from_slice(self.service.as_bytes());
        tag.push(0);
        tag.extend_from_slice(self.label.as_bytes());
        tag
    }
}

/// Who must be present for each signature. Chosen when the key is created
/// and fixed for its lifetime.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Presence {
    /// The key signs whenever the device is unlocked, without a prompt.
    None,
    /// Each signature requires biometrics or the device password, as offered
    /// by the OS on a supported Mac.
    #[default]
    BiometricsOrPassword,
    /// Each signature needs the biometrics enrolled now; no password. Adding
    /// or removing a finger or face makes the key unusable for good, so the
    /// app must create and enroll a new one.
    CurrentBiometrics,
}

/// The public half of a key. The private key never leaves the Secure Enclave.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct PublicKey([u8; 65]);
impl PublicKey {
    /// Checks the encoding shape only (`0x04 ‖ x ‖ y`), not curve membership.
    /// Use a P-256 verifier to validate keys received from outside the OS.
    pub fn from_sec1_uncompressed(bytes: &[u8]) -> Result<Self, SigningError> {
        let bytes: [u8; 65] = bytes.try_into().map_err(|_| SigningError::Failed)?;
        if bytes[0] != 0x04 {
            return Err(SigningError::Failed);
        }
        Ok(Self(bytes))
    }
    pub fn sec1_uncompressed(&self) -> &[u8; 65] {
        &self.0
    }
    /// The affine coordinates, 32 big-endian bytes each: JWK `x` and `y`
    /// before base64url encoding.
    pub fn coordinates(&self) -> (&[u8; 32], &[u8; 32]) {
        let (x, y) = self.0[1..].split_at(32);
        (x.try_into().unwrap(), y.try_into().unwrap())
    }
}
impl fmt::Debug for PublicKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PublicKey(")?;
        for b in &self.0[1..9] {
            write!(f, "{b:02x}")?;
        }
        write!(f, "…)")
    }
}

/// An ECDSA P-256 / SHA-256 signature as fixed-size `r‖s`: two 32-byte
/// big-endian integers, left-padded with zeros.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Signature([u8; 64]);
impl Signature {
    pub fn raw(&self) -> &[u8; 64] {
        &self.0
    }
    /// From an X9.62 DER `SEQUENCE { INTEGER r, INTEGER s }`, as Apple's
    /// Security framework returns it.
    pub fn from_der(der: &[u8]) -> Result<Self, SigningError> {
        der_to_raw(der).map(Self).ok_or(SigningError::Failed)
    }
    /// X9.62 DER, for APIs that want it.
    pub fn to_der(&self) -> Vec<u8> {
        let r = der_integer(&self.0[..32]);
        let s = der_integer(&self.0[32..]);
        let mut out = vec![0x30, (r.len() + s.len()) as u8];
        out.extend(r);
        out.extend(s);
        out
    }
}
impl fmt::Debug for Signature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Signature(64 bytes)")
    }
}

/// One DER INTEGER from a 32-byte unsigned big-endian value: minimal length,
/// with a leading zero when the high bit is set.
fn der_integer(value: &[u8]) -> Vec<u8> {
    let start = value
        .iter()
        .position(|&b| b != 0)
        .unwrap_or(value.len() - 1);
    let body = &value[start..];
    let pad = body[0] & 0x80 != 0;
    let mut out = vec![0x02, (body.len() + pad as usize) as u8];
    if pad {
        out.push(0);
    }
    out.extend_from_slice(body);
    out
}

/// P-256 group order, in big-endian bytes (SEC 2, secp256r1).
const P256_ORDER: [u8; 32] = [
    0xff, 0xff, 0xff, 0xff, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xbc, 0xe6, 0xfa, 0xad, 0xa7, 0x17, 0x9e, 0x84, 0xf3, 0xb9, 0xca, 0xc2, 0xfc, 0x63, 0x25, 0x51,
];

/// Strict DER and scalar-range checks. Both integers must be in 1..n.
fn der_to_raw(der: &[u8]) -> Option<[u8; 64]> {
    let (&tag, rest) = der.split_first()?;
    let (&len, body) = rest.split_first()?;
    if tag != 0x30 || len & 0x80 != 0 || len as usize != body.len() {
        return None;
    }
    let mut raw = [0u8; 64];
    let mut cursor = body;
    for half in raw.chunks_mut(32) {
        let (&tag, rest) = cursor.split_first()?;
        let (&len, rest) = rest.split_first()?;
        let len = len as usize;
        if tag != 0x02 || len == 0 || len > 33 || rest.len() < len {
            return None;
        }
        let (int, next) = rest.split_at(len);
        if int[0] & 0x80 != 0 {
            return None; // negative
        }
        // Minimal encoding: a leading zero only when the next byte needs it.
        if len > 1 && int[0] == 0 && int[1] & 0x80 == 0 {
            return None;
        }
        let int = if int[0] == 0 { &int[1..] } else { int };
        if int.len() > 32 {
            return None;
        }
        half[32 - int.len()..].copy_from_slice(int);
        if int.is_empty() || &*half >= P256_ORDER.as_slice() {
            return None;
        }
        cursor = next;
    }
    cursor.is_empty().then_some(raw)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SigningError {
    /// The service or label is blank, too long or has control characters.
    InvalidKeyId,
    /// The message is empty or longer than [`MAX_MESSAGE_LEN`].
    InvalidMessage,
    /// The reason is blank, too long or has control characters (same rules
    /// as [`crate::local_auth`]).
    InvalidReason,
    /// No Secure Enclave backend is compiled in for this platform.
    Unsupported,
    /// The app isn't signed with a provisioning profile, so the system
    /// refuses Secure Enclave keys (`cargo run` builds).
    NotEntitled,
    /// No Secure Enclave (an Intel Mac without a T2 chip), no user session,
    /// or no usable sensor for [`Presence::CurrentBiometrics`].
    NotAvailable,
    /// No fingerprints or face set up.
    NotEnrolled,
    /// The account has no password set.
    NoPassword,
    /// Too many failed attempts; the system requires the password first.
    Locked,
    /// No key with this id.
    NotFound,
    /// A key with this id already exists; remove it first.
    AlreadyExists,
    /// The person, the system or the app closed the prompt.
    Canceled,
    /// The person didn't confirm, or the system couldn't complete the call.
    Failed,
    /// The prompt can't be shown right now.
    NotInteractive,
    /// Another signature is already waiting for the person.
    Busy,
    /// Any other failure, with the platform's status code.
    NativeFailure(i32),
}
impl fmt::Display for SigningError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidKeyId => f.write_str("key service and label must be 1 to 128 bytes, not blank, without control characters"),
            Self::InvalidMessage => write!(f, "messages must be 1 to {MAX_MESSAGE_LEN} bytes"),
            Self::InvalidReason => f.write_str("the reason must be 1 to 150 characters, without control characters"),
            Self::Unsupported => f.write_str("device-bound signing keys aren't available on this platform yet"),
            Self::NotEntitled => f.write_str("this app isn't signed with a provisioning profile, which Secure Enclave keys require"),
            Self::NotAvailable => f.write_str("this device can't hold or confirm a Secure Enclave key right now"),
            Self::NotEnrolled => f.write_str("no fingerprints or face are set up"),
            Self::NoPassword => f.write_str("the account has no password set"),
            Self::Locked => f.write_str("too many failed attempts; enter the password to unlock biometrics"),
            Self::NotFound => f.write_str("no signing key with this id"),
            Self::AlreadyExists => f.write_str("a signing key with this id already exists"),
            Self::Canceled => f.write_str("the signature was canceled"),
            Self::Failed => f.write_str("the signature failed"),
            Self::NotInteractive => f.write_str("the confirmation prompt can't be shown right now"),
            Self::Busy => f.write_str("another signature is waiting for confirmation"),
            Self::NativeFailure(code) => write!(f, "signing failed (status {code})"),
        }
    }
}
impl std::error::Error for SigningError {}

impl From<crate::local_auth::LocalAuthError> for SigningError {
    fn from(e: crate::local_auth::LocalAuthError) -> Self {
        use crate::local_auth::LocalAuthError as L;
        match e {
            L::InvalidReason => Self::InvalidReason,
            L::Unsupported => Self::Unsupported,
            L::NotAvailable => Self::NotAvailable,
            L::NotEnrolled => Self::NotEnrolled,
            L::NoPassword => Self::NoPassword,
            L::Locked => Self::Locked,
            L::Canceled => Self::Canceled,
            L::Failed => Self::Failed,
            L::NotInteractive => Self::NotInteractive,
            L::Busy => Self::Busy,
            L::NativeFailure(code) => Self::NativeFailure(code as i32),
        }
    }
}

/// Create a key in the Secure Enclave and return its public half. Fails
/// with [`SigningError::AlreadyExists`] instead of replacing a key.
pub fn create(
    id: &KeyId,
    presence: Presence,
    callback: impl FnOnce(Result<PublicKey, SigningError>) + Send + 'static,
) -> Result<(), SigningError> {
    ready()?;
    let id = id.clone();
    submit(Box::new(move || callback(backend::create(&id, presence))))
}

/// The stored key's public half, or `Ok(None)`. Never prompts.
pub fn public_key(
    id: &KeyId,
    callback: impl FnOnce(Result<Option<PublicKey>, SigningError>) + Send + 'static,
) -> Result<(), SigningError> {
    ready()?;
    let id = id.clone();
    submit(Box::new(move || callback(backend::public_key(&id))))
}

/// Sign `message`, hashed with SHA-256 inside the call. For a presence key
/// the system prompt reads "`<App>` is trying to `<reason>`": pass a short,
/// lowercase reason that finishes the sentence. Each signature uses a fresh
/// authentication context without an app-configured reuse window.
pub fn sign(
    id: &KeyId,
    message: Vec<u8>,
    reason: &str,
    callback: impl FnOnce(Result<Signature, SigningError>) + Send + 'static,
) -> Result<(), SigningError> {
    if message.is_empty() || message.len() > MAX_MESSAGE_LEN {
        return Err(SigningError::InvalidMessage);
    }
    validate_reason(reason)?;
    ready()?;
    let pending = PendingSignature::acquire(&SIGNING)?;
    let id = id.clone();
    let reason = reason.to_owned();
    submit(Box::new(move || {
        let result = backend::sign(&id, &message, &reason);
        drop(pending);
        callback(result)
    }))
}

/// Delete the key. Irreversible: anyone holding its public key must enroll
/// a new one. Removing a missing key succeeds.
pub fn remove(
    id: &KeyId,
    callback: impl FnOnce(Result<(), SigningError>) + Send + 'static,
) -> Result<(), SigningError> {
    ready()?;
    let id = id.clone();
    submit(Box::new(move || callback(backend::remove(&id))))
}

/// One signature waiting for the person at a time.
static SIGNING: AtomicBool = AtomicBool::new(false);

struct PendingSignature<'a>(&'a AtomicBool);

impl<'a> PendingSignature<'a> {
    fn acquire(flag: &'a AtomicBool) -> Result<Self, SigningError> {
        flag.compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map(|_| Self(flag))
            .map_err(|_| SigningError::Busy)
    }
}

impl Drop for PendingSignature<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

fn supported() -> Result<(), SigningError> {
    if capabilities().secure_enclave {
        Ok(())
    } else {
        Err(SigningError::Unsupported)
    }
}

fn ready() -> Result<(), SigningError> {
    supported()?;
    if entitled() {
        Ok(())
    } else {
        Err(SigningError::NotEntitled)
    }
}

fn validate_reason(reason: &str) -> Result<(), SigningError> {
    if reason.trim().is_empty()
        || reason.chars().count() > crate::local_auth::MAX_REASON_CHARS
        || reason.chars().any(char::is_control)
    {
        Err(SigningError::InvalidReason)
    } else {
        Ok(())
    }
}

type Job = Box<dyn FnOnce() + Send>;
const QUEUE: usize = 16;

/// One worker, so a create followed by a sign sees the key, and a prompt
/// waiting for the person holds up only signing operations.
fn submit(job: Job) -> Result<(), SigningError> {
    static WORKER: OnceLock<Mutex<Option<SyncSender<Job>>>> = OnceLock::new();
    let mut slot = WORKER
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(|p| p.into_inner());
    let sender = match slot.as_ref() {
        Some(sender) => sender.clone(),
        None => {
            let (sender, jobs) = mpsc::sync_channel::<Job>(QUEUE);
            std::thread::Builder::new()
                .name("volt-signing".into())
                .spawn(move || {
                    for job in jobs {
                        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job));
                    }
                })
                .map_err(|_| SigningError::NativeFailure(0))?;
            slot.insert(sender).clone()
        }
    };
    match sender.try_send(job) {
        Ok(()) => Ok(()),
        Err(TrySendError::Full(_)) => Err(SigningError::Busy),
        Err(TrySendError::Disconnected(_)) => {
            *slot = None;
            Err(SigningError::NativeFailure(0))
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod backend {
    use super::*;
    pub(super) fn entitled() -> bool {
        false
    }
    pub(super) fn create(_: &KeyId, _: Presence) -> Result<PublicKey, SigningError> {
        Err(SigningError::Unsupported)
    }
    pub(super) fn public_key(_: &KeyId) -> Result<Option<PublicKey>, SigningError> {
        Err(SigningError::Unsupported)
    }
    pub(super) fn sign(_: &KeyId, _: &[u8], _: &str) -> Result<Signature, SigningError> {
        Err(SigningError::Unsupported)
    }
    pub(super) fn remove(_: &KeyId) -> Result<(), SigningError> {
        Err(SigningError::Unsupported)
    }
}

/// Security framework `SecKey` in the data-protection Keychain, token
/// `kSecAttrTokenIDSecureEnclave`. Presence is the key's access control
/// (`privateKeyUsage`, plus `userPresence` or `biometryCurrentSet`); the
/// prompt's reason travels in an `LAContext` passed with each signature.
#[cfg(target_os = "macos")]
#[allow(unsafe_code, non_upper_case_globals)] // Apple's constant names
mod backend {
    use super::*;
    use objc2::rc::Retained;
    use objc2_core_foundation::{
        kCFErrorDomainOSStatus, CFBoolean, CFData, CFDictionary, CFError, CFNumber, CFRetained,
        CFString, CFType,
    };
    use objc2_foundation::NSString;
    use objc2_local_authentication::LAContext;
    use objc2_security::{
        errSecAuthFailed, errSecDuplicateItem, errSecInteractionNotAllowed, errSecItemNotFound,
        errSecMissingEntitlement, errSecNotAvailable, errSecSuccess, errSecUserCanceled,
        kSecAttrAccessControl, kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
        kSecAttrApplicationTag, kSecAttrIsPermanent, kSecAttrKeyClass, kSecAttrKeyClassPrivate,
        kSecAttrKeySizeInBits, kSecAttrKeyType, kSecAttrKeyTypeECSECPrimeRandom, kSecAttrLabel,
        kSecAttrTokenID, kSecAttrTokenIDSecureEnclave, kSecClass, kSecClassKey,
        kSecKeyAlgorithmECDSASignatureMessageX962SHA256, kSecMatchLimit, kSecMatchLimitOne,
        kSecPrivateKeyAttrs, kSecReturnRef, kSecUseAuthenticationContext,
        kSecUseDataProtectionKeychain, SecAccessControl, SecAccessControlCreateFlags,
        SecItemCopyMatching, SecItemDelete, SecKey, SecTask,
    };

    /// macOS and iOS spellings of the App ID entitlement a provisioning
    /// profile grants.
    const APP_ID_ENTITLEMENTS: [&str; 2] =
        ["com.apple.application-identifier", "application-identifier"];

    pub(super) fn entitled() -> bool {
        // SAFETY: the current task, no allocator; a null error pointer is
        // allowed. Copied values are owned and released here.
        let Some(task) = (unsafe { SecTask::from_self(None) }) else {
            return false;
        };
        APP_ID_ENTITLEMENTS.iter().any(|name| {
            let name = CFString::from_str(name);
            unsafe { task.value_for_entitlement(&name, std::ptr::null_mut()) }
                .and_then(|value| value.downcast::<CFString>().ok())
                .is_some_and(|value| !value.to_string().trim().is_empty())
        })
    }

    fn status(code: i32) -> SigningError {
        match code {
            errSecUserCanceled => SigningError::Canceled,
            errSecAuthFailed => SigningError::Failed,
            errSecInteractionNotAllowed => SigningError::NotInteractive,
            errSecMissingEntitlement => SigningError::NotEntitled,
            errSecNotAvailable => SigningError::NotAvailable,
            errSecItemNotFound => SigningError::NotFound,
            errSecDuplicateItem => SigningError::AlreadyExists,
            code => SigningError::NativeFailure(code),
        }
    }

    /// Errors from `SecKey*` calls arrive as CFError: OSStatus codes, or
    /// LocalAuthentication codes (small negatives) when the prompt failed.
    fn cf_error(error: *mut CFError) -> SigningError {
        let Some(error) = std::ptr::NonNull::new(error) else {
            return SigningError::NativeFailure(0);
        };
        // SAFETY: the Create rule: the out-parameter holds an owned reference.
        let error = unsafe { CFRetained::from_raw(error) };
        let Ok(code) = i32::try_from(error.code()) else {
            return SigningError::NativeFailure(0);
        };
        let Some(domain) = error.domain() else {
            return SigningError::NativeFailure(code);
        };
        // SAFETY: framework constant; domain is a retained CFString.
        if unsafe { kCFErrorDomainOSStatus }.is_some_and(|os_status| *domain == *os_status) {
            return status(code);
        }
        if domain.to_string() != "com.apple.LocalAuthentication" {
            return SigningError::NativeFailure(code);
        }
        match code {
            // LAError codes (LAError.h).
            -2 | -4 | -9 => SigningError::Canceled, // user, system, app cancel
            -3 => SigningError::Canceled,           // user chose fallback
            -1 => SigningError::Failed,             // authentication failed
            -5 => SigningError::NoPassword,         // passcode not set
            -6 => SigningError::NotAvailable,       // biometry not available
            -7 => SigningError::NotEnrolled,        // biometry not enrolled
            -8 => SigningError::Locked,             // biometry lockout
            -1004 => SigningError::NotInteractive,  // not interactive
            code => SigningError::NativeFailure(code),
        }
    }

    fn cf<T: AsRef<CFType> + ?Sized>(value: &T) -> &CFType {
        value.as_ref()
    }

    fn dictionary(pairs: &[(&CFString, &CFType)]) -> CFRetained<CFDictionary<CFString, CFType>> {
        let (keys, values): (Vec<_>, Vec<_>) = pairs.iter().copied().unzip();
        CFDictionary::from_slices(&keys, &values)
    }

    fn silent_context() -> Retained<LAContext> {
        // SAFETY: a fresh context usable on the worker. Disallow prompting
        // during existence checks, public-key lookup and deletion.
        let context = unsafe { LAContext::new() };
        unsafe { context.setInteractionNotAllowed(true) };
        context
    }

    fn key_query<'a>(tag: &'a CFData, context: &'a LAContext) -> [(&'a CFString, &'a CFType); 7] {
        // SAFETY: LAContext is an Objective-C object that Security accepts
        // as a CFTypeRef for kSecUseAuthenticationContext; the borrow holds it alive.
        let context = unsafe { &*(context as *const LAContext).cast::<CFType>() };
        // SAFETY (each static): framework constants, valid for the process.
        [
            (unsafe { kSecClass }, cf(unsafe { kSecClassKey })),
            (
                unsafe { kSecAttrKeyClass },
                cf(unsafe { kSecAttrKeyClassPrivate }),
            ),
            (
                unsafe { kSecAttrKeyType },
                cf(unsafe { kSecAttrKeyTypeECSECPrimeRandom }),
            ),
            (unsafe { kSecAttrApplicationTag }, cf(tag)),
            (
                unsafe { kSecAttrTokenID },
                cf(unsafe { kSecAttrTokenIDSecureEnclave }),
            ),
            (
                unsafe { kSecUseDataProtectionKeychain },
                cf(CFBoolean::new(true)),
            ),
            (unsafe { kSecUseAuthenticationContext }, context),
        ]
    }

    /// The private key's Keychain reference, or `None`.
    fn find(id: &KeyId, context: &LAContext) -> Result<Option<CFRetained<SecKey>>, SigningError> {
        let tag = CFData::from_bytes(&id.tag());
        // SAFETY (each static): framework constants, valid for the process.
        let mut pairs = Vec::from(key_query(&tag, context));
        pairs.push((unsafe { kSecReturnRef }, cf(CFBoolean::new(true))));
        pairs.push((unsafe { kSecMatchLimit }, cf(unsafe { kSecMatchLimitOne })));
        let query = dictionary(&pairs);
        let mut result: *const CFType = std::ptr::null();
        // SAFETY: a valid query; on success `result` holds a +1 reference.
        match unsafe { SecItemCopyMatching(query.as_opaque(), &mut result) } {
            errSecSuccess => {}
            errSecItemNotFound => return Ok(None),
            code => return Err(status(code)),
        }
        let result =
            std::ptr::NonNull::new(result.cast_mut()).ok_or(SigningError::NativeFailure(0))?;
        // SAFETY: the Copy rule: SecItemCopyMatching returns an owned reference.
        let result = unsafe { CFRetained::from_raw(result) };
        result
            .downcast::<SecKey>()
            .map(Some)
            .map_err(|_| SigningError::NativeFailure(0))
    }

    fn public_half(private: &SecKey) -> Result<PublicKey, SigningError> {
        // SAFETY: a valid key; returns an owned public key or None.
        let public = unsafe { private.public_key() }.ok_or(SigningError::Failed)?;
        let mut error: *mut CFError = std::ptr::null_mut();
        // SAFETY: a valid key and error out-pointer. EC public keys export as
        // the X9.63 uncompressed point, 65 bytes for P-256.
        let data =
            unsafe { public.external_representation(&mut error) }.ok_or_else(|| cf_error(error))?;
        PublicKey::from_sec1_uncompressed(&data.to_vec())
    }

    pub(super) fn create(id: &KeyId, presence: Presence) -> Result<PublicKey, SigningError> {
        if find(id, &silent_context())?.is_some() {
            return Err(SigningError::AlreadyExists);
        }
        let flags = match presence {
            Presence::None => SecAccessControlCreateFlags::PrivateKeyUsage,
            Presence::BiometricsOrPassword => {
                SecAccessControlCreateFlags::PrivateKeyUsage
                    | SecAccessControlCreateFlags::UserPresence
            }
            Presence::CurrentBiometrics => {
                SecAccessControlCreateFlags::PrivateKeyUsage
                    | SecAccessControlCreateFlags::BiometryCurrentSet
            }
        };
        let mut error: *mut CFError = std::ptr::null_mut();
        // SAFETY: default allocator, a framework protection constant, valid
        // flags and error out-pointer; returns an owned object or None.
        let access = unsafe {
            SecAccessControl::with_flags(
                None,
                cf(kSecAttrAccessibleWhenUnlockedThisDeviceOnly),
                flags,
                &mut error,
            )
        }
        .ok_or_else(|| cf_error(error))?;
        let tag = CFData::from_bytes(&id.tag());
        let label = CFString::from_str(id.label());
        let bits = CFNumber::new_i32(256);
        let private_attrs = dictionary(&[
            (unsafe { kSecAttrIsPermanent }, cf(CFBoolean::new(true))),
            (unsafe { kSecAttrApplicationTag }, cf(&*tag)),
            (unsafe { kSecAttrLabel }, cf(&*label)),
            (unsafe { kSecAttrAccessControl }, cf(&*access)),
        ]);
        let params = dictionary(&[
            (
                unsafe { kSecAttrKeyType },
                cf(unsafe { kSecAttrKeyTypeECSECPrimeRandom }),
            ),
            (unsafe { kSecAttrKeySizeInBits }, cf(&*bits)),
            (
                unsafe { kSecAttrTokenID },
                cf(unsafe { kSecAttrTokenIDSecureEnclave }),
            ),
            (
                unsafe { kSecUseDataProtectionKeychain },
                cf(CFBoolean::new(true)),
            ),
            (unsafe { kSecPrivateKeyAttrs }, cf(&*private_attrs)),
        ]);
        let mut error: *mut CFError = std::ptr::null_mut();
        // SAFETY: a valid parameter dictionary and error out-pointer.
        let private = unsafe { SecKey::new_random_key(params.as_opaque(), &mut error) }
            .ok_or_else(|| cf_error(error))?;
        public_half(&private)
    }

    pub(super) fn public_key(id: &KeyId) -> Result<Option<PublicKey>, SigningError> {
        find(id, &silent_context())?
            .map(|k| public_half(&k))
            .transpose()
    }

    pub(super) fn sign(
        id: &KeyId,
        message: &[u8],
        reason: &str,
    ) -> Result<Signature, SigningError> {
        // SAFETY: `new` returns an owned context usable from any thread. The
        // reason was validated (non-empty, no control characters).
        let context: Retained<LAContext> = unsafe { LAContext::new() };
        unsafe {
            context.setLocalizedReason(&NSString::from_str(reason));
            // No reuse window: every signature asks.
            context.setTouchIDAuthenticationAllowableReuseDuration(0.);
        }
        let key = find(id, &context)?.ok_or(SigningError::NotFound)?;
        let data = CFData::from_bytes(message);
        let mut error: *mut CFError = std::ptr::null_mut();
        // SAFETY: a valid private key, algorithm constant, data and error
        // out-pointer. For a presence key this blocks this worker thread
        // while the system shows its prompt.
        let der = unsafe {
            key.signature(
                kSecKeyAlgorithmECDSASignatureMessageX962SHA256,
                &data,
                &mut error,
            )
        }
        .ok_or_else(|| cf_error(error))?;
        drop(context);
        Signature::from_der(&der.to_vec())
    }

    pub(super) fn remove(id: &KeyId) -> Result<(), SigningError> {
        let tag = CFData::from_bytes(&id.tag());
        let context = silent_context();
        let query = dictionary(&key_query(&tag, &context));
        // SAFETY: a valid query dictionary.
        match unsafe { SecItemDelete(query.as_opaque()) } {
            errSecSuccess | errSecItemNotFound => Ok(()),
            code => Err(status(code)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // RFC 6979, Appendix A.2.5: P-256 / SHA-256 signature of "sample".
    // Both scalars have top bit set and s is in the high half of the range.
    const VECTOR_R: &str = "efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716";
    const VECTOR_S: &str = "f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8";
    const VECTOR_X: &str = "60fed4ba255a9d31c961eb74c6356d68c049b8923b61fa6ce669622e60f29fb6";
    const VECTOR_Y: &str = "7903fe1008b8bc99a41ae9e95628bc64f2f1b20c2d7e9f5177a3c294d4462299";

    fn hex(encoded: &str) -> Vec<u8> {
        assert_eq!(encoded.len() % 2, 0);
        (0..encoded.len())
            .step_by(2)
            .map(|i| u8::from_str_radix(&encoded[i..i + 2], 16).unwrap())
            .collect()
    }

    fn vector_der() -> Vec<u8> {
        hex(&format!("3046022100{VECTOR_R}022100{VECTOR_S}"))
    }

    #[test]
    fn key_ids_reject_blank_long_and_control_names() {
        assert!(KeyId::new("com.example.terminal", "governance").is_ok());
        for (service, label) in [
            ("", "governance"),
            ("com.example.terminal", " "),
            ("com.example.terminal", "gover\nnance"),
            ("com.example\0terminal", "governance"),
        ] {
            assert_eq!(KeyId::new(service, label), Err(SigningError::InvalidKeyId));
        }
        let long = "a".repeat(MAX_NAME_LEN + 1);
        assert_eq!(KeyId::new(long, "x"), Err(SigningError::InvalidKeyId));
    }

    #[test]
    fn tags_cannot_collide_across_service_and_label() {
        let a = KeyId::new("com.example", "a.b").unwrap();
        let b = KeyId::new("com.example.a", "b").unwrap();
        assert_ne!(a.tag(), b.tag());
    }

    #[test]
    fn messages_and_reasons_are_checked_before_anything_runs() {
        let id = KeyId::new("com.example.terminal", "governance").unwrap();
        for wrong in [Vec::new(), vec![1; MAX_MESSAGE_LEN + 1]] {
            assert_eq!(
                sign(&id, wrong, "approve", |_| unreachable!()),
                Err(SigningError::InvalidMessage)
            );
        }
        for wrong in ["", "  ", "two\nlines"] {
            assert_eq!(
                sign(&id, vec![1], wrong, |_| unreachable!()),
                Err(SigningError::InvalidReason)
            );
        }
    }

    #[test]
    fn known_high_s_signature_converts_without_normalizing() {
        let der = vector_der();
        let sig = Signature::from_der(&der).unwrap();
        assert_eq!(sig.raw().as_slice(), hex(&format!("{VECTOR_R}{VECTOR_S}")));
        assert_eq!(sig.to_der(), der);
    }

    /// Integers shorter than 32 bytes are left-padded in r‖s and minimal in
    /// DER; a set high bit gets DER's leading zero.
    #[test]
    fn short_and_high_bit_integers_encode_minimally() {
        let mut raw = [0u8; 64];
        raw[2] = 0x01; // r: 30 significant bytes
        raw[31] = 0x02;
        raw[32] = 0x80; // s: high bit set, needs a pad byte
        raw[63] = 0x03;
        let sig = Signature(raw);
        let der = sig.to_der();
        assert_eq!(&der[..4], &[0x30, 2 + 30 + 2 + 33, 0x02, 30]);
        assert_eq!(der[2 + 2 + 30..2 + 2 + 30 + 3], [0x02, 33, 0x00]);
        assert_eq!(Signature::from_der(&der).unwrap(), sig);
    }

    #[test]
    fn malformed_der_is_rejected() {
        let good = vector_der();
        assert!(Signature::from_der(&good).is_ok());
        let mut trailing = good.clone();
        trailing.push(0);
        let mut bad_tag = good.clone();
        bad_tag[0] = 0x31;
        let mut negative = vec![0x30, 0x06, 0x02, 0x01, 0x80, 0x02, 0x01, 0x01];
        let non_minimal = vec![0x30, 0x07, 0x02, 0x02, 0x00, 0x01, 0x02, 0x01, 0x01];
        let too_long = {
            let mut v = vec![0x30, 0x26, 0x02, 0x22, 0x01];
            v.extend([0x11; 33]);
            v.extend([0x02, 0x01, 0x01]);
            v[1] = (v.len() - 2) as u8;
            v
        };
        for wrong in [
            &[][..],
            &good[..good.len() - 1],
            &trailing,
            &bad_tag,
            &negative,
            &non_minimal,
            &too_long,
        ] {
            assert!(Signature::from_der(wrong).is_err(), "{wrong:02x?}");
        }
        negative[4] = 0x7f;
        assert!(Signature::from_der(&negative).is_ok());
    }

    #[test]
    fn der_rejects_zero_and_out_of_range_p256_scalars() {
        for invalid in [[0; 32], P256_ORDER, [0xff; 32]] {
            for index in [0, 32] {
                let mut raw = [1; 64];
                raw[index..index + 32].copy_from_slice(&invalid);
                assert!(Signature::from_der(&Signature(raw).to_der()).is_err());
            }
        }
        let mut maximum = P256_ORDER;
        maximum[31] -= 1;
        let mut raw = [0; 64];
        raw[..32].copy_from_slice(&maximum);
        raw[63] = 1;
        assert_eq!(
            Signature::from_der(&Signature(raw).to_der()).unwrap().0,
            raw
        );
    }

    #[test]
    fn signing_reservation_is_exclusive_and_released_on_unwind() {
        let flag = AtomicBool::new(false);
        {
            let _pending = PendingSignature::acquire(&flag).unwrap();
            assert!(matches!(
                PendingSignature::acquire(&flag),
                Err(SigningError::Busy)
            ));
        }
        let _ = std::panic::catch_unwind(|| {
            let _pending = PendingSignature::acquire(&flag).unwrap();
            panic!("simulated job panic");
        });
        assert!(PendingSignature::acquire(&flag).is_ok());
    }

    #[test]
    fn public_keys_expose_jwk_coordinates() {
        let point = hex(&format!("04{VECTOR_X}{VECTOR_Y}"));
        let public = PublicKey::from_sec1_uncompressed(&point).unwrap();
        let (x, y) = public.coordinates();
        assert_eq!(x.as_slice(), hex(VECTOR_X));
        assert_eq!(y.as_slice(), hex(VECTOR_Y));
        assert_eq!(public.sec1_uncompressed().as_slice(), point);
        assert!(PublicKey::from_sec1_uncompressed(&point[1..]).is_err());
        assert!(format!("{public:?}").starts_with("PublicKey("));
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn other_platforms_say_unsupported_instead_of_pretending() {
        let id = KeyId::new("com.example.terminal", "governance").unwrap();
        assert!(!capabilities().secure_enclave && !entitled());
        assert_eq!(check(Presence::None), Err(SigningError::Unsupported));
        assert_eq!(
            create(&id, Presence::None, |_| unreachable!()),
            Err(SigningError::Unsupported)
        );
        assert_eq!(
            public_key(&id, |_| unreachable!()),
            Err(SigningError::Unsupported)
        );
        assert_eq!(
            sign(&id, vec![1], "approve", |_| unreachable!()),
            Err(SigningError::Unsupported)
        );
        assert_eq!(
            remove(&id, |_| unreachable!()),
            Err(SigningError::Unsupported)
        );
    }

    /// `cargo test` binaries aren't provisioned, so a Mac must refuse keys
    /// up front instead of failing deep inside the Security framework.
    #[cfg(target_os = "macos")]
    #[test]
    fn unpackaged_test_binaries_are_not_entitled() {
        let id = KeyId::new("dev.volt.signing-test", "unentitled").unwrap();
        assert!(!entitled());
        assert_eq!(check(Presence::None), Err(SigningError::NotEntitled));
        assert_eq!(
            create(&id, Presence::None, |_| unreachable!()),
            Err(SigningError::NotEntitled)
        );
    }
}
